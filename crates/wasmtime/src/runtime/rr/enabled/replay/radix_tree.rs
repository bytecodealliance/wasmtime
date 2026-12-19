//! A persistent radix tree: a map from dense integer keys to values that is
//! cheap to clone, and whose clones share everything that has not changed
//! since.
//!
//! # Structure
//!
//! The tree is a radix trie with a fixed fanout of [`FANOUT`], much like a
//! hardware page table. A key is read as a sequence of base-[`FANOUT`] digits,
//! most significant first, and each digit selects a child at one level. For
//! example, in a tree of height 3, key `0x2a7` is found at
//! `root[0x2][0xa][0x7]`. Unlike a HAMT, keys are not hashed, and branches are
//! dense arrays rather than bitmap-compressed ones: the keys that this is used
//! for are small and dense enough for their own digits to spread them well.
//!
//! # Invariants
//!
//! * **Constant depth.** Every leaf is at exactly depth `height`: nodes above
//!   that depth are [`Node::Branch`]es, and nodes at it are [`Node::Leaf`]s. The
//!   path to a leaf depends only on its key and the height. Nothing is split,
//!   merged, rebalanced, or path-compressed. A tree of height 0 holds at most
//!   key 0, as its root.
//! * **Range.** A tree of height `h` holds exactly the keys below `FANOUT^h`.
//!   Inserting a key beyond that range first raises the tree, by putting the
//!   old root under child 0 of a new root, one level at a time. This keeps
//!   every existing key's path below the new levels. The height never
//!   decreases, as nothing is removed.
//! * **Sharing.** A node that is reachable from more than one tree is never
//!   mutated: an insert copies each shared branch on its path before writing
//!   to it (path copying). So cloning a tree is O(1), an insert copies at most
//!   `height` branches, and unchanged subtrees stay shared, by pointer, between
//!   all trees derived from a common ancestor. This is what makes
//!   [`RadixTree::differences`] cheap.

#![allow(dead_code, reason = "replay's checkpoints do not use all of these yet")]

use crate::prelude::*;
use alloc::sync::Arc;
use core::marker::PhantomData;

/// The log2 of the number of children of a [`Node::Branch`]: the number of bits
/// of a key that each level of a tree consumes.
const FANOUT_LOG2: u32 = 4;
const FANOUT: usize = 1 << FANOUT_LOG2;

/// A key of a [`RadixTree`]: a newtype of a dense `usize` index.
pub(super) trait RadixKey: Copy {
    fn to_index(self) -> usize;
    fn from_index(index: usize) -> Self;
}

impl RadixKey for usize {
    fn to_index(self) -> usize {
        self
    }

    fn from_index(index: usize) -> Self {
        index
    }
}

/// A node of a [`RadixTree`]. Nodes are immutable once shared: see
/// [`RadixTree::insert`].
#[derive(Clone)]
enum Node<V> {
    /// An interior node, whose children are indexed by one digit of a key.
    /// `None` is an empty subtree.
    Branch([Option<Arc<Node<V>>>; FANOUT]),
    /// A value, at the depth of all leaves.
    Leaf(V),
}

/// A persistent map from keys `K` to values `V`; see the module docs.
pub(super) struct RadixTree<K, V> {
    root: Option<Arc<Node<V>>>,
    /// The number of levels of branches: the depth of every leaf.
    height: u32,
    _key: PhantomData<fn() -> K>,
}

impl<K, V> Clone for RadixTree<K, V> {
    /// Clones the tree in O(1), sharing all of its nodes.
    fn clone(&self) -> Self {
        RadixTree {
            root: self.root.clone(),
            height: self.height,
            _key: PhantomData,
        }
    }
}

impl<K, V> Default for RadixTree<K, V> {
    fn default() -> Self {
        RadixTree {
            root: None,
            height: 0,
            _key: PhantomData,
        }
    }
}

impl<K: RadixKey, V: Clone> RadixTree<K, V> {
    /// The digit of `index` that selects a child of a branch `level` levels
    /// above the leaves: branches just above the leaves are at level 0, and the
    /// root is at level `height - 1`.
    fn child_index(index: usize, level: u32) -> usize {
        (index >> (FANOUT_LOG2 * level)) % FANOUT
    }

    /// Whether `index` is within the range of a tree of the given height, which
    /// is all indices below `FANOUT^height`.
    fn fits(index: usize, height: u32) -> bool {
        index
            .checked_shr(FANOUT_LOG2 * height)
            .is_none_or(|rest| rest == 0)
    }

    /// Makes this tree at least `height` levels high, without changing its
    /// contents: each new level is a root whose child 0 is the old root. In
    /// other words, this prepends leading zero digits to every key, so that two
    /// trees can be compared level by level.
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

    /// Maps `key` to `value`, replacing any value that it had.
    ///
    /// This raises the tree until it holds `key`, then walks from the root to
    /// the leaf, creating missing branches and copying each branch that is
    /// shared (`Arc::get_mut` fails) before writing to it, so that other trees
    /// that share the branch do not see the change.
    pub fn insert(&mut self, key: K, value: V) -> Result<()> {
        let index = key.to_index();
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
        *slot = Some(try_new::<Arc<_>>(Node::Leaf(value))?);
        Ok(())
    }

    /// The value of `key`, if it has one.
    pub fn get(&self, key: K) -> Option<&V> {
        let index = key.to_index();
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
        let Node::Leaf(value) = &**node else {
            unreachable!()
        };
        Some(value)
    }

    /// The keys whose values may differ between two trees, in increasing order.
    ///
    /// This compares the trees structurally, not by value: it skips each pair
    /// of subtrees that are the same `Arc`, or both empty, and reports every
    /// key for which the trees have different leaves, or only one has a leaf.
    /// So it may report a key whose values are equal in both, for example one
    /// that each tree inserted separately, but it never misses one that
    /// differs. Its cost is proportional to the number of branches on the paths
    /// to the reported keys, not to the size of the trees.
    pub fn differences(a: &Self, b: &Self) -> Result<TryVec<K>> {
        // Raise both to the same height, so that each key has the same path in
        // both. Raising adds new branches only at the top, so subtrees below
        // them are still shared.
        let (mut a, mut b) = (a.clone(), b.clone());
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

    /// Pushes onto `differences` the keys that may differ between subtrees `a`
    /// and `b`, which are `level` levels of branches high and hold the keys
    /// whose leading digits are `prefix`. Children are visited in increasing
    /// order, so keys are pushed in increasing order.
    fn diff(
        a: Option<&Arc<Node<V>>>,
        b: Option<&Arc<Node<V>>>,
        level: u32,
        prefix: usize,
        differences: &mut TryVec<K>,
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
            differences.push(K::from_index(prefix))?;
            return Ok(());
        };
        let child = |node: Option<&Arc<Node<V>>>, i: usize| match node.map(|n| &**n) {
            Some(Node::Branch(children)) => children[i].clone(),
            Some(Node::Leaf(_)) => unreachable!(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    type Tree = RadixTree<usize, u32>;

    fn differences(a: &Tree, b: &Tree) -> Vec<usize> {
        RadixTree::differences(a, b).unwrap().into_iter().collect()
    }

    #[test]
    fn basics() {
        let mut a = Tree::default();
        a.insert(0, 1).unwrap();
        assert_eq!(a.height, 0);
        a.insert(17, 2).unwrap();
        assert_eq!(a.height, 2);
        let mut b = a.clone();
        let far = usize::MAX / 16;
        b.insert(far, 3).unwrap();
        b.insert(17, 4).unwrap();
        for (tree, key, value) in [
            (&a, 0, Some(1)),
            (&a, 1, None),
            (&a, 17, Some(2)),
            (&a, far, None),
            (&b, 0, Some(1)),
            (&b, 17, Some(4)),
            (&b, far, Some(3)),
        ] {
            assert_eq!(tree.get(key).copied(), value);
        }
        assert_eq!(differences(&a, &b), [17, far]);
        assert_eq!(differences(&b, &a), [17, far]);
        assert_eq!(differences(&b, &b), [] as [usize; 0]);
        assert_eq!(differences(&Tree::default(), &b), [0, 17, far]);
    }

    #[test]
    fn largest_key() {
        let mut tree = Tree::default();
        tree.insert(usize::MAX, 1).unwrap();
        tree.insert(0, 2).unwrap();
        assert_eq!(tree.height, usize::BITS / FANOUT_LOG2);
        assert_eq!(tree.get(usize::MAX), Some(&1));
        assert_eq!(tree.get(0), Some(&2));
        assert_eq!(tree.get(1), None);
    }

    #[test]
    fn inserting_shares_unchanged_subtrees() {
        let mut a = Tree::default();
        for key in 0..64 {
            a.insert(key, 0).unwrap();
        }
        let mut b = a.clone();
        b.insert(5, 1).unwrap();
        // Only the subtree of keys 0..16, which holds key 5, was copied.
        let (Some(Node::Branch(a)), Some(Node::Branch(b))) = (a.root.as_deref(), b.root.as_deref())
        else {
            panic!("expected branches")
        };
        let shared = |i: usize| match (&a[i], &b[i]) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        assert!(!shared(0));
        assert!((1..4).all(shared));
    }

    /// An operation on one of the versions of a tree that a test has made.
    #[derive(Debug, Clone)]
    enum Op {
        /// Inserts into a clone of version `.0`, making a new version.
        Insert(usize, usize, u32),
        /// Compares versions `.0` and `.1`.
        Diff(usize, usize),
    }

    fn key() -> impl Strategy<Value = usize> {
        // Mostly small, dense keys, as pages are; and some anywhere.
        prop_oneof![4 => 0..300_usize, 1 => any::<usize>()]
    }

    fn ops() -> impl Strategy<Value = Vec<Op>> {
        let op = prop_oneof![
            3 => (any::<usize>(), key(), any::<u32>()).prop_map(|(v, k, x)| Op::Insert(v, k, x)),
            1 => (any::<usize>(), any::<usize>()).prop_map(|(a, b)| Op::Diff(a, b)),
        ];
        prop::collection::vec(op, 0..200)
    }

    proptest! {
        /// Every version of a tree, made by inserting into clones of earlier
        /// versions, behaves as an independent map, and `differences` reports
        /// every key whose value differs between two versions, in increasing
        /// order, and no key that neither has.
        #[test]
        #[cfg_attr(miri, ignore)]
        fn behaves_as_persistent_maps(ops in ops()) {
            let mut versions = vec![(Tree::default(), BTreeMap::new())];
            for op in ops {
                match op {
                    Op::Insert(version, key, value) => {
                        let (parent, model) = &versions[version % versions.len()];
                        let (mut tree, mut model) = (parent.clone(), model.clone());
                        tree.insert(key, value).unwrap();
                        model.insert(key, value);
                        // Only the new leaf is not shared with the parent.
                        prop_assert_eq!(differences(parent, &tree), [key]);
                        versions.push((tree, model));
                    }
                    Op::Diff(a, b) => {
                        let (ta, ma) = &versions[a % versions.len()];
                        let (tb, mb) = &versions[b % versions.len()];
                        let reported = differences(ta, tb);
                        prop_assert!(reported.windows(2).all(|w| w[0] < w[1]));
                        for key in &reported {
                            prop_assert!(ma.contains_key(key) || mb.contains_key(key));
                        }
                        for key in ma.keys().chain(mb.keys()) {
                            if ma.get(key) != mb.get(key) {
                                prop_assert!(reported.contains(key));
                            }
                        }
                    }
                }
            }
            // Each version has exactly its own model's values, of every key
            // that any version has: none saw another's inserts.
            let keys: BTreeSet<usize> = versions.iter().flat_map(|(_, m)| m.keys().copied()).collect();
            for (tree, model) in &versions {
                for key in &keys {
                    prop_assert_eq!(tree.get(*key), model.get(key));
                }
            }
        }
    }
}
