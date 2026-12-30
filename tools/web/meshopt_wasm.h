// meshopt 0.7.0 builds its C++ for wasm32 against its own cut-down headers, and its
// `math.h` there lacks the functions below, which `opacitymap.cpp`, `quantization.cpp`
// and others call. `tools/build-web.sh` puts this file in front of every source with
// `-include`. The ones that are not single wasm instructions (`cosf`, `log2f`, `frexpf`,
// `ldexpf`) come from Rust's `compiler_builtins` at link time, if anything still calls
// them: Verdant uses none of the code that does.
#define floorf(f) __builtin_floorf(f)
#define ceilf(f) __builtin_ceilf(f)
#define cosf(f) __builtin_cosf(f)
#define log2f(f) __builtin_log2f(f)
#define frexpf(f, e) __builtin_frexpf(f, e)
#define ldexpf(f, e) __builtin_ldexpf(f, e)
