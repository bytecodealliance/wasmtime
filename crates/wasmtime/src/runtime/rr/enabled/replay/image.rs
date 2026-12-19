//! Images of guest state at checkpoints.
//!
//! An image is a persistent immutable data structure (i.e., can be
//! cloned cheaply, updated in a way that does not mutate original
//! clones, and shares structure to make those updated copies cheap).
//!
//! Images are implemented as *radix tries* (see `radix_tree`): each
//! base-16 digit of the page number (where a "page" is an arbitrary unit
//! of memory that we choose, not necessarily a hardware page) indexes one
//! level of the tree. When a clone of an image updates some page, we
//! clone the spine of the tree down to that updated page.
//!
//! Images are captured from linear memories, and from GC heaps, via a
//! watchpoint-based mechanism: we initially mark every byte in a page as
//! clean via a new bit (`WATCH_CLEAN`), and we track which regions of
//! memory are dirty so that a new image from the updated memory state
//! needs only to capture the changed pages.
//!
//! The `History` mechanism then, in concert with an implementation of
//! the `Tracked` trait on a linear memory, allows for efficient
//! capture of incremental snapshots over time. The required protocol
//! is:
//!
//! - The linear-memory implementer keeps a shadow state; we are
//!   allowed to manage dirty/clean bits within that shadow state.
//!
//! - The linear-memory implementer (more properly, its mutator,
//!   i.e. the Wasm guest) *calls us* via `History::write` when a write
//!   is about to occur to some offset-range within a memory. It is
//!   correct to call this method for every write, but it is preferable
//!   for performance, and permitted, to call it only when the
//!   shadow-state bit indicates "clean" for any part of the range. In
//!   other words, once dirty, writes should not take a slowpath and
//!   call the host again and again; until we take the next snapshot
//!   and re-mark everything clean again.

use super::radix_tree::{RadixKey, RadixTree};
use crate::prelude::*;
use crate::runtime::vm::WATCH_CLEAN;
use alloc::sync::Arc;
use core::ops::Range;
use wasmtime_environ::collections::TryBTreeMap;

/// A page's contents. (There is no fallible allocation of an `Arc<[u8]>`.)
type Page = Arc<Box<[u8]>>;

/// A page of `bytes`, padded with zeros to `len`.
fn new_page(bytes: &[u8], len: usize) -> Result<Page> {
    let mut page = TryVec::with_capacity(len)?;
    page.extend_from_slice(bytes)?;
    page.resize(len, 0)?;
    Ok(try_new::<Arc<_>>(page.into_boxed_slice()?)?)
}

/// The index of a page of a tracked memory, whose size is its [`History`]'s
/// `page_size`: page `i` holds the memory's bytes `i * page_size .. (i + 1) *
/// page_size`, or the part of those that is within the memory's length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PageIndex(usize);

impl RadixKey for PageIndex {
    fn to_index(self) -> usize {
        self.0
    }

    fn from_index(index: usize) -> Self {
        PageIndex(index)
    }
}

/// A persistent map from page indices to their contents.
type PageMap = RadixTree<PageIndex, Page>;

/// The contents of a memory at a checkpoint, which only the [`History`] that
/// captured it can restore.
pub struct Image {
    /// The length at the checkpoint, in bytes.
    len: usize,
    /// The contents at the checkpoint of each page that had been written
    /// since the history began. Every other page still had its original
    /// contents, which are in the history's `base` if the page has been
    /// written since.
    pages: PageMap,
}

/// A copy of the contents of `memory`.
#[cfg(debug_assertions)]
fn copy_contents(memory: &mut dyn Tracked) -> Result<TryVec<u8>> {
    let bytes = memory.bytes_mut();
    let mut copy = TryVec::with_capacity(bytes.len())?;
    copy.extend_from_slice(bytes)?;
    Ok(copy)
}

/// A memory whose contents a [`History`] tracks.
pub trait Tracked {
    fn bytes_mut(&mut self) -> &mut [u8];

    /// The shadow, one byte per byte.
    fn shadow_mut(&mut self) -> &mut [u8];

    /// Sets the shadow value of bytes added when the memory grows.
    fn set_shadow_fill(&mut self, fill: u8);

    /// Resizes the memory to `len` bytes. Bytes that are added read as zero,
    /// and have the fill value in the shadow.
    fn resize(&mut self, len: usize) -> Result<()>;
}

/// Tracks the contents of a memory since its first checkpoint.
///
/// The memory's contents are kept in three layers, from oldest to newest:
/// `base`, `pages`, and the memory itself, where `dirty` says which pages of
/// the memory may differ from `pages`. So, for each page:
///
/// * If it is in `dirty`, its current contents are only in the memory.
/// * Otherwise, its contents are those in `pages`, if it is there.
/// * Otherwise, it has not been written since this history began, and still
///   has its original contents, which are in `base` if it has been written
///   since, on another branch of the history (that was then rewound).
///
/// Every page in `dirty` or in any [`Image`] of this history is in `base`, as
/// a page's original contents are saved the first time that it is written.
/// The memory's shadow has the [`WATCH_CLEAN`] bit set for every byte of a
/// page that is not in `dirty`, and cleared for every byte of one that is.
pub struct History {
    /// The size in bytes of each page; see [`PageIndex`].
    page_size: usize,
    /// The original contents, from when this history began (`History::new`),
    /// of each page that has been written since, on any branch of the
    /// history. These never change.
    base: TryBTreeMap<PageIndex, Page>,
    /// The image of the last checkpoint or restore: the contents at that
    /// point of each page that had been written since this history began.
    /// A page that is not here had its original contents then.
    pages: PageMap,
    /// The pages written since the last checkpoint or restore, which the next
    /// checkpoint copies.
    dirty: TryBTreeMap<PageIndex, ()>,
    /// In debug builds, a copy of the memory's contents at the last
    /// checkpoint or restore, with which each checkpoint checks that every
    /// write to the memory since was reported (see [`History::write`]): that
    /// every page that is not in `dirty` is unchanged.
    #[cfg(debug_assertions)]
    expected: TryVec<u8>,
}

impl History {
    /// Starts tracking `memory`.
    pub fn new(page_size: usize, memory: &mut dyn Tracked) -> Result<Self> {
        assert!(page_size > 0);
        #[cfg(debug_assertions)]
        let expected = copy_contents(memory)?;
        for byte in memory.shadow_mut() {
            *byte |= WATCH_CLEAN;
        }
        memory.set_shadow_fill(WATCH_CLEAN);
        Ok(History {
            page_size,
            base: TryBTreeMap::new(),
            pages: PageMap::default(),
            dirty: TryBTreeMap::new(),
            #[cfg(debug_assertions)]
            expected,
        })
    }

    /// Checks, in debug builds, that every page that is not in `dirty` is
    /// unchanged since the last checkpoint or restore, and so that no write to
    /// the memory went unreported.
    #[cfg(debug_assertions)]
    fn check_unreported_writes(&self, memory: &mut dyn Tracked) {
        let len = memory.bytes_mut().len();
        for index in (0..len.div_ceil(self.page_size)).map(PageIndex) {
            if !self.dirty.contains_key(index) {
                self.check_unchanged(memory, index);
            }
        }
    }

    /// Checks, in debug builds, that page `index`, which is not in `dirty`, is
    /// unchanged since the last checkpoint or restore. Bytes that the memory
    /// gained by growing since are not checked.
    #[cfg(debug_assertions)]
    fn check_unchanged(&self, memory: &mut dyn Tracked, index: PageIndex) {
        let bytes = memory.bytes_mut();
        let range = self.page_range(index, bytes.len().min(self.expected.len()));
        assert!(
            bytes[range.clone()] == self.expected[range.clone()],
            "a write to bytes {range:?} of a tracked memory was not reported"
        );
    }

    /// The bytes of page `index` within a memory of `len` bytes, which may be
    /// fewer than a page, or none.
    fn page_range(&self, index: PageIndex, len: usize) -> Range<usize> {
        let start = index.0.saturating_mul(self.page_size).min(len);
        start..start.saturating_add(self.page_size).min(len)
    }

    /// A copy of page `index` of `bytes`, padded with zeros.
    fn copy_page(&self, bytes: &[u8], index: PageIndex) -> Result<Page> {
        new_page(&bytes[self.page_range(index, bytes.len())], self.page_size)
    }

    /// Sets or clears the [`WATCH_CLEAN`] bit of every byte of page `index`.
    fn set_clean(&self, memory: &mut dyn Tracked, index: PageIndex, clean: bool) {
        let shadow = memory.shadow_mut();
        let range = self.page_range(index, shadow.len());
        for byte in &mut shadow[range] {
            if clean {
                *byte |= WATCH_CLEAN;
            } else {
                *byte &= !WATCH_CLEAN;
            }
        }
    }

    /// Notes that `range` is about to be written.
    pub fn write(&mut self, memory: &mut dyn Tracked, range: Range<usize>) -> Result<()> {
        let pages = range.start / self.page_size..range.end.div_ceil(self.page_size);
        for index in pages.map(PageIndex) {
            if self.dirty.contains_key(index) {
                continue;
            }
            // The page must not have been written yet, or its base would be
            // wrong.
            #[cfg(debug_assertions)]
            self.check_unchanged(memory, index);
            if !self.base.contains_key(index) {
                let page = self.copy_page(memory.bytes_mut(), index)?;
                self.base.insert(index, page)?;
            }
            self.dirty.insert(index, ())?;
            self.set_clean(memory, index, false);
        }
        Ok(())
    }

    /// Captures the memory's current contents.
    pub fn checkpoint(&mut self, memory: &mut dyn Tracked) -> Result<Image> {
        #[cfg(debug_assertions)]
        {
            self.check_unreported_writes(memory);
            self.expected = copy_contents(memory)?;
        }
        let len = memory.bytes_mut().len();
        for (index, ()) in &self.dirty {
            if !self.page_range(index, len).is_empty() {
                let page = self.copy_page(memory.bytes_mut(), index)?;
                self.pages.insert(index, page)?;
            }
            self.set_clean(memory, index, true);
        }
        self.dirty.clear();
        Ok(Image {
            len,
            pages: self.pages.clone(),
        })
    }

    /// Restores the memory's contents to `image`, from this history, by writing
    /// the pages that may differ.
    pub fn restore(&mut self, memory: &mut dyn Tracked, image: &Image) -> Result<()> {
        let changed = PageMap::differences(&self.pages, &image.pages)?;
        memory.resize(image.len)?;
        // Writing a page that is in both of these is harmless.
        let dirty = self.dirty.iter().map(|(index, ())| index);
        for index in changed.iter().copied().chain(dirty) {
            let range = self.page_range(index, image.len);
            if range.is_empty() {
                continue;
            }
            let page = image
                .pages
                .get(index)
                .or_else(|| self.base.get(index))
                .expect("a page that was written has a base");
            let len = range.len();
            memory.bytes_mut()[range].copy_from_slice(&page[..len]);
            self.set_clean(memory, index, true);
        }
        self.dirty.clear();
        self.pages = image.pages.clone();
        #[cfg(debug_assertions)]
        {
            self.expected = copy_contents(memory)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: usize = 16;

    /// A memory with a shadow, which reports writes to clean bytes as compiled
    /// code would.
    #[derive(Default)]
    struct TestMemory {
        bytes: Vec<u8>,
        shadow: Vec<u8>,
        fill: u8,
    }

    impl Tracked for TestMemory {
        fn bytes_mut(&mut self) -> &mut [u8] {
            &mut self.bytes
        }

        fn shadow_mut(&mut self) -> &mut [u8] {
            &mut self.shadow
        }

        fn set_shadow_fill(&mut self, fill: u8) {
            self.fill = fill;
        }

        fn resize(&mut self, len: usize) -> Result<()> {
            self.bytes.resize(len, 0);
            self.shadow.resize(len, self.fill);
            Ok(())
        }
    }

    impl TestMemory {
        fn new(len: usize) -> Self {
            let mut memory = TestMemory::default();
            memory.resize(len).unwrap();
            memory
        }

        /// A guest write: reports the write if any byte is clean, then writes.
        fn store(&mut self, history: &mut History, at: usize, data: &[u8]) {
            let range = at..at + data.len();
            let clean = |b: &u8| b & WATCH_CLEAN != 0;
            if self.shadow[range.clone()].iter().any(clean) {
                history.write(self, range.clone()).unwrap();
            }
            self.bytes[range].copy_from_slice(data);
        }

        fn grow(&mut self, by: usize) {
            self.resize(self.bytes.len() + by).unwrap();
        }
    }

    #[test]
    fn restores_linear_history() {
        let mut memory = TestMemory::new(4 * PAGE);
        memory.bytes[5] = 9; // Contents from before tracking began.
        let mut history = History::new(PAGE, &mut memory).unwrap();
        let start = history.checkpoint(&mut memory).unwrap();
        let start_bytes = memory.bytes.clone();

        memory.store(&mut history, 0, &[1, 2, 3]);
        memory.store(&mut history, 2 * PAGE + 1, &[4]);
        let first = history.checkpoint(&mut memory).unwrap();
        let first_bytes = memory.bytes.clone();
        assert_eq!(history.base.len(), 2);

        memory.store(&mut history, 1, &[7]);
        memory.store(&mut history, 3 * PAGE, &[8; PAGE]);
        let end_bytes = memory.bytes.clone();

        history.restore(&mut memory, &first).unwrap();
        assert_eq!(memory.bytes, first_bytes);
        history.restore(&mut memory, &start).unwrap();
        assert_eq!(memory.bytes, start_bytes);
        assert!(memory.shadow.iter().all(|b| b & WATCH_CLEAN != 0));

        // Restored pages are clean again: writing them is reported.
        memory.store(&mut history, 2 * PAGE + 1, &[4]);
        memory.store(&mut history, 0, &[1, 2, 3]);
        memory.store(&mut history, 1, &[7]);
        memory.store(&mut history, 3 * PAGE, &[8; PAGE]);
        assert_eq!(memory.bytes, end_bytes);
    }

    #[test]
    fn restores_across_branches() {
        let mut memory = TestMemory::new(2 * PAGE);
        let mut history = History::new(PAGE, &mut memory).unwrap();
        let root = history.checkpoint(&mut memory).unwrap();

        // One branch writes page 0, then page 1.
        memory.store(&mut history, 0, &[1]);
        let a1 = history.checkpoint(&mut memory).unwrap();
        let a1_bytes = memory.bytes.clone();
        memory.store(&mut history, PAGE, &[2]);
        let a2 = history.checkpoint(&mut memory).unwrap();
        let a2_bytes = memory.bytes.clone();

        // Another, from the root, writes page 1 differently.
        history.restore(&mut memory, &root).unwrap();
        memory.store(&mut history, PAGE + 1, &[3]);
        let b1 = history.checkpoint(&mut memory).unwrap();
        let b1_bytes = memory.bytes.clone();

        // Jump between the branches in every direction.
        for (image, bytes) in [
            (&a2, &a2_bytes),
            (&b1, &b1_bytes),
            (&a1, &a1_bytes),
            (&a2, &a2_bytes),
            (&root, &vec![0; 2 * PAGE]),
            (&b1, &b1_bytes),
        ] {
            history.restore(&mut memory, image).unwrap();
            assert_eq!(&memory.bytes, bytes);
        }
    }

    #[test]
    fn restores_across_growth() {
        let mut memory = TestMemory::new(PAGE);
        let mut history = History::new(PAGE, &mut memory).unwrap();
        memory.store(&mut history, 0, &[1]);
        let small = history.checkpoint(&mut memory).unwrap();

        memory.grow(2 * PAGE);
        memory.store(&mut history, 2 * PAGE, &[2]);
        let big = history.checkpoint(&mut memory).unwrap();
        let big_bytes = memory.bytes.clone();

        history.restore(&mut memory, &small).unwrap();
        assert_eq!(memory.bytes.len(), PAGE);
        assert_eq!(memory.bytes[0], 1);

        // Growing again on another branch: pages start as zeros and are
        // tracked.
        memory.grow(2 * PAGE);
        assert!(memory.bytes[PAGE..].iter().all(|b| *b == 0));
        memory.store(&mut history, PAGE, &[5]);
        let other = history.checkpoint(&mut memory).unwrap();
        let other_bytes = memory.bytes.clone();

        history.restore(&mut memory, &big).unwrap();
        assert_eq!(memory.bytes, big_bytes);
        history.restore(&mut memory, &other).unwrap();
        assert_eq!(memory.bytes, other_bytes);
    }

    #[test]
    fn dropped_images_free_their_pages() {
        let mut memory = TestMemory::new(PAGE);
        let mut history = History::new(PAGE, &mut memory).unwrap();
        memory.store(&mut history, 0, &[1]);
        let first = history.checkpoint(&mut memory).unwrap();
        let page = Arc::downgrade(first.pages.get(PageIndex(0)).unwrap());
        memory.store(&mut history, 0, &[2]);
        let _second = history.checkpoint(&mut memory).unwrap();
        assert!(page.upgrade().is_some());
        drop(first);
        assert!(page.upgrade().is_none());
    }
}
