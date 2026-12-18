#include <array>
#include <gtest/gtest.h>
#include <wasmtime.h>
#include <wasmtime/component.hh>
#include <wasmtime/store.hh>

#ifdef WASMTIME_FEATURE_COMPONENT_MODEL_ASYNC

using namespace wasmtime::component;
using wasmtime::Config;
using wasmtime::Engine;
using wasmtime::Store;

TEST(component_async, config) {
  Config config;
  config.wasm_component_model_async(true);
  config.wasm_component_model_more_async_builtins(true);
  config.wasm_component_model_async_stackful(true);
  config.wasm_component_model_threading(true);
  Engine engine(std::move(config));
}

TEST(component_async, call_func_async) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
    (core module $m
        (func (export "f") (param $x i32) (param $y i32) (result i32)
            (local.get $x)
            (local.get $y)
            (i32.add)
        )
    )
    (core instance $i (instantiate $m))
    (func $f (param "x" u32) (param "y" u32) (result u32) (canon lift (core func $i "f")))
    (export "f" (func $f))
)
      )END",
  };

  Engine engine;
  Store store(engine);
  auto context = store.context();
  auto component = Component::compile(engine, component_text).unwrap();
  auto f = *component.export_index(nullptr, "f");

  Linker linker(engine);

  auto instance = linker.instantiate(context, component).unwrap();
  auto func = *instance.get_func(context, f);

  auto params = std::array<Val, 2>{
      uint32_t(34),
      uint32_t(35),
  };

  auto results = std::array<Val, 1>{false};

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_call_async(
      func.capi(), context.capi(), Val::to_capi(params.data()), params.size(),
      Val::to_capi(results.data()), results.size(), &error);

  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);

  EXPECT_EQ(error, nullptr);
  EXPECT_TRUE(results[0].is_u32());
  EXPECT_EQ(results[0].get_u32(), 69);
}

TEST(component_async, instantiate_async) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
    (core module)
)
      )END",
  };

  Engine engine;
  Store store(engine);
  auto context = store.context();
  auto component = Component::compile(engine, component_text).unwrap();

  Linker linker(engine);

  wasmtime_component_instance_t instance;
  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_linker_instantiate_async(
      linker.capi(), context.capi(), component.capi(), &instance, &error);

  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);

  EXPECT_EQ(error, nullptr);
}

TEST(component_async, host_func_async) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
    (import "add" (func $add (param "x" u32) (param "y" u32) (result u32)))
    (core module $m
        (import "host" "add" (func $add (param i32 i32) (result i32)))
        (func (export "f") (param $x i32) (param $y i32) (result i32)
            (call $add (local.get $x) (local.get $y))
        )
    )
    (core func $add_lower (canon lower (func $add)))
    (core instance $i (instantiate $m
        (with "host" (instance (export "add" (func $add_lower))))
    ))
    (func $f (param "x" u32) (param "y" u32) (result u32) (canon lift (core func $i "f")))
    (export "f" (func $f))
)
      )END",
  };

  Engine engine;
  Store store(engine);
  auto context = store.context();
  auto component = Component::compile(engine, component_text).unwrap();
  auto f = *component.export_index(nullptr, "f");

  Linker linker(engine);

  // Define an async host function that adds two u32s
  auto *root = wasmtime_component_linker_root(linker.capi());

  wasmtime_component_func_async_callback_t callback =
      [](void *, wasmtime_context_t *, const wasmtime_component_func_type_t *,
         wasmtime_component_val_t *args, size_t,
         wasmtime_component_val_t *results, size_t, wasmtime_error_t **,
         wasmtime_async_continuation_t *cont) {
        results[0].kind = WASMTIME_COMPONENT_U32;
        results[0].of.u32 = args[0].of.u32 + args[1].of.u32;
        // Signal immediate completion
        cont->callback = [](void *) -> bool { return true; };
        cont->env = nullptr;
        cont->finalizer = nullptr;
      };

  auto *err = wasmtime_component_linker_instance_add_func_async(
      root, "add", 3, callback, nullptr, nullptr);
  EXPECT_EQ(err, nullptr);
  wasmtime_component_linker_instance_delete(root);

  wasmtime_component_instance_t raw_instance;
  wasmtime_error_t *inst_error = nullptr;
  auto *inst_future = wasmtime_component_linker_instantiate_async(
      linker.capi(), context.capi(), component.capi(), &raw_instance,
      &inst_error);

  while (!wasmtime_call_future_poll(inst_future)) {
  }
  wasmtime_call_future_delete(inst_future);
  EXPECT_EQ(inst_error, nullptr);

  auto instance = Instance(raw_instance);
  auto func = *instance.get_func(context, f);

  auto params = std::array<Val, 2>{
      uint32_t(34),
      uint32_t(35),
  };

  auto results = std::array<Val, 1>{false};

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_call_async(
      func.capi(), context.capi(), Val::to_capi(params.data()), params.size(),
      Val::to_capi(results.data()), results.size(), &error);

  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);

  EXPECT_EQ(error, nullptr);
  EXPECT_TRUE(results[0].is_u32());
  EXPECT_EQ(results[0].get_u32(), 69);
}

TEST(component_async, host_func_async_args_live_until_continuation_done) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
    (import "len" (func $len (param "s" string) (result u32)))
    (core module $libc (memory (export "memory") 1))
    (core instance $libc (instantiate $libc))
    (core func $len_lower (canon lower (func $len) (memory (core memory $libc "memory"))))
    (core module $m
        (import "libc" "memory" (memory 1))
        (import "host" "len" (func $len (param i32 i32) (result i32)))
        (data (i32.const 100) "a string argument passed to an async host function")
        (func (export "f") (result i32)
            (call $len (i32.const 100) (i32.const 50))
        )
    )
    (core instance $i (instantiate $m
        (with "libc" (instance $libc))
        (with "host" (instance (export "len" (func $len_lower))))
    ))
    (func $f (result u32) (canon lift (core func $i "f")))
    (export "f" (func $f))
)
      )END",
  };

  Engine engine;
  Store store(engine);
  auto context = store.context();
  auto component = Component::compile(engine, component_text).unwrap();
  auto f = *component.export_index(nullptr, "f");

  Linker linker(engine);
  auto *root = wasmtime_component_linker_root(linker.capi());

  // The callback does nothing itself: the continuation reads `ty` and `args`
  // and writes `results`, after being polled a few times.
  struct State {
    const wasmtime_component_func_type_t *ty;
    wasmtime_component_val_t *args;
    wasmtime_component_val_t *results;
    int polls;
  };

  wasmtime_component_func_async_callback_t callback =
      [](void *, wasmtime_context_t *, const wasmtime_component_func_type_t *ty,
         wasmtime_component_val_t *args, size_t,
         wasmtime_component_val_t *results, size_t, wasmtime_error_t **,
         wasmtime_async_continuation_t *cont) {
        cont->env = new State{ty, args, results, 0};
        cont->finalizer = [](void *env) { delete static_cast<State *>(env); };
        cont->callback = [](void *env) -> bool {
          auto *state = static_cast<State *>(env);
          if (state->polls++ < 3) {
            return false;
          }
          EXPECT_EQ(state->args[0].kind, WASMTIME_COMPONENT_STRING);
          std::string_view s(state->args[0].of.string.data,
                             state->args[0].of.string.size);
          EXPECT_EQ(s, "a string argument passed to an async host function");
          EXPECT_EQ(wasmtime_component_func_type_param_count(state->ty), 1);
          state->results[0].kind = WASMTIME_COMPONENT_U32;
          state->results[0].of.u32 = s.size();
          return true;
        };
      };

  auto *err = wasmtime_component_linker_instance_add_func_async(
      root, "len", 3, callback, nullptr, nullptr);
  EXPECT_EQ(err, nullptr);
  wasmtime_component_linker_instance_delete(root);

  wasmtime_component_instance_t raw_instance;
  wasmtime_error_t *inst_error = nullptr;
  auto *inst_future = wasmtime_component_linker_instantiate_async(
      linker.capi(), context.capi(), component.capi(), &raw_instance,
      &inst_error);
  while (!wasmtime_call_future_poll(inst_future)) {
  }
  wasmtime_call_future_delete(inst_future);
  EXPECT_EQ(inst_error, nullptr);

  auto instance = Instance(raw_instance);
  auto func = *instance.get_func(context, f);
  auto results = std::array<Val, 1>{false};

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_call_async(
      func.capi(), context.capi(), nullptr, 0, Val::to_capi(results.data()),
      results.size(), &error);
  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);

  EXPECT_EQ(error, nullptr);
  EXPECT_TRUE(results[0].is_u32());
  EXPECT_EQ(results[0].get_u32(), 50);
}

namespace {

constexpr auto add_component_text = std::string_view{
    R"END(
(component
    (core module $m
        (func (export "f") (param $x i32) (param $y i32) (result i32)
            (local.get $x)
            (local.get $y)
            (i32.add)
        )
    )
    (core instance $i (instantiate $m))
    (func $f (param "x" u32) (param "y" u32) (result u32) (canon lift (core func $i "f")))
    (export "f" (func $f))
)
    )END",
};

struct AddFixture {
  Engine engine;
  Store store;
  Func func;

  AddFixture() : engine(), store(engine), func(make_func()) {}

  Func make_func() {
    auto context = store.context();
    auto component = Component::compile(engine, add_component_text).unwrap();
    auto f = *component.export_index(nullptr, "f");
    Linker linker(engine);
    auto instance = linker.instantiate(context, component).unwrap();
    return *instance.get_func(context, f);
  }
};

void poll_to_completion(wasmtime_call_future_t *future) {
  while (!wasmtime_call_future_poll(future)) {
  }
  wasmtime_call_future_delete(future);
}

} // namespace

TEST(component_async, start_and_finish_call_concurrent) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 2>{uint32_t(34), uint32_t(35)};
  auto results = std::array<Val, 1>{false};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *start_error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), results.size(), &call);
  ASSERT_EQ(start_error, nullptr);
  ASSERT_NE(call, nullptr);

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_finish_call_concurrent(
      fx.func.capi(), context.capi(), call, Val::to_capi(results.data()),
      results.size(), &error);
  poll_to_completion(future);
  EXPECT_EQ(error, nullptr);
  EXPECT_TRUE(results[0].is_u32());
  EXPECT_EQ(results[0].get_u32(), 69);
}

TEST(component_async, start_call_concurrent_copies_args) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 2>{uint32_t(1), uint32_t(2)};
  auto results = std::array<Val, 1>{false};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *start_error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), results.size(), &call);
  ASSERT_EQ(start_error, nullptr);

  params[0] = uint32_t(100);
  params[1] = uint32_t(200);

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_finish_call_concurrent(
      fx.func.capi(), context.capi(), call, Val::to_capi(results.data()),
      results.size(), &error);
  poll_to_completion(future);
  EXPECT_EQ(error, nullptr);
  EXPECT_EQ(results[0].get_u32(), 3);
}

TEST(component_async, start_call_concurrent_wrong_arg_count) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 1>{uint32_t(34)};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), 1, &call);
  ASSERT_NE(error, nullptr);
  EXPECT_EQ(call, nullptr);
  wasmtime_error_delete(error);
}

TEST(component_async, start_call_concurrent_wrong_result_count) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 2>{uint32_t(34), uint32_t(35)};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), 0, &call);
  ASSERT_NE(error, nullptr);
  EXPECT_EQ(call, nullptr);
  wasmtime_error_delete(error);
}

TEST(component_async, finish_call_concurrent_result_count_mismatch) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 2>{uint32_t(34), uint32_t(35)};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *start_error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), 1, &call);
  ASSERT_EQ(start_error, nullptr);

  wasmtime_error_t *error = nullptr;
  auto *future = wasmtime_component_func_finish_call_concurrent(
      fx.func.capi(), context.capi(), call, nullptr, 0, &error);
  poll_to_completion(future);
  ASSERT_NE(error, nullptr);
  wasmtime_error_delete(error);
}

TEST(component_async, delete_unfinished_call_concurrent) {
  AddFixture fx;
  auto context = fx.store.context();
  auto params = std::array<Val, 2>{uint32_t(34), uint32_t(35)};

  wasmtime_component_func_call_concurrent_t *call = nullptr;
  auto *start_error = wasmtime_component_func_start_call_concurrent(
      fx.func.capi(), context.capi(), Val::to_capi(params.data()),
      params.size(), 1, &call);
  ASSERT_EQ(start_error, nullptr);
  ASSERT_NE(call, nullptr);
  wasmtime_component_func_call_concurrent_delete(call);
}

#endif // WASMTIME_FEATURE_COMPONENT_MODEL_ASYNC
