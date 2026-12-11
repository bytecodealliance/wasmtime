// SPDX-License-Identifier: Apache-2.0
//! Pooled host-managed linear memory for bursty sessions.
//!
//! Long-lived WebAssembly sessions — LLM-agent sandboxes in particular — grow
//! their linear memory in bursts triggered by tool calls. With upstream
//! defaults the `memory.grow` instruction commits pages lazily: the call is
//! cheap, but the first write to every new page faults inside the tool's
//! execution path. Growing and touching 64 MB this way costs ~20 ms of page
//! faults on bare metal.
//!
//! This example implements `LinearMemory` + `MemoryCreator` with a process
//! wide pool of pre-committed *ready* blocks (resident, zero-filled, dirtied)
//! that are moved into the instance reservation window with
//! `mremap(MREMAP_FIXED)`. A host controller can replenish the pool ahead of
//! predicted growth, so `memory.grow` completes in microseconds and the
//! guest's first writes never fault. The same object also exposes
//! host-driven shrinking via `MADV_DONTNEED`, releasing a dormant session's
//! physical pages without guest cooperation.
//!
//! Pool misses fall back to commit-and-dirty (~10 ms per 64 MB), so a miss
//! degrades latency gracefully instead of breaking correctness.
//!
//! Run with `cargo run --release --example pooled_memory`, Linux only.
//!
//! One implementation note worth recording: ready blocks must be dirtied
//! with a zeroing `memset`. Blocks pre-faulted only via `MADV_POPULATE_WRITE`
//! re-fault on their first write after being moved by `mremap` (observed on
//! kernels 5.15 through 6.8), which would silently restore the fault storm.

#![allow(clippy::missing_safety_doc)]

#[cfg(target_os = "linux")]
mod pooled_memory_example {
    use std::collections::HashMap;
    use std::io;
    use std::ptr::null_mut;
    use std::sync::{Arc, Mutex};
    use wasmtime::{Config, Engine, Instance, LinearMemory, MemoryCreator, MemoryRequest, Module, Store};

    const PROT_NONE: i32 = 0;
    const PROT_READ: i32 = 1;
    const PROT_WRITE: i32 = 2;
    const MAP_PRIVATE: i32 = 0x02;
    const MAP_FIXED: i32 = 0x10;
    const MAP_ANONYMOUS: i32 = 0x20;
    const MAP_NORESERVE: i32 = 0x4000;
    const MADV_DONTNEED: i32 = 4;
    const MREMAP_MAYMOVE: i32 = 1;
    const MREMAP_FIXED: i32 = 2;

    extern "C" {
        fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
        fn mremap(old: *mut u8, oldlen: usize, newlen: usize, flags: i32, newaddr: *mut u8) -> *mut u8;
        fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
        fn munmap(addr: *mut u8, len: usize) -> i32;
    }

    /// Ready-block size classes, 2 MB aligned for THP/PMD friendliness.
    const CLASSES: [usize; 5] = [64 * 1024, 1 << 20, 4 << 20, 16 << 20, 64 << 20];

    fn decompose(len: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut rest = len;
        for c in CLASSES.iter().rev() {
            while rest >= *c {
                out.push(*c);
                rest -= *c;
            }
        }
        if rest > 0 {
            out.push(rest);
        }
        out
    }

    /// A pre-committed ("ready") pool block: resident, zero-filled, dirty.
    struct ReadyBlock {
        ptr: *mut u8,
    }
    unsafe impl Send for ReadyBlock {}
    unsafe impl Sync for ReadyBlock {}

    fn alloc_populated(len: usize) -> ReadyBlock {
        unsafe {
            let p = mmap(
                null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE,
                -1,
                0,
            );
            if p.is_null() {
                panic!("mmap pool block failed");
            }
            // Dirty the pages: clean MADV_POPULATE_WRITE pages re-fault on
            // first write after being moved by mremap.
            std::ptr::write_bytes(p, 0, len);
            ReadyBlock { ptr: p }
        }
    }

    type SharedPool = Arc<Mutex<HashMap<usize, Vec<ReadyBlock>>>>;

    /// Replenish the pool; a real controller drives this off the dispatch
    /// path (e.g. from an EWMA of grow rates).
    fn prefill_pool(pool: &SharedPool, bytes: usize) {
        let mut blocks = pool.lock().unwrap();
        for len in decompose(bytes) {
            blocks.entry(len).or_default().push(alloc_populated(len));
        }
    }

    fn take_block(pool: &SharedPool, class: usize) -> Option<ReadyBlock> {
        pool.lock().unwrap().get_mut(&class)?.pop()
    }

    /// `mmap(MAP_FIXED)` a zero mapping over `[p, p+len)`; optionally dirty it.
    fn commit_at(p: *mut u8, len: usize, populate: bool) -> io::Result<()> {
        unsafe {
            let q = mmap(
                p,
                len,
                PROT_READ | PROT_WRITE,
                MAP_FIXED | MAP_PRIVATE | MAP_ANONYMOUS,
                -1,
                0,
            );
            if q != p {
                return Err(io::Error::new(io::ErrorKind::Other, "MAP_FIXED commit failed"));
            }
            if populate {
                std::ptr::write_bytes(p, 0, len);
            }
            Ok(())
        }
    }

    /// Commit strategy of the pooled linear memory.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Mode {
        /// Upstream-equivalent lazy commit (baseline).
        Lazy,
        /// Grow commits and dirties the region eagerly ("slow path").
        Populate,
        /// Grow moves pre-committed pool blocks into the window ("fast path").
        Pool,
    }

    struct Inner {
        base: *mut u8,
        size: usize,
        reserved: usize,
        guard: usize,
    }
    unsafe impl Send for Inner {}
    unsafe impl Sync for Inner {}

    struct PoolMemory {
        inner: Mutex<Inner>,
        mode: Mode,
        pool: SharedPool,
    }

    impl PoolMemory {
        fn new(
            minimum: usize,
            reserved: usize,
            guard: usize,
            mode: Mode,
            pool: SharedPool,
        ) -> io::Result<Self> {
            unsafe {
                let base = mmap(
                    null_mut(),
                    reserved + guard,
                    PROT_NONE,
                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE,
                    -1,
                    0,
                );
                if base.is_null() {
                    return Err(io::Error::new(io::ErrorKind::Other, "reserve window failed"));
                }
                let pm = PoolMemory {
                    inner: Mutex::new(Inner {
                        base,
                        size: 0,
                        reserved,
                        guard,
                    }),
                    mode,
                    pool,
                };
                if minimum > 0 {
                    pm.grow_inner(minimum)?;
                }
                Ok(pm)
            }
        }

        fn grow_inner(&self, new_size: usize) -> io::Result<()> {
            let mut inner = self.inner.lock().unwrap();
            if new_size <= inner.size {
                return Ok(()); // already committed (lookahead reservation)
            }
            let old = inner.size;
            let delta = new_size - old;
            match self.mode {
                Mode::Lazy => {
                    let p = unsafe { inner.base.add(old) };
                    commit_at(p, delta, false)?;
                }
                Mode::Populate => {
                    let p = unsafe { inner.base.add(old) };
                    commit_at(p, delta, true)?;
                }
                Mode::Pool => {
                    let mut off = old;
                    for blk_len in decompose(delta) {
                        let target = unsafe { inner.base.add(off) };
                        let blk = match take_block(&self.pool, blk_len) {
                            Some(b) => b,
                            None => alloc_populated(blk_len), // graceful slow-path fallback
                        };
                        unsafe {
                            let r = mremap(
                                blk.ptr,
                                blk_len,
                                blk_len,
                                MREMAP_MAYMOVE | MREMAP_FIXED,
                                target,
                            );
                            if r != target {
                                return Err(io::Error::new(
                                    io::ErrorKind::Other,
                                    "mremap into window failed",
                                ));
                            }
                        }
                        off += blk_len;
                    }
                }
            }
            inner.size = new_size;
            Ok(())
        }

        /// Release the physical pages of `[keep_from, byte_size)` with
        /// `MADV_DONTNEED`. The VA window and the logical wasm size are
        /// untouched; re-touched pages return as zero pages, matching
        /// scratch-memory semantics.
        fn shrink_now(&self, keep_from: usize) -> io::Result<()> {
            let inner = self.inner.lock().unwrap();
            if keep_from >= inner.size {
                return Ok(());
            }
            unsafe {
                let p = inner.base.add(keep_from);
                if madvise(p, inner.size - keep_from, MADV_DONTNEED) != 0 {
                    return Err(io::Error::new(io::ErrorKind::Other, "MADV_DONTNEED failed"));
                }
            }
            Ok(())
        }

        /// Re-populate a committed-but-shrunk region from the pool.
        fn ensure_populated(&self, start: usize, len: usize) -> io::Result<()> {
            let inner = self.inner.lock().unwrap();
            let end = start + len;
            if end > inner.size {
                return Err(io::Error::new(io::ErrorKind::Other, "ensure beyond committed size"));
            }
            drop(inner);
            let mut off = start;
            for blk_len in decompose(len) {
                let target = unsafe { self.inner.lock().unwrap().base.add(off) };
                match self.mode {
                    Mode::Pool => match take_block(&self.pool, blk_len) {
                        Some(blk) => unsafe {
                            let r = mremap(
                                blk.ptr,
                                blk_len,
                                blk_len,
                                MREMAP_MAYMOVE | MREMAP_FIXED,
                                target,
                            );
                            if r != target {
                                return Err(io::Error::new(
                                    io::ErrorKind::Other,
                                    "mremap ensure failed",
                                ));
                            }
                        },
                        None => commit_at(target, blk_len, true)?,
                    },
                    _ => commit_at(target, blk_len, true)?,
                }
                off += blk_len;
            }
            Ok(())
        }
    }

    impl Drop for PoolMemory {
        fn drop(&mut self) {
            let inner = self.inner.get_mut().unwrap();
            unsafe { munmap(inner.base, inner.reserved + inner.guard) };
        }
    }

    unsafe impl LinearMemory for PoolMemory {
        fn byte_size(&self) -> usize {
            self.inner.lock().unwrap().size
        }
        fn byte_capacity(&self) -> usize {
            self.inner.lock().unwrap().reserved
        }
        fn grow_to(&mut self, new_size: usize) -> wasmtime::Result<()> {
            Ok(self.grow_inner(new_size)?)
        }
        fn as_ptr(&self) -> *mut u8 {
            self.inner.lock().unwrap().base
        }
    }

    struct Creator {
        mode: Mode,
        pool: SharedPool,
    }
    unsafe impl MemoryCreator for Creator {
        fn new_memory(&self, request: &MemoryRequest) -> wasmtime::Result<Box<dyn LinearMemory>> {
            let pm = PoolMemory::new(
                request.minimum(),
                request.reserved_size_in_bytes(),
                request.guard_size_in_bytes(),
                self.mode,
                self.pool.clone(),
            )?;
            Ok(Box::new(pm))
        }
    }

    const WAT: &str = r#"
        (module
          (memory 1 65536)
          (export "memory" (memory 0))
          (func (export "growonly") (param $d i32) (result i32)
            (memory.grow (local.get $d)))
          (func (export "touch") (param $off i32) (param $bytes i32) (result i32)
            (local $i i32)
            (block $done
              (loop $l
                (br_if $done (i32.ge_u (local.get $i) (local.get $bytes)))
                (i32.store8 (i32.add (local.get $off) (local.get $i)) (i32.const 1))
                (local.set $i (i32.add (local.get $i) (i32.const 4096)))
                (br $l)))
            (i32.const 0)))
    "#;

    const PAGE: usize = 65536;
    const SIZES: [usize; 4] = [16, 256, 1024, 4096];

    fn elapsed(t0: std::time::Instant) -> f64 {
        t0.elapsed().as_nanos() as f64 / 1e3
    }

    fn med(mut v: Vec<f64>) -> f64 {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    }

    fn arm(mode: Mode) -> wasmtime::Result<()> {
        let pool: SharedPool = Arc::new(Mutex::new(HashMap::new()));
        let mut config = Config::new();
        if mode == Mode::Pool {
            config.with_host_memory(Arc::new(Creator {
                mode,
                pool: pool.clone(),
            }));
        }
        config.memory_may_move(false);
        let engine = Engine::new(&config)?;
        let module = Module::new(&engine, WAT)?;
        match mode {
            Mode::Lazy => println!("== native (upstream lazy commit) =="),
            Mode::Populate => println!("== populate (eager commit) =="),
            Mode::Pool => println!("== agentscale (pooled lookahead) =="),
        }
        println!("size_MB grow_us touch_us shrink_us reexpand_us");
        for &dp in &SIZES {
            let delta = dp * PAGE;
            let iters = if dp <= 256 { 12 } else { 6 };
            let (mut g, mut t, mut s, mut re) =
                (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for _ in 0..iters {
                let mut store = Store::new(&engine, ());
                let instance = Instance::new(&mut store, &module, &[])?;
                let memory = instance.get_memory(&mut store, "memory").unwrap();
                let cur = memory.data_size(&store);
                let grow = instance.get_typed_func::<i32, i32>(&mut store, "growonly")?;
                let touch = instance.get_typed_func::<(i32, i32), i32>(&mut store, "touch")?;

                if mode == Mode::Pool {
                    prefill_pool(&pool, delta);
                }
                let t0 = std::time::Instant::now();
                let r = grow.call(&mut store, dp as i32)?;
                g.push(elapsed(t0));
                assert!(r >= 0);
                let t0 = std::time::Instant::now();
                touch.call(&mut store, (cur as i32, delta as i32))?;
                t.push(elapsed(t0));

                if mode == Mode::Pool {
                    let pm = memory
                        .linear_memory::<PoolMemory, _>(&store)
                        .expect("pool memory");
                    let t0 = std::time::Instant::now();
                    pm.shrink_now(cur)?;
                    s.push(elapsed(t0));
                    prefill_pool(&pool, delta);
                    let t0 = std::time::Instant::now();
                    pm.ensure_populated(cur, delta)?;
                    re.push(elapsed(t0));
                }
            }
            let (sh, ree) = if s.is_empty() {
                ("N/A".to_string(), "N/A".to_string())
            } else {
                (format!("{:.1}", med(s)), format!("{:.1}", med(re)))
            };
            println!(
                "{} {:.1} {:.1} {} {}",
                dp as f64 * 0.0625,
                med(g),
                med(t),
                sh,
                ree
            );
        }
        Ok(())
    }

    pub fn run() -> wasmtime::Result<()> {
        arm(Mode::Lazy)?;
        println!();
        arm(Mode::Populate)?;
        println!();
        arm(Mode::Pool)?;
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn main() -> wasmtime::Result<()> {
    pooled_memory_example::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("this example requires Linux (mmap/mremap/madvise)");
}
