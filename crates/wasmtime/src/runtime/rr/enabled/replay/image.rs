//! Images of guest state at checkpoints.
//!
//! An image is a persistent immutable data structure (i.e., can be
//! cloned cheaply, updated in a way that does not mutate original
//! clones, and shares structure to make those updated copies cheap).
//!
//! Images are implemented as *radix tries*: each base-16 digit of the
//! page number (where a "page" is an arbitrary unit of memory that we
//! choose, not necessarily a hardware page) indexes one level of the tree.
//! When a clone of an image updates some page, we clone the spine of
//! the tree down to that updated page.
//!
//! Images are captured from linear memories via a watchpoint-based
//! mechanism: we initially mark every byte in a page as clean via a
//! new bit (`WATCH_CLEAN`), and we track which regions of memory are
//! dirty so that a new image from the updated memory state needs only
//! to capture the changed pages.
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

#![allow(dead_code, reason = "replay's checkpoints do not use all of these yet")]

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

/// The log2 of the number of children of a [`Node::Branch`]: the number of bits
/// of a page index that each level of a [`PageMap`] consumes.
const FANOUT_LOG2: u32 = 4;
const FANOUT: usize = 1 << FANOUT_LOG2;

/// A node of a [`PageMap`]. Nodes are immutable once shared: see
/// [`PageMap::insert`].
#[derive(Clone)]
enum Node {
    /// An interior node, whose children are indexed by one digit of a page
    /// index. `None` is an empty subtree.
    Branch([Option<Arc<Node>>; FANOUT]),
    /// A leaf.
    Page(Page),
}

/// A persistent map from page indices to their contents.
///
/// This is a persistent radix trie with a fixed fanout of [`FANOUT`],
/// much like a hardware page table, with path copying for
/// persistence.
///
/// A page index is read as a sequence of base-[`FANOUT`] digits, most
/// significant first, and each digit selects a child at one
/// level. For example, with a height of 3, page `0x2a7` is found at
/// `root[0x2][0xa][0x7]`.
///
/// Every leaf has constant depth. Nodes are not mutated in-place
/// unless they can be proven unshared (via `Arc::get_mut`).
#[derive(Clone, Default)]
struct PageMap {
    root: Option<Arc<Node>>,
    /// The number of levels of branches (i.e., the depth of all
    /// leaves).
    height: u32,
}

impl PageMap {
    /// The digit of `index` that selects a child of a branch `level` levels
    /// above the leaves: branches just above the leaves are at level 0, and the
    /// root is at level `height - 1`.
    fn child_index(index: usize, level: u32) -> usize {
        (index >> (FANOUT_LOG2 * level)) % FANOUT
    }

    /// Whether `index` is within the range of a map of the given height, which
    /// is all indices below `FANOUT^height`.
    fn fits(index: usize, height: u32) -> bool {
        index
            .checked_shr(FANOUT_LOG2 * height)
            .is_none_or(|rest| rest == 0)
    }

    /// Makes this map at least `height` levels high, without changing
    /// its contents: each new level is a root whose child 0 is the
    /// old root.  In other words, prepends leading `0`s to every
    /// index so that two trees can be compared.
    fn raise(&mut self, height: u32) -> Result<()> {
        while self.height < height {
            if let Some(root) = self.root.take() {
                let mut children = [const { None }; FANOUT];
                children[0] = Some(root);
                self.root = Some(try_new::<Arc<_>>(Node::Branch(children))?);
            }
            self.height += 1;
        }
        Ok(())
    }

    /// Sets the content at `index` to `page`, replacing any page it
    /// had.
    ///
    /// This raises the map until it holds `index`, then walks from the root to
    /// the leaf, creating missing branches and copying each branch that is
    /// shared (`Arc::get_mut` fails) before writing to it, so that other maps
    /// that share the branch do not see the change.
    fn insert(&mut self, index: usize, page: Page) -> Result<()> {
        while !Self::fits(index, self.height) {
            self.raise(self.height + 1)?;
        }
        let mut slot = &mut self.root;
        for level in (0..self.height).rev() {
            let node = match slot {
                Some(node) => node,
                None => slot.insert(try_new::<Arc<_>>(Node::Branch([const { None }; FANOUT]))?),
            };
            if Arc::get_mut(node).is_none() {
                *node = try_new::<Arc<_>>(Node::clone(node))?;
            }
            let Some(Node::Branch(children)) = Arc::get_mut(node) else {
                unreachable!()
            };
            slot = &mut children[Self::child_index(index, level)];
        }
        *slot = Some(try_new::<Arc<_>>(Node::Page(page))?);
        Ok(())
    }

    fn get(&self, index: usize) -> Option<&Page> {
        if !Self::fits(index, self.height) {
            return None;
        }
        let mut node = self.root.as_ref()?;
        for level in (0..self.height).rev() {
            let Node::Branch(children) = &**node else {
                unreachable!()
            };
            node = children[Self::child_index(index, level)].as_ref()?;
        }
        let Node::Page(page) = &**node else {
            unreachable!()
        };
        Some(page)
    }

    /// The indices of the pages that may differ between two maps, in increasing
    /// order.
    ///
    /// This compares the maps structurally, not by contents: it skips each pair
    /// of subtrees that are the same `Arc`, or both empty, and reports every
    /// index at which the maps have different leaves or only one has a leaf. So
    /// it may report a page whose contents are equal in both, for example one
    /// that each map inserted separately, but it never misses one that
    /// differs. Its cost is proportional to the number of branches on the paths
    /// to the reported pages, not to the size of the maps.
    ///
    /// The maps are first raised to the same height, so that each index has the
    /// same path in both. Raising adds new branches only at the top, so subtrees
    /// below them are still shared.
    fn differences(mut a: PageMap, mut b: PageMap) -> Result<TryVec<usize>> {
        a.raise(b.height)?;
        b.raise(a.height)?;
        let mut differences = TryVec::new();
        Self::diff(
            a.root.as_ref(),
            b.root.as_ref(),
            a.height,
            0,
            &mut differences,
        )?;
        Ok(differences)
    }

    /// Pushes onto `differences` the indices that may differ between subtrees
    /// `a` and `b`, which are `level` levels of branches high and hold the
    /// indices whose leading digits are `prefix`. Children are visited in
    /// increasing order, so indices are pushed in increasing order.
    fn diff(
        a: Option<&Arc<Node>>,
        b: Option<&Arc<Node>>,
        level: u32,
        prefix: usize,
        differences: &mut TryVec<usize>,
    ) -> Result<()> {
        let same = match (a, b) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return Ok(());
        }
        let Some(level) = level.checked_sub(1) else {
            differences.push(prefix)?;
            return Ok(());
        };
        let child = |node: Option<&'_ Arc<Node>>, i: usize| match node.map(|n| &**n) {
            Some(Node::Branch(children)) => children[i].clone(),
            Some(Node::Page(_)) => unreachable!(),
            None => None,
        };
        for i in 0..FANOUT {
            let (a, b) = (child(a, i), child(b, i));
            let prefix = prefix << FANOUT_LOG2 | i;
            Self::diff(a.as_ref(), b.as_ref(), level, prefix, differences)?;
        }
        Ok(())
    }
}

/// The contents of a memory at a checkpoint.
pub(crate) struct Image {
    /// The length at the checkpoint, in bytes.
    len: usize,
    pages: PageMap,
}

/// A memory whose contents a [`History`] tracks.
pub(crate) trait Tracked {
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
pub(crate) struct History {
    page_size: usize,
    /// The contents, when this history began, of each page that has been
    /// written since.
    base: TryBTreeMap<usize, Page>,
    /// The pages of the last checkpoint or restored image.
    pages: PageMap,
    /// The pages written since.
    dirty: TryBTreeMap<usize, ()>,
}

impl History {
    /// Starts tracking `memory`.
    pub fn new(page_size: usize, memory: &mut dyn Tracked) -> Self {
        assert!(page_size > 0);
        for byte in memory.shadow_mut() {
            *byte |= WATCH_CLEAN;
        }
        memory.set_shadow_fill(WATCH_CLEAN);
        History {
            page_size,
            base: TryBTreeMap::new(),
            pages: PageMap::default(),
            dirty: TryBTreeMap::new(),
        }
    }

    fn page_range(&self, index: usize, len: usize) -> Range<usize> {
        let start = index.saturating_mul(self.page_size).min(len);
        start..start.saturating_add(self.page_size).min(len)
    }

    /// A copy of page `index` of `bytes`, padded with zeros.
    fn copy_page(&self, bytes: &[u8], index: usize) -> Result<Page> {
        new_page(&bytes[self.page_range(index, bytes.len())], self.page_size)
    }

    fn set_clean(&self, memory: &mut dyn Tracked, index: usize, clean: bool) {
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
        for index in range.start / self.page_size..range.end.div_ceil(self.page_size) {
            if self.dirty.contains_key(index) {
                continue;
            }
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
        let changed = PageMap::differences(self.pages.clone(), image.pages.clone())?;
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
    fn page_maps() {
        let page = |b: u8| new_page(&[b], 1).unwrap();
        let mut a = PageMap::default();
        a.insert(0, page(1)).unwrap();
        assert_eq!(a.height, 0);
        a.insert(17, page(2)).unwrap();
        let mut b = a.clone();
        let far = usize::MAX / PAGE;
        b.insert(far, page(3)).unwrap();
        b.insert(17, page(4)).unwrap();
        for (map, index, value) in [
            (&a, 0, Some(1)),
            (&a, 1, None),
            (&a, 17, Some(2)),
            (&a, far, None),
            (&b, 0, Some(1)),
            (&b, 17, Some(4)),
            (&b, far, Some(3)),
        ] {
            assert_eq!(map.get(index).map(|p| p[0]), value);
        }
        let differences = |a: &PageMap, b: &PageMap| {
            PageMap::differences(a.clone(), b.clone())
                .unwrap()
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(differences(&a, &b), [17, far]);
        assert_eq!(differences(&b, &a), [17, far]);
        assert_eq!(differences(&b, &b), [] as [usize; 0]);
        assert_eq!(differences(&PageMap::default(), &b), [0, 17, far]);
    }

    #[test]
    fn restores_linear_history() {
        let mut memory = TestMemory::new(4 * PAGE);
        memory.bytes[5] = 9; // Contents from before tracking began.
        let mut history = History::new(PAGE, &mut memory);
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
        let mut history = History::new(PAGE, &mut memory);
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
        let mut history = History::new(PAGE, &mut memory);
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
        let mut history = History::new(PAGE, &mut memory);
        memory.store(&mut history, 0, &[1]);
        let first = history.checkpoint(&mut memory).unwrap();
        let page = Arc::downgrade(first.pages.get(0).unwrap());
        memory.store(&mut history, 0, &[2]);
        let _second = history.checkpoint(&mut memory).unwrap();
        assert!(page.upgrade().is_some());
        drop(first);
        assert!(page.upgrade().is_none());
    }
}
