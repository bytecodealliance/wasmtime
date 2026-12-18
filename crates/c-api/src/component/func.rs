use super::wasmtime_component_val_t;
use crate::{WasmtimeStoreContextMut, wasmtime_component_func_type_t, wasmtime_error_t};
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
