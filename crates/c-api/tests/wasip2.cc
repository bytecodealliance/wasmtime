#include <gtest/gtest.h>
#include <string_view>
#include <wasmtime/component.hh>
#include <wasmtime/store.hh>

using namespace wasmtime::component;

TEST(wasip2, smoke) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
  (import "wasi:cli/environment@0.2.0" (instance
    (export "get-arguments" (func (result (list string))))
  ))
)
      )END",
  };

  wasmtime::Engine engine;
  wasmtime::Store store(engine);
  auto context = store.context();

  wasmtime::WasiConfig config;

  wasi_config_set_stdout_custom(
      config.capi(),
      [](void *, const unsigned char *buf, size_t len) -> ptrdiff_t {
        std::cout << std::string_view{(const char *)(buf), len};
        return len;
      },
      nullptr, nullptr);
  wasi_config_set_stderr_custom(
      config.capi(),
      [](void *, const unsigned char *buf, size_t len) -> ptrdiff_t {
        std::cerr << std::string_view{(const char *)(buf), len};
        return len;
      },
      nullptr, nullptr);

  context.set_wasi(std::move(config)).unwrap();
  Component component = Component::compile(engine, component_text).unwrap();

  Linker linker(engine);
  linker.add_wasip2().unwrap();
  linker.instantiate(context, component).unwrap();
}

TEST(wasip2, async_sleep) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
  (import "wasi:io/poll@0.2.0" (instance $poll
    (export "pollable" (type $pollable (sub resource)))
    (export "[method]pollable.block" (func (param "self" (borrow $pollable))))
  ))
  (alias export $poll "pollable" (type $pollable))
  (import "wasi:clocks/monotonic-clock@0.2.0" (instance $clock
    (alias outer 1 $pollable (type $pollable))
    (export "subscribe-duration"
      (func (param "when" u64) (result (own $pollable))))
  ))
  (core func $block (canon lower (func $poll "[method]pollable.block")))
  (core func $subscribe
    (canon lower (func $clock "subscribe-duration")))
  (core module $m
    (import "" "block" (func $block (param i32)))
    (import "" "subscribe" (func $subscribe (param i64) (result i32)))
    (func (export "sleep")
      (call $block (call $subscribe (i64.const 1000000))))
  )
  (core instance $i (instantiate $m (with "" (instance
    (export "block" (func $block))
    (export "subscribe" (func $subscribe))
  ))))
  (func (export "sleep") (canon lift (core func $i "sleep")))
)
      )END",
  };

  wasmtime::Engine engine;
  wasmtime::Store store(engine);
  auto context = store.context();
  context.set_wasi(wasmtime::WasiConfig()).unwrap();
  Component component = Component::compile(engine, component_text).unwrap();
  auto sleep = component.export_index(nullptr, "sleep");

  Linker linker(engine);
  linker.add_wasip2_async().unwrap();

  wasmtime_error_t *error = nullptr;
  wasmtime_component_instance_t instance;
  auto *future = wasmtime_component_linker_instantiate_async(
      linker.capi(), context.capi(), component.capi(), &instance, &error);
  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);
  ASSERT_EQ(error, nullptr);

  auto func = *Instance(instance).get_func(context, *sleep);

  future = wasmtime_component_func_call_async(func.capi(), context.capi(),
                                              nullptr, 0, nullptr, 0, &error);
  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);
  ASSERT_EQ(error, nullptr);
}
