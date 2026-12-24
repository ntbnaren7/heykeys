//! Large blocks of memory come straight from macOS and go straight back. Its own allocator keeps them for the next time,
//! and pictures of the whole window would stay in memory long after it is closed.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;

const LARGE: usize = 512 * 1024;

pub struct Memory;

#[global_allocator]
static MEMORY: Memory = Memory;

unsafe extern "C" {
    fn mmap(place: *mut c_void, size: usize, access: c_int, kind: c_int, file: c_int, from: i64) -> *mut c_void;
    fn munmap(place: *mut c_void, size: usize) -> c_int;
}

/// Asks macOS for whole pages, which are always empty.
fn pages(size: usize) -> *mut u8 {
    const READ_AND_WRITE: c_int = 1 | 2;
    const PRIVATE_MEMORY: c_int = 0x0002 | 0x1000;
    let place = unsafe { mmap(null_mut(), size, READ_AND_WRITE, PRIVATE_MEMORY, -1, 0) };
    if place.addr() == usize::MAX { null_mut() } else { place.cast() }
}

/// Whether a block is one of those that come straight from macOS. Nothing here needs more alignment than a page has.
fn large(layout: Layout) -> bool {
    layout.size() >= LARGE && layout.align() <= 4096
}

// SAFETY: a block goes back to where it came from, because its size and alignment decide that.
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if large(layout) { pages(layout.size()) } else { unsafe { System.alloc(layout) } }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if large(layout) { pages(layout.size()) } else { unsafe { System.alloc_zeroed(layout) } }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        if large(layout) {
            unsafe { munmap(block.cast(), layout.size()) };
        } else {
            unsafe { System.dealloc(block, layout) }
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller promises that this size is a valid one.
        let new = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        if !large(layout) && !large(new) {
            return unsafe { System.realloc(block, layout, size) };
        }
        unsafe {
            let moved = self.alloc(new);
            if !moved.is_null() {
                block.copy_to_nonoverlapping(moved, size.min(layout.size()));
                self.dealloc(block, layout);
            }
            moved
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn blocks_keep_what_is_in_them_as_they_grow_and_shrink() {
        let mut list: Vec<u32> = Vec::new();
        list.extend(0..1_000_000);
        list.truncate(1000);
        list.shrink_to_fit();
        list.extend(1000..400_000);
        assert!(list.iter().copied().eq(0..400_000));
        assert!(vec![0u32; 1_000_000].iter().all(|value| *value == 0));
    }
}
