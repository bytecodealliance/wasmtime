use crate::{
    AsContextMut, GcRefImpl, Result, Rooted, StoreContext, StoreContextMut, store::AutoAssertNoGc,
};
use core::any::Any;

/// Support for `externref` disabled at compile time because the `gc` cargo
/// feature was not enabled.
pub enum ExternRef {}

impl GcRefImpl for ExternRef {}

impl ExternRef {
    pub fn data<'a, T: 'static>(
        &self,
        _store: impl Into<StoreContext<'a, T>>,
    ) -> Result<&'a (dyn Any + Send + Sync)> {
        match *self {}
    }

    pub fn data_mut<'a, T: 'static>(
        &self,
        _store: impl Into<StoreContextMut<'a, T>>,
    ) -> Result<&'a mut (dyn Any + Send + Sync)> {
        match *self {}
    }

    pub fn from_raw(_store: impl crate::AsContext, raw: u32) -> Option<crate::Unrooted<Self>> {
        assert_eq!(raw, 0);
        None
    }

    pub(crate) fn from_raw_rooted(
        _store: &mut AutoAssertNoGc<'_>,
        raw: u32,
    ) -> Result<Option<Rooted<Self>>, crate::OutOfMemory> {
        assert_eq!(raw, 0);
        Ok(None)
    }

    pub fn to_raw(&self, _store: impl AsContextMut) -> Result<u32> {
        match *self {}
    }

    pub(crate) fn _to_raw(&self, _store: &mut AutoAssertNoGc<'_>) -> Result<u32> {
        match *self {}
    }
}
