//! Implementation of the side table for `funcref`s in the GC heap.
//!
//! The actual `VMFuncRef`s are kept in a side table, rather than inside the GC
//! heap, for the same reasons that an `externref`'s host data is kept in a side
//! table. We cannot trust any data coming from the GC heap, but `VMFuncRef`s
//! contain raw pointers, so if we stored `VMFuncRef`s inside the GC heap, we
//! wouldn't be able to use the raw pointers from any `VMFuncRef` we got out of
//! the heap. And that means we wouldn't be able to, for example, call a
//! `funcref` we got from inside the GC heap.

use crate::{
    Result, bail_bug,
    prelude::*,
    type_registry::TypeRegistry,
    vm::{SendSyncPtr, VMFuncRef},
};
use wasmtime_core::slab::{Id, Slab};
use wasmtime_environ::VMSharedTypeIndex;

/// An identifier into the `FuncRefTable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FuncRefTableId(Id);

impl FuncRefTableId {
    /// Get the raw `u32` to store in the GC heap for this ID.
    pub fn into_raw(self) -> u32 {
        self.0.into_raw() + 1
    }

    /// Resolve a raw ID loaded from the GC heap, if it is well-formed.
    ///
    /// A well-formed ID is not necessarily one this table has handed out;
    /// `get_typed` and `get_untyped` still check their lookups.
    pub fn from_raw(raw: u32) -> Option<Self> {
        let id = raw.checked_sub(1)?;
        Some(Self(Id::try_from_raw(id)?))
    }
}

/// Side table mapping `FuncRefTableId`s that can be stored in the GC heap to
/// raw `VMFuncRef`s.
#[derive(Default)]
pub struct FuncRefTable {
    interned: TryHashMap<Option<SendSyncPtr<VMFuncRef>>, FuncRefTableId>,
    slab: Slab<Option<SendSyncPtr<VMFuncRef>>>,
}

impl FuncRefTable {
    /// Intern a `VMFuncRef` in the side table, returning an ID that can be
    /// stored in the GC heap.
    ///
    /// # Safety
    ///
    /// The given `func_ref` must point to a valid `VMFuncRef` and must remain
    /// valid for the duration of this table's lifetime.
    pub unsafe fn intern(
        &mut self,
        func_ref: Option<SendSyncPtr<VMFuncRef>>,
    ) -> Result<FuncRefTableId, OutOfMemory> {
        if let Some(id) = self.interned.get(&func_ref) {
            return Ok(*id);
        }
        // Reserve space in both the map and slab before inserting into
        // either, so that we never leave an entry in one but not the other.
        self.interned.reserve(1)?;
        self.slab.reserve(1)?;
        let id = FuncRefTableId(self.slab.alloc(func_ref).expect("reserved capacity"));
        let old = self
            .interned
            .insert(func_ref, id)
            .expect("reserved capacity");
        debug_assert!(old.is_none());
        Ok(id)
    }

    /// Get the ID of an already-interned `VMFuncRef`, without interning it.
    pub fn lookup(&self, func_ref: Option<SendSyncPtr<VMFuncRef>>) -> Option<FuncRefTableId> {
        self.interned.get(&func_ref).copied()
    }

    /// Get the `VMFuncRef` associated with the given ID.
    ///
    /// Checks that the `VMFuncRef` is a subtype of the expected type.
    pub fn get_typed(
        &self,
        types: &TypeRegistry,
        id: FuncRefTableId,
        expected_ty: VMSharedTypeIndex,
    ) -> Result<Option<SendSyncPtr<VMFuncRef>>> {
        let Some(f) = self.slab.get(id.0).copied() else {
            bail_bug!("bad FuncRefTableId")
        };

        if let Some(f) = f {
            // The safety contract for `intern` ensures that deref'ing `f` is safe.
            let actual_ty = unsafe { f.as_ref().type_index };

            // Ensure that the funcref actually is a subtype of the expected
            // type. This protects against GC heap corruption being leveraged in
            // attacks: if the attacker has a write gadget inside the GC heap,
            // they can overwrite a funcref ID to point to a different funcref,
            // but this check ensures that any calls to that wrong funcref at
            // least remain well-typed, which reduces the attack surface and
            // maintains memory safety.
            if !types.is_subtype(actual_ty, expected_ty) {
                bail_bug!("funcref table type mismatch")
            }
        }

        Ok(f)
    }

    /// Get the `VMFuncRef` associated with the given ID, without checking the
    /// type.
    ///
    /// Prefer `get_typed`. This method is only suitable for getting a
    /// `VMFuncRef` as an untyped `funcref` function reference, and never as a
    /// typed `(ref $some_func_type)` function reference.
    pub fn get_untyped(&self, id: FuncRefTableId) -> Result<Option<SendSyncPtr<VMFuncRef>>> {
        match self.slab.get(id.0).copied() {
            Some(f) => Ok(f),
            None => bail_bug!("bad FuncRefTableId"),
        }
    }
}
