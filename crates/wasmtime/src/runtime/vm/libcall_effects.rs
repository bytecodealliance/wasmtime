//! Debug-only checks that libcalls stay within their declared effects.
//!
//! Compiled code trusts a libcall's declared `LibcallEffects` when optimizing
//! memory accesses around calls to it, so a libcall that accesses a field it
//! did not declare can cause a miscompile. To catch that in tests, each store
//! has a `LibcallEffectsSlot` holding the declared effects of the libcall
//! running on it, if any. A libcall installs its effects there while its body
//! runs, not including the store's call hooks around it.
//!
//! Each access of a `#[checked]` `VM*` type's field, which is wrapped in
//! `Checked`, names the store that owns the field and is checked against that
//! store's effects. Code that uses some other store from within a libcall,
//! such as an embedder's logger, is therefore unaffected.
//!
//! The checks only exist with `debug_assertions`; otherwise everything here is
//! a no-op.

use crate::runtime::vm::{VMLazyThread, VmPtr};
use core::cell::UnsafeCell;
use core::fmt;
use core::marker::PhantomData;
use wasmtime_environ::{LibcallEffects, VmField};

#[cfg(debug_assertions)]
use {
    crate::prelude::*,
    alloc::sync::Arc,
    core::sync::atomic::{AtomicPtr, Ordering::Relaxed},
};

/// A store's current libcall effects: those of the libcall running on it, or
/// `LibcallEffects::ALL` if there is none.
///
/// Clones share the same effects.
#[derive(Clone)]
pub struct LibcallEffectsSlot {
    /// Always a `&'static LibcallEffects`. A lock here could allocate when
    /// first used, which must not happen outside of fallible creation.
    #[cfg(debug_assertions)]
    current: Arc<AtomicPtr<LibcallEffects>>,
}

impl LibcallEffectsSlot {
    /// Create a slot holding `LibcallEffects::ALL`.
    pub fn new() -> Result<Self, crate::error::OutOfMemory> {
        Ok(LibcallEffectsSlot {
            #[cfg(debug_assertions)]
            current: try_new::<Arc<_>>(AtomicPtr::new(
                core::ptr::from_ref(&LibcallEffects::ALL).cast_mut(),
            ))?,
        })
    }

    #[cfg(debug_assertions)]
    fn get(&self) -> &'static LibcallEffects {
        // SAFETY: `current` only ever holds pointers made from
        // `&'static LibcallEffects`, and nothing writes through them.
        unsafe { &*self.current.load(Relaxed) }
    }

    #[cfg(debug_assertions)]
    #[cfg_attr(
        not(feature = "component-model"),
        allow(dead_code, reason = "only component libcalls declare their effects")
    )]
    fn replace(&self, effects: &'static LibcallEffects) -> &'static LibcallEffects {
        let prev = self
            .current
            .swap(core::ptr::from_ref(effects).cast_mut(), Relaxed);
        // SAFETY: as in `get`.
        unsafe { &*prev }
    }
}

impl fmt::Debug for LibcallEffectsSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("LibcallEffectsSlot");
        #[cfg(debug_assertions)]
        s.field("current", &self.get());
        s.finish_non_exhaustive()
    }
}

/// A borrowed handle to the `LibcallEffectsSlot` of the store that owns a
/// checked field or performs a denied operation.
///
/// This is what the checks take, via `Into`, so that callers can pass a
/// store, such as a `&StoreOpaque`, directly.
#[derive(Clone, Copy)]
pub struct LibcallEffectsRef<'a> {
    #[cfg(debug_assertions)]
    slot: &'a LibcallEffectsSlot,
    #[cfg(not(debug_assertions))]
    slot: PhantomData<&'a LibcallEffectsSlot>,
}

impl<'a> From<&'a LibcallEffectsSlot> for LibcallEffectsRef<'a> {
    #[inline]
    fn from(slot: &'a LibcallEffectsSlot) -> Self {
        #[cfg(not(debug_assertions))]
        let _ = slot;
        LibcallEffectsRef {
            #[cfg(debug_assertions)]
            slot,
            #[cfg(not(debug_assertions))]
            slot: PhantomData,
        }
    }
}

/// Installs a libcall's declared effects in its store's slot for as long as
/// it is alive, and restores the previous ones when dropped.
#[must_use]
#[cfg_attr(
    not(feature = "component-model"),
    allow(dead_code, reason = "only component libcalls declare their effects")
)]
pub struct LibcallEffectsGuard {
    #[cfg(debug_assertions)]
    slot: LibcallEffectsSlot,
    #[cfg(debug_assertions)]
    prev: &'static LibcallEffects,
}

#[cfg_attr(
    not(feature = "component-model"),
    allow(dead_code, reason = "only component libcalls declare their effects")
)]
impl LibcallEffectsGuard {
    /// Install `effects` as the declared effects of the libcall running on
    /// `slot`'s store.
    #[inline]
    pub fn new(slot: &LibcallEffectsSlot, effects: &'static LibcallEffects) -> Self {
        #[cfg(debug_assertions)]
        {
            LibcallEffectsGuard {
                slot: slot.clone(),
                prev: slot.replace(effects),
            }
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (slot, effects);
            LibcallEffectsGuard {}
        }
    }
}

impl Drop for LibcallEffectsGuard {
    #[inline]
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        self.slot.replace(self.prev);
    }
}

/// Assert that the libcall running on `store`, if any, may read `field`.
#[inline]
pub fn check_read<'a>(store: impl Into<LibcallEffectsRef<'a>>, field: VmField) {
    let store = store.into();
    #[cfg(debug_assertions)]
    assert!(
        store.slot.get().may_read(field),
        "libcall read `{field:?}`, which is not in its declared reads",
    );
    #[cfg(not(debug_assertions))]
    let _ = (store, field);
}

/// Assert that the libcall running on `store`, if any, may write `field`.
#[inline]
pub fn check_write<'a>(store: impl Into<LibcallEffectsRef<'a>>, field: VmField) {
    let store = store.into();
    #[cfg(debug_assertions)]
    assert!(
        store.slot.get().may_write(field),
        "libcall wrote `{field:?}`, which is not in its declared writes",
    );
    #[cfg(not(debug_assertions))]
    let _ = (store, field);
}

/// Assert that the libcall running on `store`, if any, may read and write
/// anything.
///
/// For operations whose effects no declaration can describe, such as running
/// Wasm.
#[inline]
pub fn deny<'a>(store: impl Into<LibcallEffectsRef<'a>>, what: &str) {
    let store = store.into();
    #[cfg(debug_assertions)]
    assert!(
        store.slot.get().is_all(),
        "{what} in a libcall with restricted declared effects",
    );
    #[cfg(not(debug_assertions))]
    let _ = (store, what);
}

/// Names the field of a `#[checked]` `VM*` type that a `Checked` holds.
pub trait CheckedFieldName {
    /// The field.
    const FIELD: VmField;
}

/// How a `Checked` field is stored: either directly or, for fields that
/// compiled code writes, in an `UnsafeCell`.
pub trait CheckedStorage {
    /// The field's value.
    type Value: Copy;

    /// Store `value`.
    fn new(value: Self::Value) -> Self;

    /// Read the stored value.
    fn get(&self) -> Self::Value;

    /// Overwrite the stored value.
    fn set(&mut self, value: Self::Value);
}

impl<T: Copy> CheckedStorage for UnsafeCell<T> {
    type Value = T;

    #[inline]
    fn new(value: T) -> Self {
        UnsafeCell::new(value)
    }

    #[inline]
    fn get(&self) -> T {
        // SAFETY: only this thread's host code and the compiled code it calls
        // access `VM*` fields, and neither holds a reference into the cell
        // across this read.
        unsafe { *UnsafeCell::get(self) }
    }

    #[inline]
    fn set(&mut self, value: T) {
        *self.get_mut() = value;
    }
}

macro_rules! impl_plain_checked_storage {
    ( $( [ $($generics:tt)* ] $ty:ty ),* $(,)? ) => {
        $(
            impl<$($generics)*> CheckedStorage for $ty {
                type Value = Self;

                #[inline]
                fn new(value: Self) -> Self {
                    value
                }

                #[inline]
                fn get(&self) -> Self {
                    *self
                }

                #[inline]
                fn set(&mut self, value: Self) {
                    *self = value;
                }
            }
        )*
    };
}

impl_plain_checked_storage! {
    [] u32,
    [] usize,
    [] VMLazyThread,
    [const N: usize] [u32; N],
    [T] VmPtr<T>,
    [T] Option<VmPtr<T>>,
}

/// A field of a `#[checked]` `VM*` type, whose accesses are checked against
/// the declared effects of the libcall running on the field's store.
///
/// `S` is how the field is stored and `F` names it. This has the same layout as
/// `S`, so code that must not create references, such as signal handlers, may
/// cast a raw pointer to it into a raw pointer to `S`, forgoing the checks.
#[repr(transparent)]
pub struct Checked<S, F> {
    storage: S,
    field: PhantomData<F>,
}

impl<S: CheckedStorage, F: CheckedFieldName> Checked<S, F> {
    /// Create a field holding `value`.
    ///
    /// This counts as a write by `store`, since the new field is presumably
    /// about to be stored where compiled code can see it.
    #[inline]
    pub fn new<'a>(store: impl Into<LibcallEffectsRef<'a>>, value: S::Value) -> Self {
        check_write(store, F::FIELD);
        Checked {
            storage: S::new(value),
            field: PhantomData,
        }
    }

    /// Read this field, which `store` owns.
    #[inline]
    pub fn get<'a>(&self, store: impl Into<LibcallEffectsRef<'a>>) -> S::Value {
        check_read(store, F::FIELD);
        self.storage.get()
    }

    /// Write this field, which `store` owns.
    #[inline]
    pub fn set<'a>(&mut self, store: impl Into<LibcallEffectsRef<'a>>, value: S::Value) {
        check_write(store, F::FIELD);
        self.storage.set(value);
    }

    /// Write this field, which `store` owns, returning its old value.
    #[inline]
    pub fn replace<'a>(
        &mut self,
        store: impl Into<LibcallEffectsRef<'a>>,
        value: S::Value,
    ) -> S::Value {
        let store = store.into();
        let old = self.get(store);
        self.set(store, value);
        old
    }
}

impl<S, F> Checked<S, F> {
    /// Create a field holding `storage`, for use in constants.
    ///
    /// This is unchecked: a constant is checked wherever it is copied to.
    #[inline]
    pub const fn new_const(storage: S) -> Self {
        Checked {
            storage,
            field: PhantomData,
        }
    }
}

impl<S, F> Checked<S, F> {
    /// Get a raw pointer to this field's storage, bypassing the checks.
    ///
    /// This is for code that never runs within a libcall whose effects are
    /// restricted, such as Wasm entry and exit and signal handlers, and that
    /// must not create references to the field.
    #[inline]
    pub fn storage_ptr(this: *const Self) -> *const S {
        this.cast()
    }
}

impl<S: Copy, F> Clone for Checked<S, F> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<S: Copy, F> Copy for Checked<S, F> {}

impl<S: CheckedStorage, F: CheckedFieldName> fmt::Debug for Checked<S, F>
where
    S::Value: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.storage.get().fmt(f)
    }
}

/// An `#[aggregate]` field of a `#[checked]` `VM*` type.
///
/// An aggregate's interior is named through its own type, which is not
/// necessarily checked, so libcalls with restricted effects may not access it
/// at all.
#[repr(transparent)]
pub struct CheckedAggregate<T>(T);

impl<T> CheckedAggregate<T> {
    /// Create an aggregate field holding `value`, for `store`.
    #[inline]
    pub fn new<'a>(store: impl Into<LibcallEffectsRef<'a>>, value: T) -> Self {
        deny(store, "creating an aggregate field");
        CheckedAggregate(value)
    }

    /// Borrow this aggregate, which `store` owns.
    #[inline]
    pub fn get_ref<'a>(&self, store: impl Into<LibcallEffectsRef<'a>>) -> &T {
        deny(store, "reading an aggregate field");
        &self.0
    }

    /// Mutably borrow this aggregate, which `store` owns.
    #[inline]
    pub fn get_mut<'a>(&mut self, store: impl Into<LibcallEffectsRef<'a>>) -> &mut T {
        deny(store, "writing an aggregate field");
        &mut self.0
    }

    /// Get a raw pointer to this aggregate, bypassing the checks.
    ///
    /// See `Checked::storage_ptr`.
    #[inline]
    pub fn storage_ptr(this: *const Self) -> *const T {
        this.cast()
    }
}

impl<T: fmt::Debug> fmt::Debug for CheckedAggregate<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use wasmtime_environ::vm_field;

    const PARENT: VmField = VmField::VMDeferredThread(vm_field::VMDeferredThread::parent);
    const OTHER: VmField = VmField::VMDeferredThread(vm_field::VMDeferredThread::callee_async);

    const ONLY_PARENT: LibcallEffects = LibcallEffects {
        reads: Some(&[PARENT]),
        writes: Some(&[PARENT]),
    };

    fn slot() -> LibcallEffectsSlot {
        LibcallEffectsSlot::new().unwrap()
    }

    #[test]
    fn unrestricted_outside_libcalls() {
        let a = slot();
        check_read(&a, OTHER);
        check_write(&a, OTHER);
    }

    #[test]
    fn declared_accesses_are_allowed() {
        let a = slot();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        check_read(&a, PARENT);
        check_write(&a, PARENT);
    }

    #[test]
    #[should_panic(expected = "which is not in its declared reads")]
    fn undeclared_read() {
        let a = slot();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        check_read(&a, OTHER);
    }

    #[test]
    #[should_panic(expected = "which is not in its declared writes")]
    fn undeclared_write() {
        let a = slot();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        check_write(&a, OTHER);
    }

    #[test]
    fn deny_outside_libcalls() {
        deny(&slot(), "nothing");
    }

    #[test]
    #[should_panic(expected = "running Wasm in a libcall with restricted declared effects")]
    fn deny_in_restricted_libcall() {
        let a = slot();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        deny(&a, "running Wasm");
    }

    #[test]
    fn guards_nest() {
        let a = slot();
        {
            let _outer = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
            {
                let _inner = LibcallEffectsGuard::new(&a, &LibcallEffects::ALL);
                check_write(&a, OTHER);
            }
            assert!(std::panic::catch_unwind(|| check_write(&a, OTHER)).is_err());
        }
        check_write(&a, OTHER);
    }

    #[test]
    fn clones_share_effects() {
        let a = slot();
        let a2 = a.clone();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        assert!(std::panic::catch_unwind(|| check_write(&a2, OTHER)).is_err());
    }

    #[test]
    fn other_stores_are_unrestricted() {
        let a = slot();
        let b = slot();
        let _guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        check_read(&b, OTHER);
        check_write(&b, OTHER);
        deny(&b, "running Wasm");
        let mut field = Checked::<u32, OtherField>::new(&b, 0);
        field.set(&b, 1);
        assert_eq!(field.replace(&b, 2), 1);
        assert_eq!(field.get(&b), 2);
        CheckedAggregate::new(&b, ()).get_mut(&b);

        // The restricted store is still checked.
        assert!(std::panic::catch_unwind(|| check_write(&a, OTHER)).is_err());
        assert!(std::panic::catch_unwind(|| deny(&a, "running Wasm")).is_err());
    }

    #[test]
    fn guards_on_different_stores_are_independent() {
        let a = slot();
        let b = slot();
        let _a_guard = LibcallEffectsGuard::new(&a, &ONLY_PARENT);
        {
            let _b_guard = LibcallEffectsGuard::new(&b, &ONLY_PARENT);
            assert!(std::panic::catch_unwind(|| check_write(&b, OTHER)).is_err());
        }
        check_write(&b, OTHER);
        assert!(std::panic::catch_unwind(|| check_write(&a, OTHER)).is_err());
    }

    struct OtherField;

    impl CheckedFieldName for OtherField {
        const FIELD: VmField = OTHER;
    }
}
