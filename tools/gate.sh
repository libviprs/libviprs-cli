#!/usr/bin/env bash
set -euo pipefail

TOOLCHAIN=1.99.1
PROJECT=libviprs-cli

lane=${1:-}

usage() {
  cat >&2 <<'MSG'
The gates for this repo. Every lane is one busfactory depot run (rust image, amd64), started
from the worktree; nothing runs cargo, clippy or a container on this machine.

  tools/gate.sh lint     the lint half of CI (the check job): fmt, and clippy over every feature cell
  tools/gate.sh test     the test half of CI (the msrv and test jobs)
  tools/gate.sh compile  lint, then build every test without running one (a Red-tests: tip)
  tools/gate.sh clean    drop the saved build caches of the three lanes

The hooks in tools/hooks call this: pre-commit runs lint, pre-push runs test (or compile).
Each lane has its own depot cache key (libviprs-cli-lint, libviprs-cli-test, libviprs-cli-compile).
The toolchain is installed inside the passenger, so the depot image needs no particular rustc.

Environment:
  LIBVIPRS_HOOKS_SKIP_MARS=1
                     skip the gate, loudly. The same switch the other libviprs repos' hooks use.
                     Nothing ever falls back to running locally.
MSG
}

if [ -n "${LIBVIPRS_HOOKS_SKIP_MARS:-}" ] && [ "$lane" != clean ]; then
  echo "gate: LIBVIPRS_HOOKS_SKIP_MARS is set, so the $lane gate is SKIPPED. Nothing was checked; CI-equivalent gates still have to run through the depot before merge." >&2
  exit 0
fi

lint_script() {
  cat <<'SCRIPT'
export RUSTFLAGS=-Dwarnings
set -x
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features tracing -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features packfile -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features s3 -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features avif -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features svg -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features jxl -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features jp2k -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features jbig2 -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features object-store-sink -- -D warnings -W clippy::incompatible_msrv -W deprecated
RUSTFLAGS= cargo clippy --all-targets --features pdfium-static -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --features full -- -D warnings -W clippy::incompatible_msrv -W deprecated
cargo clippy --all-targets --no-default-features -- -D warnings -W clippy::incompatible_msrv -W deprecated
SCRIPT
}

test_script() {
  cat <<'SCRIPT'
export RUSTFLAGS=-Dwarnings
core=$(grep -m1 -E '^rust-version *= *"' ../libviprs/Cargo.toml | sed -E 's/.*"([^"]*)".*/\1/' | cut -d. -f1,2)
declared=$(grep -m1 -E '^rust-version *= *"' Cargo.toml | sed -E 's/.*"([^"]*)".*/\1/' | cut -d. -f1,2)
pinned=$(rustc --version | sed -E 's/^rustc ([0-9]+\.[0-9]+).*/\1/')
advertised=$(grep -oE 'rust-[0-9]+\.[0-9]+%2B|Rust [0-9]+\.[0-9]+\+' README.md | grep -oE '[0-9]+\.[0-9]+' | sort -u | paste -sd/ -)
echo "declared (Cargo.toml): $declared  pinned (toolchain): $pinned  advertised (README): $advertised"
[ "$declared" = "$pinned" ] || { echo "toolchain rustc $pinned but Cargo.toml declares rust-version $declared"; exit 1; }
[ "$declared" = "$advertised" ] || { echo "README advertises Rust $advertised+ but Cargo.toml declares $declared"; exit 1; }
[ "$(printf '%s\n%s\n' "$core" "$declared" | sort -V | tail -1)" = "$declared" ] || { echo "libviprs needs $core, above the $declared this crate declares"; exit 1; }
set -x
cargo check --all-targets
cargo test
cargo test --no-default-features
cargo test --features full
cargo test --features jbig2 --test cli_pvec_pdf_151
SCRIPT
}

compile_script() {
  lint_script
  cat <<'SCRIPT'
cargo test --no-run
SCRIPT
}

run_lane() {
  local profile=$1 timeout=$2 script=$3
  command -v busfactory >/dev/null 2>&1 || {
    echo "gate: busfactory is not on PATH, so the $lane gate did not run. It runs as one 'busfactory depot run' and never falls back to this machine." >&2
    exit 127
  }
  local top branch
  top=$(git rev-parse --show-toplevel)
  branch=$(git -C "$top" rev-parse --abbrev-ref HEAD 2>/dev/null || echo main)
  cd "$top"
  echo "gate: $lane through busfactory depot (profile $profile, rust, amd64, cache key $PROJECT-$lane, toolchain $TOOLCHAIN)" >&2
  exec busfactory depot run --profile "$profile" --image rust --platform amd64 --cpu 4 --memory 8GiB \
    --project "$PROJECT" --cache-key "$PROJECT-$lane" --timeout "$timeout" -- bash -ec '
toolchain=$1
branch=$2
shift 2
rustup toolchain install "$toolchain" --profile minimal -c rustfmt -c clippy >/dev/null
export RUSTUP_TOOLCHAIN=$toolchain CARGO_TERM_COLOR=never
rustc --version; uname -m
(git clone -q --depth 1 --branch "$branch" https://github.com/libviprs/libviprs.git ../libviprs 2>/dev/null \
  || git clone -q --depth 1 https://github.com/libviprs/libviprs.git ../libviprs)
'"$script" gate "$TOOLCHAIN" "$branch"
}

case $lane in
  lint) run_lane lint 90m "$(lint_script)" ;;
  test) run_lane unit-test 120m "$(test_script)" ;;
  compile) run_lane build 90m "$(compile_script)" ;;
  clean)
    command -v busfactory >/dev/null 2>&1 || { echo "gate: busfactory is not on PATH" >&2; exit 127; }
    for l in lint test compile; do
      busfactory depot cache drop "$PROJECT-$l" --reason "tools/gate.sh clean" || true
    done
    ;;
  *)
    usage
    exit 2
    ;;
esac
