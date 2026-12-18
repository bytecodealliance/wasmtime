use super::wasmtime_component_val_t;
use crate::{
    WasmtimeStoreContextMut, WasmtimeStoreData, wasmtime_component_func_type_t, wasmtime_error_t,
};
#[cfg(feature = "component-model-async")]
use wasmtime::component::FuncCallConcurrent;
use wasmtime::component::{Func, Val};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasmtime_component_func_call(
    func: &Func,
    mut context: WasmtimeStoreContextMut<'_>,
    args: *const wasmtime_component_val_t,
    args_len: usize,
    results: *mut wasmtime_component_val_t,
    results_len: usize,
) -> Option<Box<wasmtime_error_t>> {
    let c_args = unsafe { crate::slice_from_raw_parts(args, args_len) };
    let c_results = unsafe { crate::slice_from_raw_parts_mut(results, results_len) };

    let mut results = vec![Val::Bool(false); results_len];
    let result = c_args
        .iter()
        .map(Val::try_from)
        .collect::<wasmtime::Result<Vec<_>>>()
        .and_then(|args| func.call(&mut context, &args, &mut results))
        .and_then(|()| {
            results
                .iter()
                .map(wasmtime_component_val_t::try_from)
                .collect::<wasmtime::Result<Vec<_>>>()
        });

    crate::handle_result(result, |rets| {
        for (c_val, rust_val) in std::iter::zip(c_results, rets) {
            *c_val = rust_val;
        }
    })
}

#[unsafe(no_mangle)]
#[cfg(feature = "component-model-async")]
pub unsafe extern "C" fn wasmtime_component_func_call_async<'a>(
    func: &'a Func,
    mut context: WasmtimeStoreContextMut<'a>,
    args: *const wasmtime_component_val_t,
    args_len: usize,
    results: *mut wasmtime_component_val_t,
    results_len: usize,
    err_ret: &'a mut *mut wasmtime_error_t,
) -> Box<crate::wasmtime_call_future_t<'a>> {
    let c_args = unsafe { crate::slice_from_raw_parts(args, args_len) };
    let c_results = unsafe { crate::slice_from_raw_parts_mut(results, results_len) };
    let fut = Box::pin(async move {
        let args = match c_args
            .iter()
            .map(Val::try_from)
            .collect::<wasmtime::Result<Vec<_>>>()
        {
            Ok(args) => args,
            Err(err) => {
                *err_ret = Box::into_raw(Box::new(wasmtime_error_t::from(err)));
                return;
            }
        };
        let mut results = vec![Val::Bool(false); c_results.len()];

        let result = func
            .call_async(&mut context, &args, &mut results)
            .await
            .and_then(|()| {
                results
                    .iter()
                    .map(wasmtime_component_val_t::try_from)
                    .collect::<wasmtime::Result<Vec<_>>>()
            });
        match result {
            Ok(rets) => {
                for (c_val, rust_val) in std::iter::zip(c_results.iter_mut(), rets) {
                    *c_val = rust_val;
                }
            }
            Err(err) => {
                *err_ret = Box::into_raw(Box::new(wasmtime_error_t::from(err)));
            }
        }
    });
    Box::new(crate::wasmtime_call_future_t::new(fut))
}

/// Like [`wasmtime_component_func_call_async`], but does not trap when
/// Wasmtime has no pending work.
///
/// `call_async` traps with `Trap::AsyncDeadlock` when Wasmtime has no
/// tracked work and the call is still pending. This trap is wrong if
/// external work, such as a host import's background thread, is still
/// running.
///
/// This function uses [`wasmtime::component::Func::call_concurrent`], which
/// returns `Pending` instead. The caller must keep polling the future.
#[unsafe(no_mangle)]
#[cfg(feature = "component-model-async")]
pub unsafe extern "C" fn wasmtime_component_func_call_concurrent<'a>(
    func: &'a Func,
    context: WasmtimeStoreContextMut<'a>,
    args: *const wasmtime_component_val_t,
    args_len: usize,
    results: *mut wasmtime_component_val_t,
    results_len: usize,
    err_ret: &'a mut *mut wasmtime_error_t,
) -> Box<crate::wasmtime_call_future_t<'a>> {
    let c_args = unsafe { crate::slice_from_raw_parts(args, args_len) };
    let c_results = unsafe { crate::slice_from_raw_parts_mut(results, results_len) };
    let fut = Box::pin(async move {
        let args = match c_args
            .iter()
            .map(Val::try_from)
            .collect::<wasmtime::Result<Vec<_>>>()
        {
            Ok(args) => args,
            Err(err) => {
                *err_ret = Box::into_raw(Box::new(wasmtime_error_t::from(err)));
                return;
            }
        };
        let mut results = vec![Val::Bool(false); c_results.len()];

        let result = context
            .run_concurrent(async |accessor| {
                func.call_concurrent(accessor, &args, &mut results).await
            })
            .await
            .and_then(|inner| inner)
            .and_then(|()| {
                results
                    .iter()
                    .map(wasmtime_component_val_t::try_from)
                    .collect::<wasmtime::Result<Vec<_>>>()
            });
        match result {
            Ok(rets) => {
                for (c_val, rust_val) in std::iter::zip(c_results.iter_mut(), rets) {
                    *c_val = rust_val;
                }
            }
            Err(err) => {
                *err_ret = Box::into_raw(Box::new(wasmtime_error_t::from(err)));
            }
        }
    });
    Box::new(crate::wasmtime_call_future_t::new(fut))
}

#[cfg(feature = "component-model-async")]
struct ResultSlots(*mut [Val]);

#[cfg(feature = "component-model-async")]
impl Drop for ResultSlots {
    fn drop(&mut self) {
        drop(unsafe { Box::from_raw(self.0) });
    }
}

/// A call started by `wasmtime_component_func_start_call_concurrent`.
#[cfg(feature = "component-model-async")]
pub struct wasmtime_component_func_call_concurrent_t {
    call: FuncCallConcurrent<'static, WasmtimeStoreData>,
    results: ResultSlots,
}

/// Starts a call that `wasmtime_component_func_finish_call_concurrent` completes.
///
/// See [`wasmtime::component::Func::start_call_concurrent`].
#[unsafe(no_mangle)]
#[cfg(feature = "component-model-async")]
pub unsafe extern "C" fn wasmtime_component_func_start_call_concurrent(
    func: &Func,
    mut context: WasmtimeStoreContextMut<'_>,
    args: *const wasmtime_component_val_t,
    args_len: usize,
    results_len: usize,
    call_ret: &mut *mut wasmtime_component_func_call_concurrent_t,
) -> Option<Box<wasmtime_error_t>> {
    let c_args = unsafe { crate::slice_from_raw_parts(args, args_len) };
    let args = match c_args
        .iter()
        .map(Val::try_from)
        .collect::<wasmtime::Result<Vec<_>>>()
    {
        Ok(args) => args,
        Err(err) => return Some(Box::new(wasmtime_error_t::from(err))),
    };
    let slots = Box::into_raw(vec![Val::Bool(false); results_len].into_boxed_slice());
    let results = ResultSlots(slots);
    // SAFETY: `results` outlives `call` because the call struct drops `call`
    // first, and `start_call_concurrent` copies `args`.
    let started = func.start_call_concurrent(&mut context, &args, unsafe { &mut *slots });
    match started {
        Ok(call) => {
            let call = unsafe {
                std::mem::transmute::<
                    FuncCallConcurrent<'_, WasmtimeStoreData>,
                    FuncCallConcurrent<'static, WasmtimeStoreData>,
                >(call)
            };
            *call_ret = Box::into_raw(Box::new(wasmtime_component_func_call_concurrent_t {
                call,
                results,
            }));
            None
        }
        Err(err) => Some(Box::new(wasmtime_error_t::from(err))),
    }
}

/// Completes a call started by `wasmtime_component_func_start_call_concurrent`.
///
/// See [`wasmtime::component::Func::finish_call_concurrent`].
#[unsafe(no_mangle)]
#[cfg(feature = "component-model-async")]
pub unsafe extern "C" fn wasmtime_component_func_finish_call_concurrent<'a>(
    func: &'a Func,
    context: WasmtimeStoreContextMut<'a>,
    call: Box<wasmtime_component_func_call_concurrent_t>,
    results: *mut wasmtime_component_val_t,
    results_len: usize,
    err_ret: &'a mut *mut wasmtime_error_t,
) -> Box<crate::wasmtime_call_future_t<'a>> {
    let c_results = unsafe { crate::slice_from_raw_parts_mut(results, results_len) };
    let wasmtime_component_func_call_concurrent_t { call, results } = *call;
    let fut = Box::pin(async move {
        let result = context
            .run_concurrent(async |accessor| func.finish_call_concurrent(accessor, call).await)
            .await
            .and_then(|inner| inner)
            .and_then(|()| {
                let slots = unsafe { &*results.0 };
                wasmtime::error::ensure!(
                    slots.len() == c_results.len(),
                    "expected {} results, got space for {}",
                    slots.len(),
                    c_results.len()
                );
                slots
                    .iter()
                    .map(wasmtime_component_val_t::try_from)
                    .collect::<wasmtime::Result<Vec<_>>>()
            });
        match result {
            Ok(rets) => {
                for (c_val, rust_val) in std::iter::zip(c_results.iter_mut(), rets) {
                    *c_val = rust_val;
                }
            }
            Err(err) => {
                *err_ret = Box::into_raw(Box::new(wasmtime_error_t::from(err)));
            }
        }
    });
    Box::new(crate::wasmtime_call_future_t::new(fut))
}

/// Deletes a call that `wasmtime_component_func_finish_call_concurrent` has not consumed.
#[unsafe(no_mangle)]
#[cfg(feature = "component-model-async")]
pub extern "C" fn wasmtime_component_func_call_concurrent_delete(
    _call: Box<wasmtime_component_func_call_concurrent_t>,
) {
}

#[deprecated(note = "no longer has any effect")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasmtime_component_func_post_return(
    _func: &Func,
    _context: WasmtimeStoreContextMut<'_>,
) -> Option<Box<wasmtime_error_t>> {
    None
}

#[unsafe(no_mangle)]
pub extern "C" fn wasmtime_component_func_type(
    func: &Func,
    context: WasmtimeStoreContextMut<'_>,
) -> Box<wasmtime_component_func_type_t> {
    Box::new(func.ty(context).into())
}
