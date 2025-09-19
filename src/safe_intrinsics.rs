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
    if mem.is_empty() {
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

pub trait RpMemsetItem: Pod {
    /// See [`rp2040_memset`]
    fn rp_memset(&mut self, set: u8);
}
impl<T: Pod> RpMemsetItem for T {
    fn rp_memset(&mut self, set: u8) {
        rp2040_memset(self, set);
    }
}
pub trait RpMemsetSlice {
    /// See [`rp2040_memset_slice`]
    fn rp_memset_slice(&mut self, set: u8);
}
impl<T: Pod> RpMemsetSlice for [T] {
    fn rp_memset_slice(&mut self, set: u8) {
        rp2040_memset_slice(self, set);
    }
}

pub trait RpMemcpySlice {
    type Item: Copy;
    /// See [`rp2040_memcpy_slice`]
    fn rp_memcpy_slice(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize>;
}
impl<T: Copy> RpMemcpySlice for [T] {
    type Item = T;
    fn rp_memcpy_slice(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize> {
        rp2040_memcpy_slice(source, self)
    }
}

/// Copy a slice into a vector, optionally extending it.
/// # Safety
/// This is only safe to call with "vectorlike" types,
/// with a length you can change, and a capacity you cannot overflow.
/// You must also uphold the invariant
/// `destination_length <= destination_capacity`.
///
/// The parameter `set_length` MUST only return `true` If And Only If it was
/// able to set the length of the vector to what was requested.
/// # Returns
/// `None` if nothing would have been copied,
/// or if the copy would start out of bounds of the destination.
pub unsafe fn rp2040_vector_memcpy<T: Copy>(
    destination_base_ptr: *mut T,
    destination_length: usize,
    destination_capacity: NonZeroUsize,
    source: &[T],
    start_at: usize,
    mut request_new_length: impl FnMut(usize) -> bool,
) -> Option<NonZeroUsize> {
    debug_assert!(
        destination_length <= destination_capacity.get(),
        "Length check failed! (Is this data structure really like a vector?)"
    );

    if start_at > destination_length {
        return None;
    }

    let offset_capacity = destination_capacity.get() - start_at;

    let num_elements_to_copy = offset_capacity.min(source.len());
    // This conveniently does our is_empty check too!
    let return_count = NonZeroUsize::new(num_elements_to_copy)?;

    let new_len = destination_length + num_elements_to_copy;
    debug_assert!(new_len <= destination_capacity.get());

    if new_len > destination_length {
        if request_new_length(new_len) == false {
            return None;
        }
    }

    let num_bytes_to_copy = (num_elements_to_copy * size_of::<T>()) as u32;

    unsafe {
        let destination_ptr = destination_base_ptr.add(start_at);

        specialized_memcpy(destination_ptr, source.as_ptr(), num_bytes_to_copy);
    }

    Some(return_count)
}

/// An extension of [`RpMemcpySlice`] that provides helpful extension methods for vector-like
/// types, such as `ArrayVec` and the vector type from the `heapless` crate.
pub trait RpVecMemcpy {
    type Item: Copy;
    /// Copy from the given slice, extending this vector if necessary.
    /// See [`rp2040_vector_memcpy`] for more details.
    fn rp_extend_memcpy_slice(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize>;
    /// Append a slice to the end of this vector using [`rp2040_vector_memcpy`].
    fn rp_memcpy_append(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize>;
}

#[cfg(any(feature = "arrayvec_traits", feature = "heapless_traits"))]
macro_rules! vector_impls {
    (%vector_memcpy $dest:expr, $source:expr, $start:expr) => {
        unsafe {
            rp2040_vector_memcpy(
                $dest.as_mut_ptr(),
                $dest.len(),
                NonZeroUsize::new($dest.capacity())?,
                $source,
                $start,
                |requested_len| {
                    if requested_len > $dest.capacity() {
                        return false;
                    }
                    $dest.set_len(requested_len);
                    true
                },
            )
        }
    };
    (%extend_memcpy) => {
        fn rp_extend_memcpy_slice(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize> {
            let ms_res = vector_impls!(%vector_memcpy self, source, 0);

            if ms_res.is_none() {
                // we tried to do a full memcpy, we didn't need to copy anything, and
                // this is the safest way to clear it.
                self.clear();
            }

            ms_res
        }
    };
    (%append_memcpy) => {
        fn rp_memcpy_append(&mut self, source: &[Self::Item]) -> Option<NonZeroUsize> {
            vector_impls!(%vector_memcpy self, source, self.len())
        }
    };
}

#[cfg(feature = "arrayvec_traits")]
impl<T: Copy, const N: usize> RpVecMemcpy for ::arrayvec::ArrayVec<T, N> {
    type Item = T;
    vector_impls!(%extend_memcpy);
    vector_impls!(%append_memcpy);
}

#[cfg(feature = "heapless_traits")]
impl<T: Copy, const N: usize> RpVecMemcpy for ::heapless::Vec<T, N> {
    type Item = T;
    vector_impls!(%extend_memcpy);
    vector_impls!(%append_memcpy);
}
