#include <array>
#include <gtest/gtest.h>
#include <string_view>
#include <wasmtime/component.hh>
#include <wasmtime/store.hh>

using namespace wasmtime::component;

using ConfigureWasi = void (*)(wasmtime::WasiConfig &);

static uint32_t probe_wasi_socket(std::string_view component_text,
                                  std::string_view export_name,
                                  ConfigureWasi configure) {
  wasmtime::Engine engine;
  wasmtime::Store store(engine);
  auto context = store.context();

  wasmtime::WasiConfig config;
  configure(config);
  context.set_wasi(std::move(config)).unwrap();

  Component component = Component::compile(engine, component_text).unwrap();
  auto f = *component.export_index(nullptr, export_name);

  Linker linker(engine);
  linker.add_wasip2().unwrap();
  auto instance = linker.instantiate(context, component).unwrap();
  auto func = *instance.get_func(context, f);

  auto params = std::array<Val, 0>{};
  auto results = std::array<Val, 1>{false};
  func.call(context, params, results).unwrap();
  func.post_return(context).unwrap();

  EXPECT_TRUE(results[0].is_u32());
  return results[0].get_u32();
}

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

TEST(wasip2, allow_tcp_and_udp) {
  static constexpr auto component_text = std::string_view{
      R"END(
(component
  (import "wasi:sockets/network@0.2.0" (instance $network
    (export "network" (type $network-t (sub resource)))
    (type $error-code-t
      (enum "unknown" "access-denied" "not-supported" "invalid-argument"
            "out-of-memory" "timeout" "concurrency-conflict"
            "not-in-progress" "would-block" "invalid-state"
            "new-socket-limit" "address-not-bindable" "address-in-use"
            "remote-unreachable" "connection-refused" "connection-reset"
            "connection-aborted" "datagram-too-large" "name-unresolvable"
            "temporary-resolver-failure" "permanent-resolver-failure"))
    (export "error-code" (type (eq $error-code-t)))
    (type $family-t (enum "ipv4" "ipv6"))
    (export "ip-address-family" (type (eq $family-t)))
  ))
  (alias export $network "network" (type $net))
  (alias export $network "error-code" (type $ec))
  (alias export $network "ip-address-family" (type $af))

  (import "wasi:sockets/tcp@0.2.0" (instance $tcp
    (export "tcp-socket" (type $tcp-socket-t (sub resource)))
  ))
  (alias export $tcp "tcp-socket" (type $ts))

  (import "wasi:sockets/tcp-create-socket@0.2.0" (instance $tcp-create
    (export "network" (type $net2 (eq $net)))
    (export "error-code" (type $ec2 (eq $ec)))
    (export "ip-address-family" (type $af2 (eq $af)))
    (export "tcp-socket" (type $ts2 (eq $ts)))
    (type $tcp-result (result (own $ts2) (error $ec2)))
    (export "create-tcp-socket"
      (func (param "address-family" $af2) (result $tcp-result)))
  ))
  (alias export $tcp-create "create-tcp-socket" (func $create-tcp))

  (import "wasi:sockets/udp@0.2.0" (instance $udp
    (export "udp-socket" (type $udp-socket-t (sub resource)))
  ))
  (alias export $udp "udp-socket" (type $us))

  (import "wasi:sockets/udp-create-socket@0.2.0" (instance $udp-create
    (export "network" (type $net3 (eq $net)))
    (export "error-code" (type $ec3 (eq $ec)))
    (export "ip-address-family" (type $af3 (eq $af)))
    (export "udp-socket" (type $us2 (eq $us)))
    (type $udp-result (result (own $us2) (error $ec3)))
    (export "create-udp-socket"
      (func (param "address-family" $af3) (result $udp-result)))
  ))
  (alias export $udp-create "create-udp-socket" (func $create-udp))

  (core module $libc
    (memory (export "mem") 1)
  )
  (core instance $libc (instantiate $libc))
  (alias core export $libc "mem" (core memory $mem))

  (core func $create-tcp-l (canon lower (func $create-tcp) (memory $mem)))
  (core func $create-udp-l (canon lower (func $create-udp) (memory $mem)))
  (core func $drop-tcp (canon resource.drop $ts))
  (core func $drop-udp (canon resource.drop $us))

  (core module $m
    (import "" "mem" (memory 1))
    (import "" "create-tcp" (func $create-tcp (param i32 i32)))
    (import "" "drop-tcp" (func $drop-tcp (param i32)))
    (import "" "create-udp" (func $create-udp (param i32 i32)))
    (import "" "drop-udp" (func $drop-udp (param i32)))

    (func (export "probe-tcp") (result i32)
      (call $create-tcp (i32.const 0) (i32.const 0))
      (if (i32.eq (i32.load8_u (i32.const 0)) (i32.const 1))
        (then (return (i32.load8_u (i32.const 4)))))
      (call $drop-tcp (i32.load (i32.const 4)))
      (i32.const 100))

    (func (export "probe-udp") (result i32)
      (call $create-udp (i32.const 0) (i32.const 0))
      (if (i32.eq (i32.load8_u (i32.const 0)) (i32.const 1))
        (then (return (i32.load8_u (i32.const 4)))))
      (call $drop-udp (i32.load (i32.const 4)))
      (i32.const 100))
  )
  (core instance $i (instantiate $m (with "" (instance
    (export "mem" (memory $mem))
    (export "create-tcp" (func $create-tcp-l))
    (export "drop-tcp" (func $drop-tcp))
    (export "create-udp" (func $create-udp-l))
    (export "drop-udp" (func $drop-udp))
  ))))

  (func (export "probe-tcp") (result u32)
    (canon lift (core func $i "probe-tcp")))
  (func (export "probe-udp") (result u32)
    (canon lift (core func $i "probe-udp")))
)
      )END",
  };

  auto probe_tcp = [&](ConfigureWasi configure) {
    return probe_wasi_socket(component_text, "probe-tcp", configure);
  };
  auto probe_udp = [&](ConfigureWasi configure) {
    return probe_wasi_socket(component_text, "probe-udp", configure);
  };

  // Without explicitly allowing TCP/UDP, socket creation is denied.
  EXPECT_EQ(
      probe_tcp([](wasmtime::WasiConfig &config) { config.inherit_network(); }),
      1u);
  EXPECT_EQ(
      probe_udp([](wasmtime::WasiConfig &config) { config.inherit_network(); }),
      1u);

  // Allowing TCP permits only TCP sockets.
  EXPECT_EQ(probe_tcp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_tcp(true);
            }),
            100u);
  EXPECT_EQ(probe_udp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_tcp(true);
            }),
            1u);

  // Allowing UDP permits only UDP sockets.
  EXPECT_EQ(probe_tcp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_udp(true);
            }),
            1u);
  EXPECT_EQ(probe_udp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_udp(true);
            }),
            100u);

  // Both protocols can be enabled independently.
  EXPECT_EQ(probe_tcp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_tcp(true);
              config.allow_udp(true);
            }),
            100u);
  EXPECT_EQ(probe_udp([](wasmtime::WasiConfig &config) {
              config.inherit_network();
              config.allow_tcp(true);
              config.allow_udp(true);
            }),
            100u);
}
