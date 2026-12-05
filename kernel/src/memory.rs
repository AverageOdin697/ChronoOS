use core::mem::{align_of, size_of};
use limine::memory_map::{Entry, EntryType};

const PAGE: u64 = 4096;

/// Exclusive owner of allocations drawn from the mapped, usable physical ranges.
pub struct Frames<'a> {
    entries: &'a [&'a Entry],
    offset: u64,
    index: usize,
    next: u64,
}

impl<'a> Frames<'a> {
    /// The map must contain disjoint usable ranges mapped writable at `offset`
    /// by Limine. There must be no other allocator or owner of those ranges.
    pub unsafe fn new(entries: &'a [&'a Entry], offset: u64) -> Self {
        Self {
            entries,
            offset,
            index: 0,
            next: PAGE,
        }
    }

    pub fn usable_bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter(|entry| entry.entry_type == EntryType::USABLE)
            .fold(0_u64, |total, entry| total.saturating_add(entry.length))
    }

    /// Place an object in whole contiguous frames. Frames are kept until reboot.
    pub fn place<T>(&mut self, value: T) -> Option<&mut T> {
        if size_of::<T>() == 0 || align_of::<T>() > PAGE as usize {
            return None;
        }
        let bytes = (size_of::<T>() as u64).div_ceil(PAGE).checked_mul(PAGE)?;
        for (index, entry) in self.entries.iter().enumerate().skip(self.index) {
            if entry.entry_type != EntryType::USABLE {
                continue;
            }
            let Some(limit) = entry.base.checked_add(entry.length) else {
                continue;
            };
            let minimum = if index == self.index { self.next } else { PAGE };
            let Some(start) = entry.base.max(minimum).checked_next_multiple_of(PAGE) else {
                continue;
            };
            let Some(end) = start.checked_add(bytes) else {
                continue;
            };
            if end > limit {
                continue;
            }
            let addr = self.offset.checked_add(start)?;
            self.offset.checked_add(end - 1)?;
            if addr == 0 || addr % align_of::<T>() as u64 != 0 {
                return None;
            }
            self.index = index;
            self.next = end;
            let ptr = addr as *mut T;
            // The checked span belongs exclusively to this allocator and meets T's alignment.
            unsafe {
                ptr.write(value);
                return Some(&mut *ptr);
            }
        }
        None
    }
}
