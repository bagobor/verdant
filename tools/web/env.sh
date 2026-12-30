# Sourced by tools/build-web.sh and by anyone who runs cargo for the browser target by
# hand: `. tools/web/env.sh && cargo clippy --target wasm32-unknown-unknown ...`.
#
# meshopt compiles C++, so cargo needs a clang that can write wasm32. Apple's cannot;
# Homebrew's emscripten or llvm can, and so can the clang of a Linux distribution.
here=$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")" && pwd)

if [ -z "${CC_wasm32_unknown_unknown:-}" ]; then
  if command -v wasm32-clang >/dev/null && command -v wasm32-clang++ >/dev/null; then
    cc=wasm32-clang cxx=wasm32-clang++
  elif [ -x /opt/homebrew/opt/llvm/bin/clang ]; then
    cc=/opt/homebrew/opt/llvm/bin/clang cxx=/opt/homebrew/opt/llvm/bin/clang++
  else
    cc=clang cxx=clang++
  fi
  if ! echo 'int f(void){return 0;}' | "$cc" --target=wasm32-unknown-unknown -c -x c - -o /dev/null 2>/dev/null; then
    echo "verdant: $cc cannot compile for wasm32." >&2
    echo "  Install one that can (brew install emscripten, or brew install llvm) or set" >&2
    echo "  CC_wasm32_unknown_unknown, CXX_wasm32_unknown_unknown and AR_wasm32_unknown_unknown." >&2
    return 1 2>/dev/null || exit 1
  fi
  export CC_wasm32_unknown_unknown=$cc CXX_wasm32_unknown_unknown=$cxx
fi

if [ -z "${AR_wasm32_unknown_unknown:-}" ]; then
  for ar in llvm-ar /opt/homebrew/opt/emscripten/libexec/llvm/bin/llvm-ar /opt/homebrew/opt/llvm/bin/llvm-ar; do
    if command -v "$ar" >/dev/null; then
      export AR_wasm32_unknown_unknown=$ar
      break
    fi
  done
  # A Linux distribution names it by version.
  if [ -z "${AR_wasm32_unknown_unknown:-}" ]; then
    ar=$(compgen -c llvm-ar- 2>/dev/null | sort -V | tail -1)
    [ -n "$ar" ] && export AR_wasm32_unknown_unknown=$ar
  fi
  if [ -z "${AR_wasm32_unknown_unknown:-}" ]; then
    echo "verdant: no llvm-ar found; set AR_wasm32_unknown_unknown." >&2
    return 1 2>/dev/null || exit 1
  fi
fi

# The functions meshopt's own wasm headers lack.
case "${CFLAGS_wasm32_unknown_unknown:-}" in
  *meshopt_wasm.h*) ;;
  *)
    export CFLAGS_wasm32_unknown_unknown="-include $here/meshopt_wasm.h${CFLAGS_wasm32_unknown_unknown:+ $CFLAGS_wasm32_unknown_unknown}"
    export CXXFLAGS_wasm32_unknown_unknown="-include $here/meshopt_wasm.h${CXXFLAGS_wasm32_unknown_unknown:+ $CXXFLAGS_wasm32_unknown_unknown}"
    ;;
esac
