use crate::bail_bug;
use crate::store::{AutoAssertNoGc, StoreOpaque};
use crate::{
    AnyRef, ArrayRef, AsContext, AsContextMut, EqRef, ExnRef, ExternRef, Func, HeapTopType,
    HeapType, MaybeRooted, RefType, Rooted, StructRef, Unrooted, V128, ValType, prelude::*,
};
use core::ptr;

pub use crate::runtime::vm::ValRaw;

/// A stub implementation for continuation references.
///
/// This is a placeholder until continuation objects are fully integrated
/// with the GC system (see #10248).
#[derive(Debug, Clone, Copy)]
pub struct ContRef;

/// Possible runtime values that a WebAssembly module can either consume or
/// produce.
///
/// Note that we inline the `enum Ref { ... }` variants into `enum Val { ... }`
/// here as a size optimization.
#[derive(Debug, Clone, Copy)]
pub enum Val {
    // NB: the ordering here is intended to match the ordering in
    // `ValType` to improve codegen when learning the type of a value.
    //
    /// A 32-bit integer.
    I32(i32),

    /// A 64-bit integer.
    I64(i64),

    /// A 32-bit float.
    ///
    /// Note that the raw bits of the float are stored here, and you can use
    /// `f32::from_bits` to create an `f32` value.
    F32(u32),

    /// A 64-bit float.
    ///
    /// Note that the raw bits of the float are stored here, and you can use
    /// `f64::from_bits` to create an `f64` value.
    F64(u64),

    /// A 128-bit number.
    V128(V128),

    /// A function reference.
    FuncRef(Option<Func>),

    /// An external reference.
    ExternRef(Option<MaybeRooted<ExternRef>>),

    /// An internal reference.
    AnyRef(Option<MaybeRooted<AnyRef>>),

    /// An exception reference.
    ExnRef(Option<MaybeRooted<ExnRef>>),

    /// A continuation reference.
    ///
    /// Note: This is currently a stub implementation as continuation objects
    /// are not yet fully integrated with the GC system. See #10248.
    ContRef(Option<ContRef>),
}

macro_rules! accessors {
    ($bind:ident $(($variant:ident($ty:ty) $get:ident $unwrap:ident $cvt:expr))*) => ($(
        /// Attempt to access the underlying value of this `Val`, returning
        /// `None` if it is not the correct type.
        #[inline]
        pub fn $get(&self) -> Option<$ty> {
            if let Val::$variant($bind) = self {
                Some($cvt)
            } else {
                None
            }
        }

        /// Returns the underlying value of this `Val`, panicking if it's the
        /// wrong type.
        ///
        /// # Panics
        ///
        /// Panics if `self` is not of the right type.
        #[inline]
        pub fn $unwrap(&self) -> $ty {
            self.$get().expect(concat!("expected ", stringify!($ty)))
        }
    )*)
}

impl Val {
    /// Returns the null reference for the given heap type.
    #[inline]
    pub fn null_ref(heap_type: &HeapType) -> Val {
        Ref::null(&heap_type).into()
    }

    /// Returns the null function reference value.
    ///
    /// The return value has type `(ref null nofunc)` aka `nullfuncref` and is a
    /// subtype of all function references.
    #[inline]
    pub const fn null_func_ref() -> Val {
        Val::FuncRef(None)
    }

    /// Returns the null external reference value.
    ///
    /// The return value has type `(ref null noextern)` aka `nullexternref` and
    /// is a subtype of all external references.
    #[inline]
    pub const fn null_extern_ref() -> Val {
        Val::ExternRef(None)
    }

    /// Returns the null internal reference value.
    ///
    /// The return value has type `(ref null none)` aka `nullref` and is a
    /// subtype of all internal references.
    #[inline]
    pub const fn null_any_ref() -> Val {
        Val::AnyRef(None)
    }

    /// Returns the default value for the given type, if any exists.
    ///
    /// Returns `None` if there is no default value for the given type (for
    /// example, non-nullable reference types do not have a default value).
    pub fn default_for_ty(ty: &ValType) -> Option<Val> {
        match ty {
            ValType::I32 => Some(Val::I32(0)),
            ValType::I64 => Some(Val::I64(0)),
            ValType::F32 => Some(Val::F32(0)),
            ValType::F64 => Some(Val::F64(0)),
            ValType::V128 => Some(Val::V128(V128::from(0))),
            ValType::Ref(ref_ty) => {
                if ref_ty.is_nullable() {
                    Some(Val::null_ref(ref_ty.heap_type()))
                } else {
                    None
                }
            }
        }
    }

    /// Returns the corresponding [`ValType`] for this `Val`.
    ///
    /// # Errors
    ///
    /// Returns an error if this value is a GC reference that has since been
    /// unrooted.
    ///
    /// # Panics
    ///
    /// Panics if this value is associated with a different store.
    #[inline]
    pub fn ty(&self, store: impl AsContext) -> Result<ValType> {
        self.load_ty(&store.as_context().0)
    }

    #[inline]
    pub(crate) fn load_ty(&self, store: &StoreOpaque) -> Result<ValType> {
        Ok(match self {
            Val::I32(_) => ValType::I32,
            Val::I64(_) => ValType::I64,
            Val::F32(_) => ValType::F32,
            Val::F64(_) => ValType::F64,
            Val::V128(_) => ValType::V128,
            Val::ExternRef(Some(e)) => {
                e.try_gc_ref(store)?;
                ValType::Ref(RefType::new(false, HeapType::Extern))
            }
            Val::ExternRef(None) => ValType::NULLEXTERNREF,
            Val::FuncRef(None) => ValType::NULLFUNCREF,
            Val::FuncRef(Some(f)) => ValType::Ref(RefType::new(
                false,
                HeapType::ConcreteFunc(f.load_ty(store)),
            )),
            Val::AnyRef(None) => ValType::NULLREF,
            Val::AnyRef(Some(a)) => ValType::Ref(RefType::new(false, a.ty_(store)?)),
            Val::ExnRef(None) => ValType::NULLEXNREF,
            Val::ExnRef(Some(e)) => {
                e.try_gc_ref(store)?;
                ValType::Ref(RefType::new(false, HeapType::Exn))
            }
            Val::ContRef(_) => {
                // TODO(#10248): Return proper continuation reference type when available
                return Err(crate::format_err!(
                    "continuation references not yet supported in embedder API"
                ));
            }
        })
    }

    /// Does this value match the given type?
    ///
    /// Returns an error is an underlying `Rooted` has been unrooted.
    ///
    /// # Panics
    ///
    /// Panics if this value is not associated with the given store.
    pub fn matches_ty(&self, store: impl AsContext, ty: &ValType) -> Result<bool> {
        self._matches_ty(&store.as_context().0, ty)
    }

    pub(crate) fn _matches_ty(&self, store: &StoreOpaque, ty: &ValType) -> Result<bool> {
        assert!(self.comes_from_same_store(store));
        assert!(ty.comes_from_same_engine(store.engine()));
        Ok(match (self, ty) {
            (Val::I32(_), ValType::I32)
            | (Val::I64(_), ValType::I64)
            | (Val::F32(_), ValType::F32)
            | (Val::F64(_), ValType::F64)
            | (Val::V128(_), ValType::V128) => true,

            (Val::FuncRef(f), ValType::Ref(ref_ty)) => Ref::from(*f)._matches_ty(store, ref_ty)?,
            (Val::ExternRef(e), ValType::Ref(ref_ty)) => {
                Ref::from(*e)._matches_ty(store, ref_ty)?
            }
            (Val::AnyRef(a), ValType::Ref(ref_ty)) => Ref::from(*a)._matches_ty(store, ref_ty)?,
            (Val::ExnRef(e), ValType::Ref(ref_ty)) => Ref::from(*e)._matches_ty(store, ref_ty)?,

            (Val::I32(_), _)
            | (Val::I64(_), _)
            | (Val::F32(_), _)
            | (Val::F64(_), _)
            | (Val::V128(_), _)
            | (Val::FuncRef(_), _)
            | (Val::ExternRef(_), _)
            | (Val::AnyRef(_), _)
            | (Val::ExnRef(_), _)
            | (Val::ContRef(_), _) => false,
        })
    }

    pub(crate) fn ensure_matches_ty(&self, store: &StoreOpaque, ty: &ValType) -> Result<()> {
        if !self.comes_from_same_store(store) {
            bail!("value used with wrong store")
        }
        if !ty.comes_from_same_engine(store.engine()) {
            bail!("type used with wrong engine")
        }
        if self._matches_ty(store, ty)? {
            Ok(())
        } else {
            let actual_ty = self.load_ty(store)?;
            bail!("type mismatch: expected {ty}, found {actual_ty}")
        }
    }

    /// Convenience method to convert this [`Val`] into a [`ValRaw`].
    ///
    /// Returns an error if this value is a GC reference and the GC reference
    /// has been unrooted.
    ///
    /// # Safety
    ///
    /// The returned [`ValRaw`] does not carry type information and is only safe
    /// to use within the context of this store itself. For more information see
    /// [`ExternRef::to_raw`] and [`Func::to_raw`].
    pub fn to_raw(&self, mut store: impl AsContextMut) -> Result<ValRaw> {
        let mut store = AutoAssertNoGc::new(store.as_context_mut().0);
        self.to_raw_(&mut store)
    }

    pub(crate) fn to_raw_(&self, store: &mut AutoAssertNoGc) -> Result<ValRaw> {
        match self {
            Val::I32(i) => Ok(ValRaw::i32(*i)),
            Val::I64(i) => Ok(ValRaw::i64(*i)),
            Val::F32(u) => Ok(ValRaw::f32(*u)),
            Val::F64(u) => Ok(ValRaw::f64(*u)),
            Val::V128(b) => Ok(ValRaw::v128(b.as_u128())),
            Val::ExternRef(e) => Ok(ValRaw::externref(MaybeRooted::option_to_raw(
                e.as_ref(),
                store,
            )?)),
            Val::AnyRef(e) => Ok(ValRaw::anyref(MaybeRooted::option_to_raw(
                e.as_ref(),
                store,
            )?)),
            Val::ExnRef(e) => Ok(ValRaw::exnref(MaybeRooted::option_to_raw(
                e.as_ref(),
                store,
            )?)),
            Val::FuncRef(f) => Ok(ValRaw::funcref(match f {
                Some(f) => f.to_raw_(store),
                None => ptr::null_mut(),
            })),
            Val::ContRef(_) => {
                // TODO(#10248): Implement proper continuation reference to_raw conversion
                Err(crate::format_err!(
                    "continuation references not yet supported in to_raw conversion"
                ))
            }
        }
    }

    /// Convenience method to convert a [`ValRaw`] into a [`Val`].
    ///
    /// GC references are rooted in the current LIFO rooting scope
    /// ([`MaybeRooted::Rooted`]), since nothing else keeps a raw value's
    /// object alive.
    ///
    /// # Errors
    ///
    /// An error may be returned if `raw` indicates a corrupted GC heap or GC
    /// value, for example. Errors are not guaranteed, however, hence the
    /// `unsafe` nature of this API.
    ///
    /// # Unsafety
    ///
    /// This method is unsafe for the reasons that [`ExternRef::from_raw`] and
    /// [`Func::from_raw`] are unsafe. Additionally there's no guarantee
    /// otherwise that `raw` should have the type `ty` specified.
    pub unsafe fn from_raw(mut store: impl AsContextMut, raw: ValRaw, ty: ValType) -> Result<Val> {
        let mut store = AutoAssertNoGc::new(store.as_context_mut().0);
        // SAFETY: `_from_raw` has the same contract as this function.
        unsafe { Self::_from_raw(&mut store, raw, &ty) }
    }

    /// Same as [`Self::from_raw`], but with a monomorphic store.
    pub(crate) unsafe fn _from_raw(
        store: &mut AutoAssertNoGc<'_>,
        raw: ValRaw,
        ty: &ValType,
    ) -> Result<Val> {
        Ok(match ty {
            ValType::I32 => Val::I32(raw.get_i32()),
            ValType::I64 => Val::I64(raw.get_i64()),
            ValType::F32 => Val::F32(raw.get_f32()),
            ValType::F64 => Val::F64(raw.get_f64()),
            ValType::V128 => Val::V128(raw.get_v128().into()),
            ValType::Ref(ref_ty) => {
                let ref_ = match ref_ty.heap_type() {
                    // SAFETY: it's a safety contract of this function that the
                    // funcref is valid and owned by the provided store.
                    HeapType::Func | HeapType::ConcreteFunc(_) => unsafe {
                        Func::_from_raw(store, raw.get_funcref()).into()
                    },

                    HeapType::NoFunc => Ref::Func(None),

                    HeapType::NoCont | HeapType::ConcreteCont(_) | HeapType::Cont => {
                        // TODO(#10248): Required to support stack switching in the embedder API.
                        unimplemented!()
                    }

                    HeapType::Extern => {
                        ExternRef::from_raw_rooted(store, raw.get_externref())?.into()
                    }

                    HeapType::NoExtern => Ref::Extern(None),

                    HeapType::Any
                    | HeapType::Eq
                    | HeapType::I31
                    | HeapType::Array
                    | HeapType::ConcreteArray(_)
                    | HeapType::Struct
                    | HeapType::ConcreteStruct(_) => {
                        AnyRef::from_raw_rooted(store, raw.get_anyref())?.into()
                    }

                    HeapType::Exn => ExnRef::from_raw_rooted(store, raw.get_exnref())?.into(),
                    HeapType::NoExn => Ref::Exn(None),

                    HeapType::None => Ref::Any(None),
                };
                if !ref_ty.is_nullable() && ref_.is_null() {
                    bail_bug!("a value of non-nullable type {ref_ty} is null");
                }
                ref_.into()
            }
        })
    }

    /// Like [`Self::_from_raw`], but GC references are returned as unrooted
    /// references, without changing the store's GC heap.
    ///
    /// # Safety
    ///
    /// Same as [`Self::from_raw`].
    pub(crate) unsafe fn from_raw_unrooted_(
        store: &mut StoreOpaque,
        raw: ValRaw,
        ty: &ValType,
    ) -> Result<Val> {
        let ref_ty = match ty {
            ValType::I32 => return Ok(Val::I32(raw.get_i32())),
            ValType::I64 => return Ok(Val::I64(raw.get_i64())),
            ValType::F32 => return Ok(Val::F32(raw.get_f32())),
            ValType::F64 => return Ok(Val::F64(raw.get_f64())),
            ValType::V128 => return Ok(Val::V128(raw.get_v128().into())),
            ValType::Ref(ref_ty) => ref_ty,
        };
        let ref_ = match ref_ty.heap_type().top() {
            // SAFETY: it's a safety contract of this function that the funcref
            // is valid and owned by the provided store.
            HeapTopType::Func => unsafe { Func::_from_raw(store, raw.get_funcref()).into() },
            HeapTopType::Extern => Ref::from(Unrooted::<ExternRef>::from_raw_u32(
                store,
                raw.get_externref(),
            )),
            HeapTopType::Any => {
                Ref::from(Unrooted::<AnyRef>::from_raw_u32(store, raw.get_anyref()))
            }
            HeapTopType::Exn => {
                Ref::from(Unrooted::<ExnRef>::from_raw_u32(store, raw.get_exnref()))
            }
            HeapTopType::Cont => {
                // TODO(#10248): Required to support stack switching in the embedder API.
                unimplemented!()
            }
        };
        if !ref_ty.is_nullable() && ref_.is_null() {
            bail_bug!("a value of non-nullable type {ref_ty} is null");
        }
        Ok(ref_.into())
    }

    accessors! {
        e
        (I32(i32) i32 unwrap_i32 *e)
        (I64(i64) i64 unwrap_i64 *e)
        (F32(f32) f32 unwrap_f32 f32::from_bits(*e))
        (F64(f64) f64 unwrap_f64 f64::from_bits(*e))
        (FuncRef(Option<&Func>) func_ref unwrap_func_ref e.as_ref())
        (ExternRef(Option<&MaybeRooted<ExternRef>>) extern_ref unwrap_extern_ref e.as_ref())
        (AnyRef(Option<&MaybeRooted<AnyRef>>) any_ref unwrap_any_ref e.as_ref())
        (V128(V128) v128 unwrap_v128 *e)
    }

    /// Get this value's underlying reference, if any.
    #[inline]
    pub fn ref_(self) -> Option<Ref> {
        match self {
            Val::FuncRef(f) => Some(Ref::Func(f)),
            Val::ExternRef(e) => Some(Ref::Extern(e)),
            Val::AnyRef(a) => Some(Ref::Any(a)),
            Val::ExnRef(e) => Some(Ref::Exn(e)),
            Val::I32(_) | Val::I64(_) | Val::F32(_) | Val::F64(_) | Val::V128(_) => None,
            Val::ContRef(_) => None, // TODO(#10248): Return proper Ref::Cont when available
        }
    }

    /// Attempt to access the underlying `externref` value of this `Val`.
    ///
    /// If this is not an `externref`, then `None` is returned.
    ///
    /// If this is a null `externref`, then `Some(None)` is returned.
    ///
    /// If this is a non-null `externref`, then `Some(Some(..))` is returned.
    #[inline]
    pub fn externref(&self) -> Option<Option<&MaybeRooted<ExternRef>>> {
        match self {
            Val::ExternRef(None) => Some(None),
            Val::ExternRef(Some(e)) => Some(Some(e)),
            _ => None,
        }
    }

    /// Returns the underlying `externref` value of this `Val`, panicking if it's the
    /// wrong type.
    ///
    /// If this is a null `externref`, then `None` is returned.
    ///
    /// If this is a non-null `externref`, then `Some(..)` is returned.
    ///
    /// # Panics
    ///
    /// Panics if `self` is not a (nullable) `externref`.
    #[inline]
    pub fn unwrap_externref(&self) -> Option<&MaybeRooted<ExternRef>> {
        self.externref().expect("expected externref")
    }

    /// Attempt to access the underlying `anyref` value of this `Val`.
    ///
    /// If this is not an `anyref`, then `None` is returned.
    ///
    /// If this is a null `anyref`, then `Some(None)` is returned.
    ///
    /// If this is a non-null `anyref`, then `Some(Some(..))` is returned.
    #[inline]
    pub fn anyref(&self) -> Option<Option<&MaybeRooted<AnyRef>>> {
        match self {
            Val::AnyRef(None) => Some(None),
            Val::AnyRef(Some(e)) => Some(Some(e)),
            _ => None,
        }
    }

    /// Returns the underlying `anyref` value of this `Val`, panicking if it's the
    /// wrong type.
    ///
    /// If this is a null `anyref`, then `None` is returned.
    ///
    /// If this is a non-null `anyref`, then `Some(..)` is returned.
    ///
    /// # Panics
    ///
    /// Panics if `self` is not a (nullable) `anyref`.
    #[inline]
    pub fn unwrap_anyref(&self) -> Option<&MaybeRooted<AnyRef>> {
        self.anyref().expect("expected anyref")
    }

    /// Attempt to access the underlying `exnref` value of this `Val`.
    ///
    /// If this is not an `exnref`, then `None` is returned.
    ///
    /// If this is a null `exnref`, then `Some(None)` is returned.
    ///
    /// If this is a non-null `exnref`, then `Some(Some(..))` is returned.
    #[inline]
    pub fn exnref(&self) -> Option<Option<&MaybeRooted<ExnRef>>> {
        match self {
            Val::ExnRef(None) => Some(None),
            Val::ExnRef(Some(e)) => Some(Some(e)),
            _ => None,
        }
    }

    /// Returns the underlying `exnref` value of this `Val`, panicking if it's the
    /// wrong type.
    ///
    /// If this is a null `exnref`, then `None` is returned.
    ///
    /// If this is a non-null `exnref`, then `Some(..)` is returned.
    ///
    /// # Panics
    ///
    /// Panics if `self` is not a (nullable) `exnref`.
    #[inline]
    pub fn unwrap_exnref(&self) -> Option<&MaybeRooted<ExnRef>> {
        self.exnref().expect("expected exnref")
    }

    /// Attempt to access the underlying `funcref` value of this `Val`.
    ///
    /// If this is not an `funcref`, then `None` is returned.
    ///
    /// If this is a null `funcref`, then `Some(None)` is returned.
    ///
    /// If this is a non-null `funcref`, then `Some(Some(..))` is returned.
    #[inline]
    pub fn funcref(&self) -> Option<Option<&Func>> {
        match self {
            Val::FuncRef(None) => Some(None),
            Val::FuncRef(Some(f)) => Some(Some(f)),
            _ => None,
        }
    }

    /// Returns the underlying `funcref` value of this `Val`, panicking if it's the
    /// wrong type.
    ///
    /// If this is a null `funcref`, then `None` is returned.
    ///
    /// If this is a non-null `funcref`, then `Some(..)` is returned.
    ///
    /// # Panics
    ///
    /// Panics if `self` is not a (nullable) `funcref`.
    #[inline]
    pub fn unwrap_funcref(&self) -> Option<&Func> {
        self.funcref().expect("expected funcref")
    }

    /// Root any unrooted GC reference in this value, in place, in the current
    /// LIFO rooting scope.
    ///
    /// Afterwards, any GC reference in this value is a
    /// [`MaybeRooted::Rooted`], and so stays valid until that scope exits.
    /// Values that are not GC references, or that are already rooted, are left
    /// unchanged.
    ///
    /// Rooting a reference invalidates every other unrooted reference into the
    /// store's GC heap; use [`Val::ensure_all_rooted`] to root several values
    /// at once.
    ///
    /// # Errors
    ///
    /// Returns an error if this value holds an unrooted GC reference that is
    /// no longer valid.
    ///
    /// # Panics
    ///
    /// Panics if this value is associated with a different store.
    pub fn ensure_rooted(&mut self, mut store: impl AsContextMut) -> Result<()> {
        self.ensure_rooted_(store.as_context_mut().0)
    }

    pub(crate) fn ensure_rooted_(&mut self, store: &mut StoreOpaque) -> Result<()> {
        match self {
            Val::ExternRef(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            Val::AnyRef(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            Val::ExnRef(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            // TODO: handle continuation references here once they are GC objects.
            Val::I32(_)
            | Val::I64(_)
            | Val::F32(_)
            | Val::F64(_)
            | Val::V128(_)
            | Val::FuncRef(_)
            | Val::ExternRef(None)
            | Val::AnyRef(None)
            | Val::ExnRef(None)
            | Val::ContRef(_) => {}
        }
        Ok(())
    }

    /// Root, in place, every GC reference in `vals` that is not rooted
    /// already, in the current LIFO rooting scope; see [`Val::ensure_rooted`].
    ///
    /// Any single rooting operation, such as [`Val::ensure_rooted`],
    /// changes the store's GC heap, and so invalidates *every*
    /// unrooted reference into it, not just the one that was
    /// rooted. Rooting a list of values one at a time therefore fails
    /// at the second unrooted reference. This function solves for
    /// that use-case by providing a batched rooting operation.
    ///
    /// See also [`Rooted::to_all_rooted`] and
    /// [`OwnedRooted::to_all_owned_rooted`](crate::OwnedRooted::to_all_owned_rooted) for lists of [`Unrooted`]
    /// references.
    ///
    /// # Errors
    ///
    /// Returns an error, and roots nothing, if any of `vals` holds an unrooted
    /// GC reference that is no longer valid.
    ///
    /// # Panics
    ///
    /// Panics if any of `vals` is associated with a different store.
    pub fn ensure_all_rooted(mut store: impl AsContextMut, vals: &mut [Val]) -> Result<()> {
        let store = store.as_context_mut().0;
        let mut num_unrooted = 0;
        for val in vals.iter() {
            match val {
                Val::ExternRef(Some(r)) => {
                    r.try_gc_ref(store)?;
                    num_unrooted += usize::from(r.is_unrooted());
                }
                Val::AnyRef(Some(r)) => {
                    r.try_gc_ref(store)?;
                    num_unrooted += usize::from(r.is_unrooted());
                }
                Val::ExnRef(Some(r)) => {
                    r.try_gc_ref(store)?;
                    num_unrooted += usize::from(r.is_unrooted());
                }
                // TODO: handle continuation references here once they are GC objects.
                Val::I32(_)
                | Val::I64(_)
                | Val::F32(_)
                | Val::F64(_)
                | Val::V128(_)
                | Val::FuncRef(_)
                | Val::ExternRef(None)
                | Val::AnyRef(None)
                | Val::ExnRef(None)
                | Val::ContRef(_) => {}
            }
        }
        // Reserve space for all the new roots up front, so that we either root
        // all of `vals` or none of them.
        store.reserve_gc_lifo_roots(num_unrooted)?;
        let mut store = AutoAssertNoGc::new(store);
        for val in vals {
            // These cannot fail, since we reserved capacity above.
            match val {
                Val::ExternRef(Some(r)) => r.ensure_rooted_unchecked(&mut store)?,
                Val::AnyRef(Some(r)) => r.ensure_rooted_unchecked(&mut store)?,
                Val::ExnRef(Some(r)) => r.ensure_rooted_unchecked(&mut store)?,
                // TODO: handle continuation references here once they are GC objects.
                Val::I32(_)
                | Val::I64(_)
                | Val::F32(_)
                | Val::F64(_)
                | Val::V128(_)
                | Val::FuncRef(_)
                | Val::ExternRef(None)
                | Val::AnyRef(None)
                | Val::ExnRef(None)
                | Val::ContRef(_) => {}
            }
        }
        Ok(())
    }

    /// Return an error if this value holds a GC reference that is not rooted.
    ///
    /// APIs that take GC values to store or pass along, such as
    /// [`StructRef::new`] or [`Func::call`], use this to check that their
    /// values are rooted; see [`Val::ensure_rooted`].
    ///
    /// Unrooted `i31` references are allowed: an `i31` is not an object in the
    /// GC heap, so it is always valid, whether or not it is rooted.
    ///
    /// # Errors
    ///
    /// Returns an error if this value holds an unrooted GC reference that is
    /// not an `i31`.
    pub fn validate_rooted(&self) -> Result<()> {
        match self {
            Val::ExternRef(Some(r)) => {
                r.validate_storable()?;
            }
            Val::AnyRef(Some(r)) => {
                r.validate_storable()?;
            }
            Val::ExnRef(Some(r)) => {
                r.validate_storable()?;
            }
            // TODO: handle continuation references here once they are GC objects.
            Val::I32(_)
            | Val::I64(_)
            | Val::F32(_)
            | Val::F64(_)
            | Val::V128(_)
            | Val::FuncRef(_)
            | Val::ExternRef(None)
            | Val::AnyRef(None)
            | Val::ExnRef(None)
            | Val::ContRef(_) => {}
        }
        Ok(())
    }

    /// Get a copy of this value in which any GC reference is rooted; see
    /// [`Val::ensure_rooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this value holds an unrooted GC reference that is
    /// no longer valid.
    ///
    /// # Panics
    ///
    /// Panics if this value is associated with a different store.
    pub fn to_rooted(&self, store: impl AsContextMut) -> Result<Val> {
        let mut val = *self;
        val.ensure_rooted(store)?;
        Ok(val)
    }

    /// Get a copy of this value in which any GC reference is unrooted, and so
    /// valid until the store's GC heap next changes; see [`Unrooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this value holds a GC reference that is no longer
    /// valid.
    ///
    /// # Panics
    ///
    /// Panics if this value is associated with a different store.
    pub fn to_unrooted(&self, store: impl AsContext) -> Result<Val> {
        let store = store.as_context().0;
        Ok(match self {
            Val::ExternRef(Some(r)) => Val::from(r.to_unrooted_(store)?),
            Val::AnyRef(Some(r)) => Val::from(r.to_unrooted_(store)?),
            Val::ExnRef(Some(r)) => Val::from(r.to_unrooted_(store)?),
            // TODO: handle continuation references here once they are GC objects.
            Val::I32(_)
            | Val::I64(_)
            | Val::F32(_)
            | Val::F64(_)
            | Val::V128(_)
            | Val::FuncRef(_)
            | Val::ExternRef(None)
            | Val::AnyRef(None)
            | Val::ExnRef(None)
            | Val::ContRef(_) => *self,
        })
    }

    #[inline]
    pub(crate) fn comes_from_same_store(&self, store: &StoreOpaque) -> bool {
        match self {
            Val::FuncRef(Some(f)) => f.comes_from_same_store(store),
            Val::FuncRef(None) => true,

            Val::ExternRef(Some(x)) => x.comes_from_same_store(store),
            Val::ExternRef(None) => true,

            Val::AnyRef(Some(a)) => a.comes_from_same_store(store),
            Val::AnyRef(None) => true,

            Val::ExnRef(Some(e)) => e.comes_from_same_store(store),
            Val::ExnRef(None) => true,

            // Integers, floats, and vectors have no association with any
            // particular store, so they're always considered as "yes I came
            // from that store",
            Val::I32(_) | Val::I64(_) | Val::F32(_) | Val::F64(_) | Val::V128(_) => true,

            // Continuation references are not yet associated with stores
            Val::ContRef(_) => true, // TODO(#10248): Proper store association when implemented
        }
    }
}

impl From<i32> for Val {
    #[inline]
    fn from(val: i32) -> Val {
        Val::I32(val)
    }
}

impl From<i64> for Val {
    #[inline]
    fn from(val: i64) -> Val {
        Val::I64(val)
    }
}

impl From<f32> for Val {
    #[inline]
    fn from(val: f32) -> Val {
        Val::F32(val.to_bits())
    }
}

impl From<f64> for Val {
    #[inline]
    fn from(val: f64) -> Val {
        Val::F64(val.to_bits())
    }
}

impl From<Ref> for Val {
    #[inline]
    fn from(val: Ref) -> Val {
        match val {
            Ref::Extern(e) => Val::ExternRef(e),
            Ref::Func(f) => Val::FuncRef(f),
            Ref::Any(a) => Val::AnyRef(a),
            Ref::Exn(e) => Val::ExnRef(e),
        }
    }
}

impl From<Rooted<ExternRef>> for Val {
    #[inline]
    fn from(val: Rooted<ExternRef>) -> Val {
        Val::ExternRef(Some(val.into()))
    }
}

impl From<Option<Rooted<ExternRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<ExternRef>>) -> Val {
        Val::ExternRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<ExternRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<ExternRef>) -> Val {
        Val::ExternRef(Some(val))
    }
}

impl From<Option<MaybeRooted<ExternRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<ExternRef>>) -> Val {
        Val::ExternRef(val)
    }
}

impl From<Unrooted<ExternRef>> for Val {
    #[inline]
    fn from(val: Unrooted<ExternRef>) -> Val {
        Val::ExternRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<ExternRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<ExternRef>>) -> Val {
        Val::ExternRef(val.map(Into::into))
    }
}

impl From<Rooted<AnyRef>> for Val {
    #[inline]
    fn from(val: Rooted<AnyRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Rooted<AnyRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<AnyRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<AnyRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<AnyRef>) -> Val {
        Val::AnyRef(Some(val))
    }
}

impl From<Option<MaybeRooted<AnyRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<AnyRef>>) -> Val {
        Val::AnyRef(val)
    }
}

impl From<Unrooted<AnyRef>> for Val {
    #[inline]
    fn from(val: Unrooted<AnyRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<AnyRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<AnyRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Rooted<EqRef>> for Val {
    #[inline]
    fn from(val: Rooted<EqRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Rooted<EqRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<EqRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<EqRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<EqRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<MaybeRooted<EqRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<EqRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Unrooted<EqRef>> for Val {
    #[inline]
    fn from(val: Unrooted<EqRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<EqRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<EqRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Rooted<StructRef>> for Val {
    #[inline]
    fn from(val: Rooted<StructRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Rooted<StructRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<StructRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<StructRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<StructRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<MaybeRooted<StructRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<StructRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Unrooted<StructRef>> for Val {
    #[inline]
    fn from(val: Unrooted<StructRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<StructRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<StructRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Rooted<ArrayRef>> for Val {
    #[inline]
    fn from(val: Rooted<ArrayRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Rooted<ArrayRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<ArrayRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<ArrayRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<ArrayRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<MaybeRooted<ArrayRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<ArrayRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Unrooted<ArrayRef>> for Val {
    #[inline]
    fn from(val: Unrooted<ArrayRef>) -> Val {
        Val::AnyRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<ArrayRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<ArrayRef>>) -> Val {
        Val::AnyRef(val.map(Into::into))
    }
}

impl From<Rooted<ExnRef>> for Val {
    #[inline]
    fn from(val: Rooted<ExnRef>) -> Val {
        Val::ExnRef(Some(val.into()))
    }
}

impl From<Option<Rooted<ExnRef>>> for Val {
    #[inline]
    fn from(val: Option<Rooted<ExnRef>>) -> Val {
        Val::ExnRef(val.map(Into::into))
    }
}

impl From<MaybeRooted<ExnRef>> for Val {
    #[inline]
    fn from(val: MaybeRooted<ExnRef>) -> Val {
        Val::ExnRef(Some(val))
    }
}

impl From<Option<MaybeRooted<ExnRef>>> for Val {
    #[inline]
    fn from(val: Option<MaybeRooted<ExnRef>>) -> Val {
        Val::ExnRef(val)
    }
}

impl From<Unrooted<ExnRef>> for Val {
    #[inline]
    fn from(val: Unrooted<ExnRef>) -> Val {
        Val::ExnRef(Some(val.into()))
    }
}

impl From<Option<Unrooted<ExnRef>>> for Val {
    #[inline]
    fn from(val: Option<Unrooted<ExnRef>>) -> Val {
        Val::ExnRef(val.map(Into::into))
    }
}

impl From<Func> for Val {
    #[inline]
    fn from(val: Func) -> Val {
        Val::FuncRef(Some(val))
    }
}

impl From<Option<Func>> for Val {
    #[inline]
    fn from(val: Option<Func>) -> Val {
        Val::FuncRef(val)
    }
}

impl From<u128> for Val {
    #[inline]
    fn from(val: u128) -> Val {
        Val::V128(val.into())
    }
}

impl From<V128> for Val {
    #[inline]
    fn from(val: V128) -> Val {
        Val::V128(val)
    }
}

/// A reference.
///
/// References come in three broad flavors:
///
/// 1. Function references. These are references to a function that can be
///    invoked.
///
/// 2. External references. These are references to data that is external
///    and opaque to the Wasm guest, provided by the host.
///
/// 3. Internal references. These are references to allocations inside the
///    Wasm's heap, such as structs and arrays. These are part of the GC
///    proposal, and not yet implemented in Wasmtime.
///
/// At the Wasm level, there are nullable and non-nullable variants of each type
/// of reference. Both variants are represented with `Ref` at the Wasmtime API
/// level. For example, values of both `(ref extern)` and `(ref null extern)`
/// types will be represented as `Ref::Extern(Option<ExternRef>)` in the
/// Wasmtime API. Nullable references are represented as `Option<Ref>` where
/// null references are represented as `None`. Wasm can construct null
/// references via the `ref.null <heap-type>` instruction.
///
/// References are non-forgable: Wasm cannot create invalid references, for
/// example, by claiming that the integer `0xbad1bad2` is actually a reference.
#[derive(Debug, Clone)]
pub enum Ref {
    // NB: We have a variant for each of the type hierarchies defined in Wasm,
    // and push the `Option` that provides nullability into each variant. This
    // allows us to get the most-precise type of any reference value, whether it
    // is null or not, without any additional metadata.
    //
    // Consider if we instead had the nullability inside `Val::Ref` and each of
    // the `Ref` variants did not have an `Option`:
    //
    //     enum Val {
    //         Ref(Option<Ref>),
    //         // Etc...
    //     }
    //     enum Ref {
    //         Func(Func),
    //         External(ExternRef),
    //         // Etc...
    //     }
    //
    // In this scenario, what type would we return from `Val::ty` for
    // `Val::Ref(None)`? Because Wasm has multiple separate type hierarchies,
    // there is no single common bottom type for all the different kinds of
    // references. So in this scenario, `Val::Ref(None)` doesn't have enough
    // information to reconstruct the value's type. That's a problem for us
    // because we need to get a value's type at various times all over the code
    // base.
    //
    /// A first-class reference to a WebAssembly function.
    ///
    /// The host, or the Wasm guest, can invoke this function.
    ///
    /// The host can create function references via [`Func::new`] or
    /// [`Func::wrap`].
    ///
    /// The Wasm guest can create non-null function references via the
    /// `ref.func` instruction, or null references via the `ref.null func`
    /// instruction.
    Func(Option<Func>),

    /// A reference to an value outside of the Wasm heap.
    ///
    /// These references are opaque to the Wasm itself. Wasm can't create
    /// non-null external references, nor do anything with them accept pass them
    /// around as function arguments and returns and place them into globals and
    /// tables.
    ///
    /// Wasm can create null external references via the `ref.null extern`
    /// instruction.
    Extern(Option<MaybeRooted<ExternRef>>),

    /// An internal reference.
    ///
    /// The `AnyRef` type represents WebAssembly `anyref` values. These can be
    /// references to `struct`s and `array`s or inline/unboxed 31-bit
    /// integers.
    ///
    /// Unlike `externref`, Wasm guests can directly allocate `anyref`s, and
    /// does not need to rely on the host to do that.
    Any(Option<MaybeRooted<AnyRef>>),

    /// An exception-object reference.
    ///
    /// The `ExnRef` type represents WebAssembly `exnref`
    /// values. These are references to exception objects as caught by
    /// `catch_ref` clauses on `try_table` instructions, or as
    /// allocated via the host API.
    Exn(Option<MaybeRooted<ExnRef>>),
}

impl From<Func> for Ref {
    #[inline]
    fn from(f: Func) -> Ref {
        Ref::Func(Some(f))
    }
}

impl From<Option<Func>> for Ref {
    #[inline]
    fn from(f: Option<Func>) -> Ref {
        Ref::Func(f)
    }
}

impl From<Rooted<ExternRef>> for Ref {
    #[inline]
    fn from(e: Rooted<ExternRef>) -> Ref {
        Ref::Extern(Some(e.into()))
    }
}

impl From<Option<Rooted<ExternRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<ExternRef>>) -> Ref {
        Ref::Extern(e.map(Into::into))
    }
}

impl From<MaybeRooted<ExternRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<ExternRef>) -> Ref {
        Ref::Extern(Some(e))
    }
}

impl From<Option<MaybeRooted<ExternRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<ExternRef>>) -> Ref {
        Ref::Extern(e)
    }
}

impl From<Unrooted<ExternRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<ExternRef>) -> Ref {
        Ref::Extern(Some(e.into()))
    }
}

impl From<Option<Unrooted<ExternRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<ExternRef>>) -> Ref {
        Ref::Extern(e.map(Into::into))
    }
}

impl From<Rooted<AnyRef>> for Ref {
    #[inline]
    fn from(e: Rooted<AnyRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Rooted<AnyRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<AnyRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<MaybeRooted<AnyRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<AnyRef>) -> Ref {
        Ref::Any(Some(e))
    }
}

impl From<Option<MaybeRooted<AnyRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<AnyRef>>) -> Ref {
        Ref::Any(e)
    }
}

impl From<Unrooted<AnyRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<AnyRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Unrooted<AnyRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<AnyRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Rooted<EqRef>> for Ref {
    #[inline]
    fn from(e: Rooted<EqRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Rooted<EqRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<EqRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<MaybeRooted<EqRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<EqRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<MaybeRooted<EqRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<EqRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Unrooted<EqRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<EqRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Unrooted<EqRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<EqRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Rooted<StructRef>> for Ref {
    #[inline]
    fn from(e: Rooted<StructRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Rooted<StructRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<StructRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<MaybeRooted<StructRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<StructRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<MaybeRooted<StructRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<StructRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Unrooted<StructRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<StructRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Unrooted<StructRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<StructRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Rooted<ArrayRef>> for Ref {
    #[inline]
    fn from(e: Rooted<ArrayRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Rooted<ArrayRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<ArrayRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<MaybeRooted<ArrayRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<ArrayRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<MaybeRooted<ArrayRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<ArrayRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Unrooted<ArrayRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<ArrayRef>) -> Ref {
        Ref::Any(Some(e.into()))
    }
}

impl From<Option<Unrooted<ArrayRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<ArrayRef>>) -> Ref {
        Ref::Any(e.map(Into::into))
    }
}

impl From<Rooted<ExnRef>> for Ref {
    #[inline]
    fn from(e: Rooted<ExnRef>) -> Ref {
        Ref::Exn(Some(e.into()))
    }
}

impl From<Option<Rooted<ExnRef>>> for Ref {
    #[inline]
    fn from(e: Option<Rooted<ExnRef>>) -> Ref {
        Ref::Exn(e.map(Into::into))
    }
}

impl From<MaybeRooted<ExnRef>> for Ref {
    #[inline]
    fn from(e: MaybeRooted<ExnRef>) -> Ref {
        Ref::Exn(Some(e))
    }
}

impl From<Option<MaybeRooted<ExnRef>>> for Ref {
    #[inline]
    fn from(e: Option<MaybeRooted<ExnRef>>) -> Ref {
        Ref::Exn(e)
    }
}

impl From<Unrooted<ExnRef>> for Ref {
    #[inline]
    fn from(e: Unrooted<ExnRef>) -> Ref {
        Ref::Exn(Some(e.into()))
    }
}

impl From<Option<Unrooted<ExnRef>>> for Ref {
    #[inline]
    fn from(e: Option<Unrooted<ExnRef>>) -> Ref {
        Ref::Exn(e.map(Into::into))
    }
}

impl Ref {
    /// Create a null reference to the given heap type.
    #[inline]
    pub fn null(heap_type: &HeapType) -> Self {
        match heap_type.top() {
            HeapTopType::Any => Ref::Any(None),
            HeapTopType::Extern => Ref::Extern(None),
            HeapTopType::Func => Ref::Func(None),
            HeapTopType::Exn => Ref::Exn(None),
            HeapTopType::Cont => unimplemented!("embedding API for `(ref cont)`"),
        }
    }

    /// Is this a null reference?
    #[inline]
    pub fn is_null(&self) -> bool {
        match self {
            Ref::Any(None) | Ref::Extern(None) | Ref::Func(None) | Ref::Exn(None) => true,
            Ref::Any(Some(_)) | Ref::Extern(Some(_)) | Ref::Func(Some(_)) | Ref::Exn(Some(_)) => {
                false
            }
        }
    }

    /// Is this a non-null reference?
    #[inline]
    pub fn is_non_null(&self) -> bool {
        !self.is_null()
    }

    /// Is this an `extern` reference?
    #[inline]
    pub fn is_extern(&self) -> bool {
        matches!(self, Ref::Extern(_))
    }

    /// Get the underlying `extern` reference, if any.
    ///
    /// Returns `None` if this `Ref` is not an `extern` reference, eg it is a
    /// `func` reference.
    ///
    /// Returns `Some(None)` if this `Ref` is a null `extern` reference.
    ///
    /// Returns `Some(Some(_))` if this `Ref` is a non-null `extern` reference.
    #[inline]
    pub fn as_extern(&self) -> Option<Option<&MaybeRooted<ExternRef>>> {
        match self {
            Ref::Extern(e) => Some(e.as_ref()),
            _ => None,
        }
    }

    /// Get the underlying `extern` reference, panicking if this is a different
    /// kind of reference.
    ///
    /// Returns `None` if this `Ref` is a null `extern` reference.
    ///
    /// Returns `Some(_)` if this `Ref` is a non-null `extern` reference.
    #[inline]
    pub fn unwrap_extern(&self) -> Option<&MaybeRooted<ExternRef>> {
        self.as_extern()
            .expect("Ref::unwrap_extern on non-extern reference")
    }

    /// Is this an `any` reference?
    #[inline]
    pub fn is_any(&self) -> bool {
        matches!(self, Ref::Any(_))
    }

    /// Get the underlying `any` reference, if any.
    ///
    /// Returns `None` if this `Ref` is not an `any` reference, eg it is a
    /// `func` reference.
    ///
    /// Returns `Some(None)` if this `Ref` is a null `any` reference.
    ///
    /// Returns `Some(Some(_))` if this `Ref` is a non-null `any` reference.
    #[inline]
    pub fn as_any(&self) -> Option<Option<&MaybeRooted<AnyRef>>> {
        match self {
            Ref::Any(e) => Some(e.as_ref()),
            _ => None,
        }
    }

    /// Get the underlying `any` reference, panicking if this is a different
    /// kind of reference.
    ///
    /// Returns `None` if this `Ref` is a null `any` reference.
    ///
    /// Returns `Some(_)` if this `Ref` is a non-null `any` reference.
    #[inline]
    pub fn unwrap_any(&self) -> Option<&MaybeRooted<AnyRef>> {
        self.as_any().expect("Ref::unwrap_any on non-any reference")
    }

    /// Is this an `exn` reference?
    #[inline]
    pub fn is_exn(&self) -> bool {
        matches!(self, Ref::Exn(_))
    }

    /// Get the underlying `exn` reference, if any.
    ///
    /// Returns `None` if this `Ref` is not an `exn` reference, eg it is a
    /// `func` reference.
    ///
    /// Returns `Some(None)` if this `Ref` is a null `exn` reference.
    ///
    /// Returns `Some(Some(_))` if this `Ref` is a non-null `exn` reference.
    #[inline]
    pub fn as_exn(&self) -> Option<Option<&MaybeRooted<ExnRef>>> {
        match self {
            Ref::Exn(e) => Some(e.as_ref()),
            _ => None,
        }
    }

    /// Get the underlying `exn` reference, panicking if this is a different
    /// kind of reference.
    ///
    /// Returns `None` if this `Ref` is a null `exn` reference.
    ///
    /// Returns `Some(_)` if this `Ref` is a non-null `exn` reference.
    #[inline]
    pub fn unwrap_exn(&self) -> Option<&MaybeRooted<ExnRef>> {
        self.as_exn().expect("Ref::unwrap_exn on non-exn reference")
    }

    /// Is this a `func` reference?
    #[inline]
    pub fn is_func(&self) -> bool {
        matches!(self, Ref::Func(_))
    }

    /// Get the underlying `func` reference, if any.
    ///
    /// Returns `None` if this `Ref` is not an `func` reference, eg it is an
    /// `extern` reference.
    ///
    /// Returns `Some(None)` if this `Ref` is a null `func` reference.
    ///
    /// Returns `Some(Some(_))` if this `Ref` is a non-null `func` reference.
    #[inline]
    pub fn as_func(&self) -> Option<Option<&Func>> {
        match self {
            Ref::Func(f) => Some(f.as_ref()),
            _ => None,
        }
    }

    /// Get the underlying `func` reference, panicking if this is a different
    /// kind of reference.
    ///
    /// Returns `None` if this `Ref` is a null `func` reference.
    ///
    /// Returns `Some(_)` if this `Ref` is a non-null `func` reference.
    #[inline]
    pub fn unwrap_func(&self) -> Option<&Func> {
        self.as_func()
            .expect("Ref::unwrap_func on non-func reference")
    }

    /// Get the type of this reference.
    ///
    /// # Errors
    ///
    /// Return an error if this reference has been unrooted.
    ///
    /// # Panics
    ///
    /// Panics if this reference is associated with a different store.
    pub fn ty(&self, store: impl AsContext) -> Result<RefType> {
        self.load_ty(&store.as_context().0)
    }

    pub(crate) fn load_ty(&self, store: &StoreOpaque) -> Result<RefType> {
        assert!(self.comes_from_same_store(store));
        Ok(RefType::new(
            self.is_null(),
            // NB: We choose the most-specific heap type we can here and let
            // subtyping do its thing if callers are matching against a
            // `HeapType::Func`.
            match self {
                Ref::Extern(None) => HeapType::NoExtern,
                Ref::Extern(Some(e)) => {
                    e.try_gc_ref(store)?;
                    HeapType::Extern
                }

                Ref::Func(None) => HeapType::NoFunc,
                Ref::Func(Some(f)) => HeapType::ConcreteFunc(f.load_ty(store)),

                Ref::Any(None) => HeapType::None,
                Ref::Any(Some(a)) => a.ty_(store)?,

                Ref::Exn(None) => HeapType::NoExn,
                Ref::Exn(Some(e)) => {
                    e.try_gc_ref(store)?;
                    HeapType::Exn
                }
            },
        ))
    }

    /// Does this reference value match the given type?
    ///
    /// Returns an error if the underlying `Rooted` has been unrooted.
    ///
    /// # Panics
    ///
    /// Panics if this reference is not associated with the given store.
    pub fn matches_ty(&self, store: impl AsContext, ty: &RefType) -> Result<bool> {
        self._matches_ty(&store.as_context().0, ty)
    }

    pub(crate) fn _matches_ty(&self, store: &StoreOpaque, ty: &RefType) -> Result<bool> {
        assert!(self.comes_from_same_store(store));
        assert!(ty.comes_from_same_engine(store.engine()));
        if self.is_null() && !ty.is_nullable() {
            return Ok(false);
        }
        Ok(match (self, ty.heap_type()) {
            (Ref::Extern(Some(e)), HeapType::Extern) => {
                e.try_gc_ref(store)?;
                true
            }
            (Ref::Extern(None), HeapType::Extern) => true,
            (Ref::Extern(None), HeapType::NoExtern) => true,
            (Ref::Extern(_), _) => false,

            (Ref::Func(_), HeapType::Func) => true,
            (Ref::Func(None), HeapType::NoFunc | HeapType::ConcreteFunc(_)) => true,
            (Ref::Func(Some(f)), HeapType::ConcreteFunc(func_ty)) => f._matches_ty(store, func_ty),
            (Ref::Func(_), _) => false,

            (Ref::Any(Some(a)), ty) => a.ty_(store)?.matches(ty),
            (
                Ref::Any(None),
                HeapType::Any
                | HeapType::None
                | HeapType::I31
                | HeapType::ConcreteStruct(_)
                | HeapType::Struct
                | HeapType::ConcreteArray(_)
                | HeapType::Array
                | HeapType::Eq,
            ) => true,
            (Ref::Any(None), _) => false,

            (Ref::Exn(Some(e)), HeapType::Exn) => {
                e.try_gc_ref(store)?;
                true
            }
            (Ref::Exn(None), HeapType::Exn) => true,
            (Ref::Exn(None), HeapType::NoExn) => true,
            (Ref::Exn(_), _) => false,
        })
    }

    pub(crate) fn ensure_matches_ty(&self, store: &StoreOpaque, ty: &RefType) -> Result<()> {
        if !self.comes_from_same_store(store) {
            bail!("reference used with wrong store")
        }
        if !ty.comes_from_same_engine(store.engine()) {
            bail!("type used with wrong engine")
        }
        if self._matches_ty(store, ty)? {
            Ok(())
        } else {
            let actual_ty = self.load_ty(store)?;
            bail!("type mismatch: expected {ty}, found {actual_ty}")
        }
    }

    /// Root this reference, in place, if it is an unrooted GC reference; see
    /// [`Val::ensure_rooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this is an unrooted GC reference that is no longer
    /// valid.
    ///
    /// # Panics
    ///
    /// Panics if this reference is associated with a different store.
    pub fn ensure_rooted(&mut self, mut store: impl AsContextMut) -> Result<()> {
        let store = store.as_context_mut().0;
        match self {
            Ref::Extern(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            Ref::Any(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            Ref::Exn(Some(r)) => {
                r.ensure_rooted_(store)?;
            }
            Ref::Extern(None) | Ref::Any(None) | Ref::Exn(None) | Ref::Func(_) => {}
        }
        Ok(())
    }

    /// Return an error if this is a GC reference that is not rooted; see
    /// [`Val::validate_rooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this is an unrooted GC reference that is not an
    /// `i31`.
    pub fn validate_rooted(&self) -> Result<()> {
        match self {
            Ref::Extern(Some(r)) => {
                r.validate_storable()?;
            }
            Ref::Any(Some(r)) => {
                r.validate_storable()?;
            }
            Ref::Exn(Some(r)) => {
                r.validate_storable()?;
            }
            Ref::Extern(None) | Ref::Any(None) | Ref::Exn(None) | Ref::Func(_) => {}
        }
        Ok(())
    }

    /// Get a copy of this reference that is rooted if it is a GC reference;
    /// see [`Ref::ensure_rooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this is an unrooted GC reference that is no longer
    /// valid.
    ///
    /// # Panics
    ///
    /// Panics if this reference is associated with a different store.
    pub fn to_rooted(&self, store: impl AsContextMut) -> Result<Ref> {
        let mut r = self.clone();
        r.ensure_rooted(store)?;
        Ok(r)
    }

    /// Get a copy of this reference that is unrooted if it is a GC reference;
    /// see [`Val::to_unrooted`].
    ///
    /// # Errors
    ///
    /// Returns an error if this is a GC reference that is no longer valid.
    ///
    /// # Panics
    ///
    /// Panics if this reference is associated with a different store.
    pub fn to_unrooted(&self, store: impl AsContext) -> Result<Ref> {
        let store = store.as_context().0;
        Ok(match self {
            Ref::Extern(Some(r)) => Ref::from(r.to_unrooted_(store)?),
            Ref::Any(Some(r)) => Ref::from(r.to_unrooted_(store)?),
            Ref::Exn(Some(r)) => Ref::from(r.to_unrooted_(store)?),
            Ref::Extern(None) | Ref::Any(None) | Ref::Exn(None) | Ref::Func(_) => self.clone(),
        })
    }

    pub(crate) fn comes_from_same_store(&self, store: &StoreOpaque) -> bool {
        match self {
            Ref::Func(Some(f)) => f.comes_from_same_store(store),
            Ref::Func(None) => true,
            Ref::Extern(Some(x)) => x.comes_from_same_store(store),
            Ref::Extern(None) => true,
            Ref::Any(Some(a)) => a.comes_from_same_store(store),
            Ref::Any(None) => true,
            Ref::Exn(Some(e)) => e.comes_from_same_store(store),
            Ref::Exn(None) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn size_of_val() {
        // Try to keep tabs on the size of `Val` and make sure we don't grow its
        // size.
        let expected = if cfg!(target_arch = "x86_64")
            || cfg!(target_arch = "aarch64")
            || cfg!(target_arch = "s390x")
            || cfg!(target_arch = "riscv64")
            || cfg!(target_arch = "arm")
        {
            32
        } else if cfg!(target_arch = "x86") {
            28
        } else {
            panic!("unsupported architecture")
        };
        assert_eq!(std::mem::size_of::<Val>(), expected);
    }

    #[test]
    fn size_of_ref() {
        // Try to keep tabs on the size of `Ref` and make sure we don't grow its
        // size.
        let expected = if cfg!(target_arch = "x86_64")
            || cfg!(target_arch = "aarch64")
            || cfg!(target_arch = "s390x")
            || cfg!(target_arch = "riscv64")
            || cfg!(target_arch = "arm")
        {
            32
        } else if cfg!(target_arch = "x86") {
            28
        } else {
            panic!("unsupported architecture")
        };
        assert_eq!(std::mem::size_of::<Ref>(), expected);
    }

    #[test]
    #[should_panic]
    fn val_matches_ty_wrong_engine() {
        let e1 = Engine::default();
        let e2 = Engine::default();

        let t1 = FuncType::new(&e1, None, None);
        let t2 = FuncType::new(&e2, None, None);

        let mut s1 = Store::new(&e1, ());
        let f = Func::new(&mut s1, t1.clone(), |_caller, _args, _results| Ok(()));

        // Should panic.
        let _ = Val::FuncRef(Some(f)).matches_ty(
            &s1,
            &ValType::Ref(RefType::new(true, HeapType::ConcreteFunc(t2))),
        );
    }

    #[test]
    #[should_panic]
    fn ref_matches_ty_wrong_engine() {
        let e1 = Engine::default();
        let e2 = Engine::default();

        let t1 = FuncType::new(&e1, None, None);
        let t2 = FuncType::new(&e2, None, None);

        let mut s1 = Store::new(&e1, ());
        let f = Func::new(&mut s1, t1.clone(), |_caller, _args, _results| Ok(()));

        // Should panic.
        let _ = Ref::Func(Some(f)).matches_ty(&s1, &RefType::new(true, HeapType::ConcreteFunc(t2)));
    }
}
