use crate::wasmtime_field_type_t;
use std::mem::MaybeUninit;
use wasmtime::ArrayType;

#[derive(Clone)]
pub struct wasmtime_array_type_t {
    pub(crate) ty: ArrayType,
}
wasmtime_c_api_macros::declare_ty!(wasmtime_array_type_t);

impl From<ArrayType> for wasmtime_array_type_t {
    fn from(ty: ArrayType) -> Self {
        Self { ty }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn wasmtime_array_type_new(
    engine: &crate::wasm_engine_t,
    field: &wasmtime_field_type_t,
) -> Box<wasmtime_array_type_t> {
    let ft = field.to_wasmtime();
    let ty = ArrayType::new(&engine.engine, ft).expect("out of memory");
    Box::new(wasmtime_array_type_t { ty })
}

#[unsafe(no_mangle)]
pub extern "C" fn wasmtime_array_type_element(
    ty: &wasmtime_array_type_t,
    out: &mut MaybeUninit<wasmtime_field_type_t>,
) {
    out.write(ty.ty.field_type().into());
}
