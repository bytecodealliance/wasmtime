/**
 * \file wasmtime/externref.hh
 */

#ifndef WASMTIME_EXTERNREF_HH
#define WASMTIME_EXTERNREF_HH

#include <wasmtime/_externref_class.hh>

#ifdef WASMTIME_FEATURE_GC

#include <wasmtime/_func_class.hh>

namespace wasmtime {

/// Type information for `externref`, represented on the host as an optional
/// `ExternRef`.
template <> struct detail::WasmType<std::optional<ExternRef>> {
  static const bool valid = true;
  static ValType valtype() { return ValType::externref(); }
  static void store(Store::Context cx, wasmtime_val_raw_t *p,
                    std::optional<ExternRef> &&ref) {
    uint32_t raw = ref ? ref->take_raw(cx) : 0;
    detail::store_le(&p->externref, raw);
  }
  static void store(Store::Context cx, wasmtime_val_raw_t *p,
                    const std::optional<ExternRef> &ref) {
    uint32_t raw = ref ? ref->borrow_raw(cx) : 0;
    detail::store_le(&p->externref, raw);
  }

  static std::optional<ExternRef> load(Store::Context cx,
                                       wasmtime_val_raw_t *p) {
    uint32_t raw = detail::load_le<uint32_t>(&p->externref);
    if (raw == 0) {
      return std::nullopt;
    }
    wasmtime_externref_t val;
    wasmtime_externref_from_raw(cx.capi(), raw, &val);
    return ExternRef(val);
  }
};

} // namespace wasmtime

#endif // WASMTIME_FEATURE_GC

#endif // WASMTIME_EXTERNREF_HH
