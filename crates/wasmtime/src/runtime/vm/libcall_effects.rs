//! Debug-only checks that libcalls stay within their declared effects.
//!
//! Compiled code trusts a libcall's declared `LibcallEffects` when optimizing
//! memory accesses around calls to it, so a libcall that accesses a field it
//! did not declare can cause a miscompile. To catch that in tests, each libcall
//! passes its declared effects, as a `LibcallEffectsRef`, down to every access
//! of a `#[checked]` `VM*` type's field, which is wrapped in `Checked`, and to
//! every operation whose effects no declaration can describe. Code outside of
//! libcalls passes `LibcallEffectsRef::ALL`.
//!
//! The checks only exist with `debug_assertions`; otherwise everything here is
//! a no-op.

use crate::runtime::vm::{VMLazyThread, VmPtr};
use core::cell::UnsafeCell;
use core::fmt;
use core::marker::PhantomData;
use wasmtime_environ::{LibcallEffects, VmField};

/// The declared effects of the libcall, if any, that an operation is
/// performed on behalf of.
///
/// This is a zero-sized type without `debug_assertions`.
#[derive(Clone, Copy)]
pub struct LibcallEffectsRef {
    #[cfg(debug_assertions)]
    effects: &'static LibcallEffects,
}

impl LibcallEffectsRef {
    /// The effects of code that is not running on behalf of a libcall with
    /// restricted effects.
    pub const ALL: Self = LibcallEffectsRef {
        #[cfg(debug_assertions)]
        effects: &LibcallEffects::ALL,
    };
}

impl From<&'static LibcallEffects> for LibcallEffectsRef {
    #[inline]
    fn from(effects: &'static LibcallEffects) -> Self {
        #[cfg(not(debug_assertions))]
        let _ = effects;
        LibcallEffectsRef {
            #[cfg(debug_assertions)]
            effects,
        }
    }
}

impl fmt::Debug for LibcallEffectsRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("LibcallEffectsRef");
        #[cfg(debug_assertions)]
        s.field("effects", self.effects);
        s.finish_non_exhaustive()
    }
}

/// Assert that `effects` may read `field`.
#[inline]
pub fn check_read(effects: LibcallEffectsRef, field: VmField) {
    #[cfg(debug_assertions)]
    assert!(
        effects.effects.may_read(field),
        "libcall read `{field:?}`, which is not in its declared reads",
    );
    #[cfg(not(debug_assertions))]
    let _ = (effects, field);
}

/// Assert that `effects` may write `field`.
#[inline]
pub fn check_write(effects: LibcallEffectsRef, field: VmField) {
    #[cfg(debug_assertions)]
    assert!(
        effects.effects.may_write(field),
        "libcall wrote `{field:?}`, which is not in its declared writes",
    );
    #[cfg(not(debug_assertions))]
    let _ = (effects, field);
}

/// Assert that `effects` may read and write anything.
///
/// For operations whose effects no declaration can describe, such as running
/// Wasm.
#[inline]
pub fn deny(effects: LibcallEffectsRef, what: &str) {
    #[cfg(debug_assertions)]
    assert!(
        effects.effects.is_all(),
        "{what} in a libcall with restricted declared effects",
    );
    #[cfg(not(debug_assertions))]
    let _ = (effects, what);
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
/// the declared effects of the libcall, if any, that accesses it.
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
    /// This counts as a write, since the new field is presumably
    /// about to be stored where compiled code can see it.
    #[inline]
    pub fn new(effects: LibcallEffectsRef, value: S::Value) -> Self {
        check_write(effects, F::FIELD);
        Checked {
            storage: S::new(value),
            field: PhantomData,
        }
    }

    /// Read this field.
    #[inline]
    pub fn get(&self, effects: LibcallEffectsRef) -> S::Value {
        check_read(effects, F::FIELD);
        self.storage.get()
    }

    /// Write this field.
    #[inline]
    pub fn set(&mut self, effects: LibcallEffectsRef, value: S::Value) {
        check_write(effects, F::FIELD);
        self.storage.set(value);
    }

    /// Write this field, returning its old value.
    #[inline]
    pub fn replace(&mut self, effects: LibcallEffectsRef, value: S::Value) -> S::Value {
        let old = self.get(effects);
        self.set(effects, value);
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
    /// Create an aggregate field holding `value`.
    #[inline]
    pub fn new(effects: LibcallEffectsRef, value: T) -> Self {
        deny(effects, "creating an aggregate field");
        CheckedAggregate(value)
    }

    /// Borrow this aggregate.
    #[inline]
    pub fn get_ref(&self, effects: LibcallEffectsRef) -> &T {
        deny(effects, "reading an aggregate field");
        &self.0
    }

    /// Mutably borrow this aggregate.
    #[inline]
    pub fn get_mut(&mut self, effects: LibcallEffectsRef) -> &mut T {
        deny(effects, "writing an aggregate field");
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

    fn only_parent() -> LibcallEffectsRef {
        (&ONLY_PARENT).into()
    }

    #[test]
    fn unrestricted() {
        check_read(LibcallEffectsRef::ALL, OTHER);
        check_write(LibcallEffectsRef::ALL, OTHER);
        deny(LibcallEffectsRef::ALL, "nothing");
    }

    #[test]
    fn declared_accesses_are_allowed() {
        check_read(only_parent(), PARENT);
        check_write(only_parent(), PARENT);
    }

    #[test]
    #[should_panic(expected = "which is not in its declared reads")]
    fn undeclared_read() {
        check_read(only_parent(), OTHER);
    }

    #[test]
    #[should_panic(expected = "which is not in its declared writes")]
    fn undeclared_write() {
        check_write(only_parent(), OTHER);
    }

    #[test]
    #[should_panic(expected = "running Wasm in a libcall with restricted declared effects")]
    fn deny_in_restricted_libcall() {
        deny(only_parent(), "running Wasm");
    }

    #[test]
    fn checked_fields() {
        let mut field = Checked::<u32, OtherField>::new(LibcallEffectsRef::ALL, 0);
        field.set(LibcallEffectsRef::ALL, 1);
        assert_eq!(field.replace(LibcallEffectsRef::ALL, 2), 1);
        assert_eq!(field.get(LibcallEffectsRef::ALL), 2);
        assert!(std::panic::catch_unwind(|| field.get(only_parent())).is_err());
    }

    struct OtherField;

    impl CheckedFieldName for OtherField {
        const FIELD: VmField = OTHER;
    }
}
