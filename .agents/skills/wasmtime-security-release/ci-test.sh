#!/usr/bin/env bash
# Run a release branch's CI `rustfmt` and `test` jobs locally, mirroring
# that branch's .github/actions/install-rust/action.yml.
# Usage: ci-test.sh <worktree> [extra ci/run-tests.py args...]
set -euo pipefail
cd "$1"
shift

action=.github/actions/install-rust/action.yml

# Same expressions as the action's "select" step.
msrv=$(grep 'rust-version.*1' Cargo.toml | sed 's/.*\.\([0-9]*\)\..*/\1/')
range=$(sed -n "/msrv_range:/,/default:/s/.*default: '\([0-9]*\)'.*/\1/p" "$action")
if grep -qF 'msrv+range)).0' "$action"; then
  toolchain="1.$((msrv + range)).0"
else
  toolchain="1.$((msrv + range))"
fi
echo "ci-test: $(git rev-parse --abbrev-ref HEAD) @ $(git rev-parse --short HEAD), toolchain $toolchain"

rustup toolchain install "$toolchain" --profile minimal --no-self-update
rustup component add --toolchain "$toolchain" rustfmt
rustup target add --toolchain "$toolchain" wasm32-wasip1 wasm32-wasip2 wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN="$toolchain"

export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export WIT_REQUIRE_SEMICOLONS=1
# Only the flags CI sets, not whatever the caller's environment has.
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_BUILD_WARNINGS
rustflags=""
if grep -q 'CARGO_BUILD_WARNINGS=deny' "$action"; then
  export CARGO_BUILD_WARNINGS=deny
else
  rustflags="-D warnings"
fi
if [ "$(uname -s)" = Darwin ]; then
  export CARGO_PROFILE_DEV_SPLIT_DEBUGINFO=unpacked CARGO_PROFILE_TEST_SPLIT_DEBUGINFO=unpacked
  if [ "$(uname -m)" = arm64 ] && grep -q 'Alinker-messages' ci/build-test-matrix.js; then
    rustflags="$rustflags -Alinker-messages"
  fi
fi
[ -n "$rustflags" ] && export RUSTFLAGS="$rustflags"

git submodule update --init --recursive
# Run the tests even if formatting fails, and report both.
fmt=0
cargo fmt --all -- --check || fmt=$?
tests=0
python3 ./ci/run-tests.py --locked "$@" || tests=$?
[ "$fmt" -eq 0 ] || echo "ci-test: cargo fmt --check failed" >&2
[ "$tests" -eq 0 ] || echo "ci-test: ci/run-tests.py failed" >&2
[ "$fmt" -eq 0 ] && [ "$tests" -eq 0 ]
