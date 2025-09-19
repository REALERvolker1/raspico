use {
    ::bytemuck::Pod,
    ::core::num::NonZeroUsize,
    ::rp2040_hal::rom_data::{memcpy, memcpy44, memset, memset4},
};

pub const fn is_word_aligned<T: Sized>() -> bool {
    (align_of::<T>() % align_of::<u32>()) == 0
}

/// A variant of RP2040 memset that will try to use the word-aligned version if possible
/// # Safety
/// While this is unsafe due to raw ptr derefs, it is safe to set the data to any bitwise
/// value because of the [`Pod`] trait.
#[inline(always)]
pub unsafe fn specialized_memset<T: Pod>(mem: *mut T, set: u8, n_bytes: u32) {
    unsafe {
        // This branching gets optimized away
        if is_word_aligned::<T>() {
            memset4(mem as *mut u32, set, n_bytes);
        } else {
            memset(mem as *mut u8, set, n_bytes);
        }
    }
}
/// A variant of RP2040 memcpy that will try to use the word-aligned version if possible.
/// # Safety
/// You'd better not be copying overlapping regions.
/// Even the datasheet itself says that is undefined behavior. That's how you know they're serious.
#[inline(always)]
pub unsafe fn specialized_memcpy<T: Copy>(destination: *mut T, source: *const T, n_bytes: u32) {
    unsafe {
        // This branching gets optimized away
        if is_word_aligned::<T>() {
            memcpy44(destination as *mut u32, source as *const u32, n_bytes);
        } else {
            memcpy(destination as *mut u8, source as *const u8, n_bytes);
        }
    }
}

/// # Safety
/// We have exclusive access, and the data is sized and valid in any bit pattern
#[inline(always)]
pub fn rp2040_memset<T: Pod>(mem: &mut T, set: u8) {
    // SAFETY: We have exclusive access
    unsafe {
        specialized_memset(mem, set, size_of::<T>() as u32);
    }
}
/// # Safety
/// We have exclusive access to this section of memory, and
/// the data is sized and valid in any bit pattern
pub fn rp2040_memset_slice<T: Pod>(mem: &mut [T], set: u8) {
    if mem.len() == 0 {
        return;
    }

    let copy_length_bytes = (mem.len() * size_of::<T>()) as u32;
    unsafe { specialized_memset(mem.as_mut_ptr(), set, copy_length_bytes) };
}

/// Copy memory from one slice to another with a CPU intrinsic.
/// # Safety
/// It is impossible to create a mutable slice that overlaps with an immutable
/// slice in Safe Rust. Additionally, the `Copy` bounds mean no destructors need
/// to run.
pub fn rp2040_memcpy_slice<T: Copy>(source: &[T], dest: &mut [T]) -> Option<NonZeroUsize> {
    let num_elements_to_copy = source.len().min(dest.len());
    let copy_len = NonZeroUsize::new(num_elements_to_copy)?;

    let num_bytes_to_copy = (num_elements_to_copy * size_of::<T>()) as u32;

    let soarse = source.as_ptr();
    let dust2 = dest.as_mut_ptr();

    unsafe {
        specialized_memcpy(dust2, soarse, num_bytes_to_copy);
    }

    Some(copy_len)
}

// Helper traits

pub trait Rp2040MemsetItem: Pod {
    /// See [`rp2040_memset`]
    fn rp_memset(&mut self, set: u8);
}
impl<T: Pod> Rp2040MemsetItem for T {
    fn rp_memset(&mut self, set: u8) {
        rp2040_memset(self, set);
    }
}
pub trait Rp2040MemsetSlice<T: Pod> {
    /// See [`rp2040_memset_slice`]
    fn rp_memset_slice(&mut self, set: u8);
}
impl<T: Pod> Rp2040MemsetSlice<T> for [T] {
    fn rp_memset_slice(&mut self, set: u8) {
        rp2040_memset_slice(self, set);
    }
}

pub trait Rp2040MemcpySlice<T: Copy> {
    /// See [`rp2040_memcpy_slice`]
    fn rp_memcpy_slice(&mut self, source: &[T]) -> Option<NonZeroUsize>;
}
impl<T: Copy> Rp2040MemcpySlice<T> for [T] {
    fn rp_memcpy_slice(&mut self, source: &[T]) -> Option<NonZeroUsize> {
        rp2040_memcpy_slice(source, self)
    }
}
