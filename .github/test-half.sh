#!/usr/bin/env bash
# Runs one half of the tests, so that CI can run both at the same time:
#
#   .github/test-half.sh <1|2> [arguments of cargo test] [-- arguments of the tests]
#
# crates/verdant-plants/tests/generate.rs takes nearly all of the time. Half 2 is every
# other test of that file, as the compiled test lists them, and half 1 is every test half 2
# leaves out, the other files' included. A new test needs no entry anywhere.
set -euo pipefail

half=$1
shift
cargo_args=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do
  cargo_args+=("$1")
  shift
done
[ $# -eq 0 ] || shift

# `cargo test` fails here if the file no longer builds or is gone. Windows may end lines
# with a carriage return.
list=$(cargo test --locked --release ${cargo_args[@]+"${cargo_args[@]}"} --test generate \
  -- --list --format terse | tr -d '\r')
second=()
while IFS= read -r name; do
  second+=("$name")
done < <(sed -n 's/: test$//p' <<< "$list" | awk 'NR % 2 == 1')
if [ ${#second[@]} -lt 2 ]; then
  echo "found no tests of generate.rs to split" >&2
  exit 1
fi

# `--exact` holds for the names to run and the names to skip: without it a name would also
# skip each test whose name it is a part of, and neither half would run that one.
case $half in
  1)
    skip=()
    for name in "${second[@]}"; do
      skip+=(--skip "$name")
    done
    cargo test --locked --release ${cargo_args[@]+"${cargo_args[@]}"} \
      -- --exact "${skip[@]}" "$@"
    ;;
  2)
    cargo test --locked --release ${cargo_args[@]+"${cargo_args[@]}"} --test generate \
      -- --exact "${second[@]}" "$@"
    ;;
  *)
    echo "the half is 1 or 2, not $half" >&2
    exit 1
    ;;
esac
