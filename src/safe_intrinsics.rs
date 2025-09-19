use {
    ::bytemuck::Pod,
    ::core::num::NonZeroUsize,
    ::rp2040_hal::rom_data::{memcpy, memcpy44, memset, memset4},
};

pub const fn is_word_aligned<T: Sized>() -> bool {
    (align_of::<T>() % align_of::<usize>()) == 0
}

/// # Safety
/// This trait must only be implemented for types that can be
/// validly represented by any bit pattern.
///
/// It is implemented for all [`Pod`] types by default.
pub trait MemfnInner: Pod {
    const IS_WORD_ALIGNED: bool = is_word_aligned::<Self>();
    const SIZE: usize = size_of::<Self>();
    fn rp2040_memset_slice(mem: &mut [Self], set: u8) {
        if mem.is_empty() {
            return;
        }

        let memptr = mem.as_mut_ptr();
        let copy_length_bytes = (mem.len() * Self::SIZE) as u32;

        // SAFETY: guaranteed by compile-time specialization and Rust's mutable
        // aliasing rules
        unsafe {
            // This branching gets optimized away
            if Self::IS_WORD_ALIGNED {
                memset4(memptr as *mut u32, set, copy_length_bytes);
            } else {
                memset(memptr as *mut u8, set, copy_length_bytes);
            }
        }
    }

    fn rp2040_memcpy_slice(source: &[Self], dest: &mut [Self]) -> Option<NonZeroUsize> {
        let num_elements_to_copy = source.len().min(dest.len());
        let copy_len = NonZeroUsize::new(num_elements_to_copy)?;

        let copy_length_bytes = (num_elements_to_copy * Self::SIZE) as u32;

        let soarse = source.as_ptr();
        let dust2 = dest.as_mut_ptr();

        // SAFETY: guaranteed by compile-time specialization and Rust's mutable
        // aliasing rules
        unsafe {
            // This branching gets optimized away
            if Self::IS_WORD_ALIGNED {
                memcpy44(dust2 as *mut u32, soarse as *const u32, copy_length_bytes);
            } else {
                memcpy(dust2 as *mut u8, soarse as *const u8, copy_length_bytes);
            }
        }

        Some(copy_len)
    }
}
impl<T> MemfnInner for T where T: Pod {}

/// Use
pub trait Rp2040Mem {
    type Item: MemfnInner;
    /// Copy a slice into this using a CPU intrinsic.
    ///
    /// Returns the number of elements that were copied.
    fn rp2040_memcpy_from(&mut self, from: &[Self::Item]) -> Option<NonZeroUsize>;
    /// Completely fill this with the given value using a CPU intrinsic.
    fn rp2040_memset(&mut self, set: u8);
}

impl<T> Rp2040Mem for [T]
where
    T: MemfnInner,
{
    type Item = T;
    fn rp2040_memset(&mut self, set: u8) {
        Self::Item::rp2040_memset_slice(self.as_mut(), set);
    }
    fn rp2040_memcpy_from(&mut self, from: &[Self::Item]) -> Option<NonZeroUsize> {
        Self::Item::rp2040_memcpy_slice(from, self)
    }
}
