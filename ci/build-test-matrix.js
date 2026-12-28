// Small script used to calculate the matrix of tests that are going to be
// performed for a CI run.
//
// This is invoked by the `determine` step and is written in JS because I
// couldn't figure out how to write it in bash.

const fs = require('fs');
const { spawn } = require('node:child_process');

// Number of buckets, or jobs, that each sharded config is split into.
const NUM_BUCKETS = 7;

// Relative cost of building and testing each workspace crate, used to balance
// crates across buckets. Crates not listed here have a weight of 1.
//
// A key of the form `<crate> --test <name>` splits that integration test out of
// its crate, and then the crate's own weight covers all of its other targets.
//
// These weights are super scientifically derived through "hey dear LLM go look
// at s390x and bucket things based off historical costs".
const CRATE_WEIGHTS = {
  "wasmtime-cli --test all": 115,
  "wasmtime-cli": 95,
  "component-async-tests": 70,
  "wasmtime-wasi": 70,
  "wasmtime-wasi-http": 60,
  "wasmtime": 45,
  "wasmtime-fuzzing": 20,
  "wasmtime-wizer": 20,
  "cranelift-tools": 10,
};

const ubuntu = 'ubuntu-26.04';
const windows = 'windows-2025';
const macos = 'macos-15';

// This is the full, unsharded, and unfiltered matrix of what we test on
// CI. This includes a number of platforms and a number of cross-compiled
// targets that are emulated with QEMU. This must be kept tightly in sync with
// the `test` step in `main.yml`.
//
// The supported keys here are:
//
// * `os` - the github-actions name of the runner os
//
// * `name` - the human-readable name of the job
//
// * `filter` - a string which if `prtest:$filter` is in the commit messages
//   it'll force running this test suite on PR CI.
//
// * `isa` - changes to `cranelift/codegen/src/$isa` will automatically run this
//   test suite.
//
// * `target` - used for cross-compiles if present. Effectively Cargo's
//   `--target` option for all its operations.
//
// * `gcc_package`, `gcc`, `qemu`, `qemu_target` - configuration for building
//   QEMU and installing cross compilers to execute a cross-compiled test suite
//   on CI.
//
// * `sde` - if `true`, indicates this test should use Intel SDE for instruction
//   emulation. SDE will be set up and configured as the test runner.
//
// * `crates` - if a string, this config is not sharded across the workspace
//   and instead runs against only the named crate. If an array of strings,
//   the config produces one job per named crate (each job's name suffixed
//   with the crate name) and skips the generic buckets entirely. Used to
//   restrict env-var-toggled test variants to only the crates that observe
//   that env var (e.g. MPK).
//
// * `rust` - the Rust version to install, and if unset this'll be set to
//   `default`
//
// * `env` - environment variables to set for this job.
//
// * `fast` - if `true`, this config is part of the small, fast-to-execute
//   subset of the matrix that's run on PRs before they enter the merge queue.
const MATRIX = [
  {
    "name": "Test Linux x86_64",
    "os": ubuntu,
    "filter": "linux-x64",
    "isa": "x64",
    "fast": true,
  },
  {
    // MPK is only observed at test time by code that reads
    // WASMTIME_TEST_FORCE_MPK (the `wasmtime` runtime crate and the
    // root-level integration tests under `wasmtime-cli`). Restricting MPK
    // testing to those two crates eliminates four redundant shards
    // (3 generic + wasmtime-wasi) that produce identical results to
    // `Test Linux x86_64`.
    "name": "Test MPK",
    "os": ubuntu,
    "filter": "linux-x64",
    "isa": "x64",
    "crates": ["wasmtime", "wasmtime-cli"],
  },
  {
    "name": "Test ASAN",
    "os": ubuntu,
    "filter": "asan",
    "rust": "wasmtime-ci-pinned-nightly",
    "target": "x86_64-unknown-linux-gnu",
    "env": {
      "CARGO_PROFILE_DEV_OPT_LEVEL": 2,
      "CARGO_PROFILE_TEST_OPT_LEVEL": 2,
      "RUSTFLAGS": "-Zsanitizer=address",
      "RUSTDOCFLAGS": "-Zsanitizer=address -Copt-level=2 -Ccodegen-units=16",
    },
  },
  {
    "name": "Test Intel SDE",
    "os": ubuntu,
    "filter": "sde",
    "isa": "x64",
    "sde": true,
    "crates": "cranelift-tools",
  },
  {
    "name": "Test macOS x86_64",
    "os": macos,
    "filter": "macos-x64",
    "target": "x86_64-apple-darwin",
    "crates": "wasmtime-cli",
    "args": "--test wast",
  },
  {
    "name": "Test macOS arm64",
    "os": macos,
    "filter": "macos-arm64",
    "target": "aarch64-apple-darwin",
    "env": {
      "RUSTFLAGS": "-Alinker-messages",
    },
  },
  {
    "name": "Test MSVC x86_64",
    "os": windows,
    "filter": "windows-x64",
  },
  {
    "name": "Test MinGW x86_64",
    "os": windows,
    "target": "x86_64-pc-windows-gnu",
    "filter": "mingw-x64"
  },
  {
    "name": "Test Linux arm64",
    "os": ubuntu + '-arm',
    "target": "aarch64-unknown-linux-gnu",
    "filter": "linux-arm64",
    "isa": "aarch64",
  },
  {
    "name": "Test Linux s390x",
    // "os": 'ubuntu-24.04-s390x',
    "os": ubuntu,
    "target": "s390x-unknown-linux-gnu",
    "filter": "linux-s390x",
    "isa": "s390x",
    "gcc_package": "gcc-s390x-linux-gnu",
    "gcc": "s390x-linux-gnu-gcc",
    "qemu": "qemu-s390x -L /usr/s390x-linux-gnu",
    "qemu_target": "s390x-linux-user",
  },
  {
    "name": "Test Linux riscv64",
    "os": ubuntu,
    "target": "riscv64gc-unknown-linux-gnu",
    "gcc_package": "gcc-riscv64-linux-gnu",
    "gcc": "riscv64-linux-gnu-gcc",
    "qemu": "qemu-riscv64 -cpu rv64,v=true,vlen=256,vext_spec=v1.0,zfa=true,zfh=true,zba=true,zbb=true,zbc=true,zbs=true,zbkb=true,zcb=true,zicond=true,zvfh=true -L /usr/riscv64-linux-gnu",
    "qemu_target": "riscv64-linux-user",
    "filter": "linux-riscv64",
    "isa": "riscv64",
  },
  {
    "name": "Tests Linux i686",
    "os": ubuntu,
    "target": "i686-unknown-linux-gnu",
    "gcc_package": "gcc-i686-linux-gnu",
    "gcc": "i686-linux-gnu-gcc",
  },
  {
    "name": "Tests Linux armv7",
    "os": ubuntu,
    "target": "armv7-unknown-linux-gnueabihf",
    "gcc_package": "gcc-arm-linux-gnueabihf",
    "gcc": "arm-linux-gnueabihf-gcc",
    "qemu": "qemu-arm -L /usr/arm-linux-gnueabihf -E LD_LIBRARY_PATH=/usr/arm-linux-gnueabihf/lib",
    "qemu_target": "arm-linux-user",
    "filter": "linux-armv7",
    "isa": "arm32",
  },
];

/// Get the workspace's full list of member crates, as `cargo metadata` packages.
async function getWorkspaceMembers() {
  // Spawn a `cargo metadata` subprocess, accumulate its JSON output from
  // `stdout`, and wait for it to exit.
  const child = spawn("cargo", ["metadata"], { encoding: "utf8" });
  let data = "";
  child.stdout.on("data", chunk => data += chunk);
  await new Promise((resolve, reject) => {
    child.on("close", resolve);
    child.on("error", reject);
  });

  const metadata = JSON.parse(data);
  return metadata.packages.filter(p => metadata.workspace_members.includes(p.id));
}

/// For each given target configuration, shard the workspace's crates into
/// buckets across that config.
///
/// This is essentially a `flat_map` where each config that logically tests all
/// crates in the workspace is mapped to N sharded configs that each test only a
/// subset of crates in the workspace. Each sharded config's subset of crates to
/// test are disjoint from all its siblings, and the union of all these siblings'
/// crates to test is the full workspace members set.
///
/// With some poetic license around a `crates_to_test` key that doesn't actually
/// exist, logically each element of the input `configs` list gets transformed
/// like this:
///
///     { os: "ubuntu-latest", isa: "x64", ..., crates: "all" }
///
///     ==>
///
///     [
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["wasmtime"] },
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["wasmtime-cli"] },
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["wasmtime-wasi"] },
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["cranelift", "cranelift-codegen", ...] },
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["wasmtime-slab", "cranelift-entity", ...] },
///       { os: "ubuntu-latest", isa: "x64", ..., crates: ["cranelift-environ", "wasmtime-cli-flags", ...] },
///       ...
///     ]
///
/// Note that `crates: "all"` is implicit in the input and omitted. Similarly,
/// `crates: [...]` in each output config is actually implemented via adding a
/// `bucket` key, which contains the CLI flags we must pass to `cargo` to run
/// tests for just this config's subset of crates.
async function shard(configs) {
  const members = await getWorkspaceMembers();
  const names = members.map(m => m.name);

  // Divide the workspace into units of work: one per crate, plus one per
  // integration test that `CRATE_WEIGHTS` splits out of its crate. A unit with
  // `args` restricts which targets of its crate are tested.
  const units = [];
  for (const { name, targets } of members) {
    const tests = targets.filter(t => t.kind.includes("test")).map(t => t.name);
    const split = tests.filter(t => `${name} --test ${t}` in CRATE_WEIGHTS);
    for (const test of split) {
      const key = `${name} --test ${test}`;
      units.push({ name: key, crate: name, args: `--test ${test}`, weight: CRATE_WEIGHTS[key] });
    }
    const rest = tests.filter(t => !split.includes(t)).map(t => `--test ${t}`);
    units.push({
      name,
      crate: name,
      args: split.length > 0 ? ["--lib --bins", ...rest].join(" ") : undefined,
      weight: CRATE_WEIGHTS[name] ?? 1,
    });
  }

  // Units with `args` get a bucket to themselves. All other units are spread
  // across the remaining buckets by placing each one, heaviest first, into the
  // currently lightest bucket.
  const solo = units.filter(u => u.args);
  const shared = Array.from(
    { length: NUM_BUCKETS - solo.length },
    _ => ({ units: [], weight: 0 }),
  );
  for (const unit of units.filter(u => !u.args).sort((a, b) => b.weight - a.weight)) {
    const lightest = shared.reduce((min, b) => b.weight < min.weight ? b : min);
    lightest.units.push(unit);
    lightest.weight += unit.weight;
  }
  const buckets = [
    ...solo.map(u => ({ units: [u], weight: u.weight })),
    ...shared,
  ].sort((a, b) => b.weight - a.weight);

  // For each config, expand it into N configs, one for each disjoint set we
  // created above.
  const sharded = [];
  for (const config of configs) {
    // If `crates` is specified, don't shard against the generic buckets.
    // A string value produces a single job for that crate; an array value
    // produces one job per crate with the crate name appended to `name`.
    if (config.crates) {
      const cratesList = Array.isArray(config.crates) ? config.crates : [config.crates];
      const useSuffix = Array.isArray(config.crates);
      for (const crate of cratesList) {
        sharded.push(Object.assign(
          {},
          config,
          {
            name: useSuffix ? `${config.name} (${crate})` : config.name,
            bucket: names
              .map(c => c === crate ? `--package ${c}` : `--exclude ${c}`)
              .join(" ") + " " + (config.args || ""),
          }
        ));
      }
      continue;
    }

    buckets.forEach((bucket, i) => {
      const crates = new Set(bucket.units.map(u => u.crate));
      sharded.push(Object.assign(
        {},
        config,
        {
          name: bucket.units.length === 1
            ? `${config.name} (${bucket.units[0].name})`
            : `${config.name} (${i + 1}/${buckets.length})`,
          // We run tests via `cargo test --workspace`, so exclude crates that
          // aren't in this bucket, rather than naming only the crates that are
          // in this bucket.
          bucket: names
            .map(c => crates.has(c) ? `--package ${c}` : `--exclude ${c}`)
            .join(" ") + " " + (bucket.units[0].args || ""),
        }
      ));
    });
  }
  return sharded;
}

async function main() {
  // Our first argument is a file that is a giant json blob which contains at
  // least all the messages for all of the commits that were a part of this PR.
  // This is used to test if any commit message includes a string.
  const commits = fs.readFileSync(process.argv[2]).toString();

  // The second argument is a file that contains the names of all files modified
  // for a PR, used for file-based filters.
  const names = fs.readFileSync(process.argv[3]).toString();

  for (let config of MATRIX) {
    if (config.rust === undefined) {
      config.rust = 'default';
    }

    if (config.qemu !== undefined) {
      if (config.env === undefined)
        config.env = {};
      config.env.QEMU_BUILD_VERSION = "10.0.3";

      // QEMU emulation is not always the speediest, so total testing time
      // goes down if we build the libs in release mode when running tests.
      config.env.CARGO_PROFILE_DEV_OPT_LEVEL = 2;
      // See comments in the source for why we enable this during QEMU
      // emulation.
      config.env.WASMTIME_TEST_NO_HOG_MEMORY = 1;
    }

    if (config.sde !== undefined) {
      if (config.env === undefined)
        config.env = {};
      config.env.SDE_BUILD_VERSION = "9.58.0-2025-06-16";

      // SDE emulation is very slow, so use release mode for better performance
      config.env.CARGO_PROFILE_DEV_OPT_LEVEL = 2;

      // Enable environment variable to indicate SDE is being used
      config.env.WASMTIME_TEST_SDE = 1;

      // Generic variable for skipping tests that are problematic under SDE (performance, compatibility, etc.)
      config.env.WASMTIME_TEST_NO_SDE = 1;

      // Similar to QEMU, reduce memory usage during SDE emulation
      config.env.WASMTIME_TEST_NO_HOG_MEMORY = 1;
    }
  }

  // If the optional third argument to this script is `true` then that means all
  // tests are being run and no filtering should happen.
  if (process.argv[4] == 'true') {
    console.log(JSON.stringify(await shard(MATRIX), undefined, 2));
    return;
  }

  // When we aren't running the full CI matrix, filter configs down to just the
  // relevant bits based on files changed in this commit or if the commit asks
  // for a certain config to run.
  const filtered = MATRIX.filter(config => {
    // If an ISA-specific test was modified, then include that ISA config.
    if (config.isa && names.includes(`cranelift/codegen/src/isa/${config.isa}`)) {
      return true;
    }

    // If any runtest was modified, include all ISA configs as runtests can
    // target any backend.
    if (names.includes(`cranelift/filetests/filetests/runtests`)) {
      if (config.isa !== undefined)
        return true;
    }

    // If the commit explicitly asks for this test config, then include it.
    if (config.filter && commits.includes(`prtest:${config.filter}`)) {
      return true;
    }

    return false;
  });

  // If at least one test is being run via our filters then run those tests.
  if (filtered.length > 0) {
    console.log(JSON.stringify(await shard(filtered), undefined, 2));
    return;
  }

  // Otherwise if nothing else is being run, run the fast subset of the matrix.
  console.log(JSON.stringify(await shard(MATRIX.filter(c => c.fast)), undefined, 2));
}

main()
