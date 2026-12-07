#![no_main]

use libfuzzer_sys::fuzz_target;
use wasmtime_fuzzing::generators::CoopThreading;
use wasmtime_fuzzing::oracles::coop_threading;

fuzz_target!(|program: CoopThreading| {
    coop_threading::run(program).unwrap();
});
