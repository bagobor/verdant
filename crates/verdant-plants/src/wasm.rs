//! What a browser build (`wasm32-unknown-unknown`) lacks and the generator needs.
//!
//! meshoptimizer is C++ and takes its working memory from `operator new` and gives it
//! back with `operator delete`. On this target there is no C++ runtime to supply them,
//! so they are written here, on Rust's allocator. `operator delete` is not told the size
//! of the block, and Rust's allocator needs it, so every block starts with a header that
//! holds it.

use std::alloc::{Layout, alloc, dealloc};

/// The header's size and the alignment of what follows it: enough for any type C++
/// allocates with a plain `new`.
const HEADER: usize = 16;

/// `operator new(unsigned long)`.
///
/// # Safety
/// Called by C++ only; the block must be freed with [`_ZdlPv`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Znwm(size: usize) -> *mut u8 {
    let Some(layout) = size
        .checked_add(HEADER)
        .and_then(|whole| Layout::from_size_align(whole, HEADER).ok())
    else {
        std::process::abort();
    };
    // SAFETY: the layout is never empty, and the header lies inside the block.
    unsafe {
        let block = alloc(layout);
        if block.is_null() {
            // C++ would throw; there is nothing here to catch it.
            std::process::abort();
        }
        block.cast::<usize>().write(layout.size());
        block.add(HEADER)
    }
}

/// `operator delete(void*)`.
///
/// # Safety
/// `pointer` is null or came from [`_Znwm`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _ZdlPv(pointer: *mut u8) {
    if pointer.is_null() {
        return;
    }
    // SAFETY: the block starts `HEADER` bytes before the pointer and holds its own size.
    unsafe {
        let block = pointer.sub(HEADER);
        let size = block.cast::<usize>().read();
        dealloc(block, Layout::from_size_align_unchecked(size, HEADER));
    }
}
