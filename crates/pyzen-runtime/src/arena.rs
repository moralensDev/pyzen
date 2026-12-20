//! Safe handle-based process arena for Pyzen 0.1 runtime objects.
//!
//! Heap values (`str`, `list[T]`, `tuple[...]`, `range`) are represented across
//! the native ABI as 64-bit integer handles (`u64`) indexing into this arena.
//! Handle `0` is pre-populated for every category as an empty sentinel so
//! zero-initialized slots can never cause memory unsafety.
//!
//! Per `ADR-0009`, objects live until process termination (when the arena is
//! dropped at the end of `pyzen_rt_run_main`). Every allocation uses checked
//! reservation (`try_reserve`) so out-of-memory conditions report `E6004`.

#![forbid(unsafe_code)]

use std::cell::RefCell;

use pyzen_source::SourceFile;

/// Error returned when a list index is negative or out of bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexBoundsError;

/// Error returned when allocating a `range`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeAllocError {
    /// Arena out of memory (`E6004`).
    OutOfMemory,
    /// Element count exceeds `i64::MAX` (`E6002`).
    LengthOverflow,
}

/// Runtime representation of a `range(start, stop, step)` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeVal {
    /// Inclusive start value.
    pub start: i64,
    /// Exclusive stop bound.
    pub stop: i64,
    /// Non-zero step increment.
    pub step: i64,
    /// Precomputed element count (`>= 0`).
    pub len: i64,
}

/// Process-scoped arena owning all dynamically allocated values and debug source metadata.
pub struct RuntimeState {
    source: Option<SourceFile>,
    strings: Vec<String>,
    string_char_lens: Vec<i64>,
    lists: Vec<Vec<u64>>,
    tuples: Vec<Vec<u64>>,
    ranges: Vec<RangeVal>,
    objects: Vec<Vec<u64>>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeState {
    /// Creates a fresh arena with handle `0` sentinels pre-allocated.
    #[must_use]
    pub fn new() -> Self {
        Self {
            source: None,
            strings: vec![String::new()],
            string_char_lens: vec![0],
            lists: vec![Vec::new()],
            tuples: vec![Vec::new()],
            ranges: vec![RangeVal {
                start: 0,
                stop: 0,
                step: 1,
                len: 0,
            }],
            objects: vec![Vec::new()],
        }
    }

    /// Resets and releases arena memory, optionally installing `source` metadata.
    pub fn reset(&mut self, source: Option<SourceFile>) {
        *self = Self::new();
        self.source = source;
    }

    /// Returns the embedded [`SourceFile`] for rendering runtime diagnostics, if registered.
    #[must_use]
    pub const fn source(&self) -> Option<&SourceFile> {
        self.source.as_ref()
    }

    /// Allocates a UTF-8 string in the arena, returning its `u64` handle (`None` on OOM).
    pub fn alloc_str(&mut self, text: &str) -> Option<u64> {
        if text.is_empty() {
            return Some(0);
        }
        self.strings.try_reserve(1).ok()?;
        self.string_char_lens.try_reserve(1).ok()?;

        let mut owned = String::new();
        owned.try_reserve_exact(text.len()).ok()?;
        owned.push_str(text);

        let char_len = i64::try_from(owned.chars().count()).ok()?;
        let handle = u64::try_from(self.strings.len()).ok()?;
        self.strings.push(owned);
        self.string_char_lens.push(char_len);
        Some(handle)
    }

    /// Allocates an already-owned [`String`] in the arena (`None` on OOM).
    pub fn alloc_owned_string(&mut self, owned: String) -> Option<u64> {
        if owned.is_empty() {
            return Some(0);
        }
        self.strings.try_reserve(1).ok()?;
        self.string_char_lens.try_reserve(1).ok()?;

        let char_len = i64::try_from(owned.chars().count()).ok()?;
        let handle = u64::try_from(self.strings.len()).ok()?;
        self.strings.push(owned);
        self.string_char_lens.push(char_len);
        Some(handle)
    }

    /// Reads the UTF-8 slice for `handle` (falls back to `""` for invalid/zero handles).
    #[must_use]
    pub fn get_str(&self, handle: u64) -> &str {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.strings.get(idx))
            .map_or("", String::as_str)
    }

    /// Returns the cached Unicode scalar count of string `handle`.
    #[must_use]
    pub fn str_char_len(&self, handle: u64) -> i64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.string_char_lens.get(idx).copied())
            .unwrap_or(0)
    }

    /// Concatenates two string handles into a newly allocated arena string (`None` on OOM).
    pub fn concat_str(&mut self, lhs: u64, rhs: u64) -> Option<u64> {
        if lhs == 0 {
            return Some(rhs);
        }
        if rhs == 0 {
            return Some(lhs);
        }
        let a_len = self.get_str(lhs).len();
        let b_len = self.get_str(rhs).len();
        let total = a_len.checked_add(b_len)?;

        let mut combined = String::new();
        combined.try_reserve_exact(total).ok()?;
        combined.push_str(self.get_str(lhs));
        combined.push_str(self.get_str(rhs));
        self.alloc_owned_string(combined)
    }

    /// Allocates a fixed-length mutable list of `len` zeroed 64-bit element slots (`None` on OOM).
    pub fn alloc_list(&mut self, len: usize) -> Option<u64> {
        self.lists.try_reserve(1).ok()?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(len).ok()?;
        slots.resize(len, 0);
        let handle = u64::try_from(self.lists.len()).ok()?;
        self.lists.push(slots);
        Some(handle)
    }

    /// Returns the length of `list` handle.
    #[must_use]
    pub fn list_len(&self, handle: u64) -> i64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.lists.get(idx))
            .and_then(|v| i64::try_from(v.len()).ok())
            .unwrap_or(0)
    }

    /// Reads element `index` from `list` ([`IndexBoundsError`] if negative or `>= len`).
    pub fn list_get(&self, handle: u64, index: i64) -> Result<u64, IndexBoundsError> {
        if index < 0 {
            return Err(IndexBoundsError);
        }
        let idx = usize::try_from(index).map_err(|_| IndexBoundsError)?;
        let list_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.lists.get(list_idx).ok_or(IndexBoundsError)?;
        slots.get(idx).copied().ok_or(IndexBoundsError)
    }

    /// Writes `bits` into element `index` of `list` ([`IndexBoundsError`] if negative or `>= len`).
    pub fn list_set(&mut self, handle: u64, index: i64, bits: u64) -> Result<(), IndexBoundsError> {
        if index < 0 {
            return Err(IndexBoundsError);
        }
        let idx = usize::try_from(index).map_err(|_| IndexBoundsError)?;
        let list_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.lists.get_mut(list_idx).ok_or(IndexBoundsError)?;
        let slot = slots.get_mut(idx).ok_or(IndexBoundsError)?;
        *slot = bits;
        Ok(())
    }

    /// Allocates a class instance with `len` zeroed 64-bit field slots (`None` on OOM).
    pub fn alloc_object(&mut self, len: usize) -> Option<u64> {
        self.objects.try_reserve(1).ok()?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(len).ok()?;
        slots.resize(len, 0);
        let handle = u64::try_from(self.objects.len()).ok()?;
        self.objects.push(slots);
        Some(handle)
    }

    /// Reads field `index` from object `handle` ([`IndexBoundsError`] if negative or out of range).
    pub fn object_get(&self, handle: u64, index: i64) -> Result<u64, IndexBoundsError> {
        if index < 0 {
            return Err(IndexBoundsError);
        }
        let idx = usize::try_from(index).map_err(|_| IndexBoundsError)?;
        let obj_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.objects.get(obj_idx).ok_or(IndexBoundsError)?;
        slots.get(idx).copied().ok_or(IndexBoundsError)
    }

    /// Writes `bits` into field `index` of object `handle` ([`IndexBoundsError`] if out of range).
    pub fn object_set(
        &mut self,
        handle: u64,
        index: i64,
        bits: u64,
    ) -> Result<(), IndexBoundsError> {
        if index < 0 {
            return Err(IndexBoundsError);
        }
        let idx = usize::try_from(index).map_err(|_| IndexBoundsError)?;
        let obj_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.objects.get_mut(obj_idx).ok_or(IndexBoundsError)?;
        let slot = slots.get_mut(idx).ok_or(IndexBoundsError)?;
        *slot = bits;
        Ok(())
    }

    /// Returns the field count of object `handle` (0 for unknown handles).
    #[must_use]
    pub fn object_len(&self, handle: u64) -> i64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.objects.get(idx))
            .and_then(|v| i64::try_from(v.len()).ok())
            .unwrap_or(0)
    }

    /// Allocates a mutable list initialized from an existing vector of 64-bit slots (`None` on OOM).
    pub fn alloc_list_from_vec(&mut self, slots: Vec<u64>) -> Option<u64> {
        self.lists.try_reserve(1).ok()?;
        let handle = u64::try_from(self.lists.len()).ok()?;
        self.lists.push(slots);
        Some(handle)
    }

    /// Returns a cloned snapshot of all 64-bit element slots in `list` handle.
    #[must_use]
    pub fn list_slots_clone(&self, handle: u64) -> Vec<u64> {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.lists.get(idx))
            .cloned()
            .unwrap_or_default()
    }

    /// Appends `bits` to the end of `list` in place (`None` on OOM or sentinel handle `0`).
    pub fn list_push(&mut self, handle: u64, bits: u64) -> Option<()> {
        if handle == 0 {
            return None;
        }
        let list_idx = usize::try_from(handle).ok()?;
        let slots = self.lists.get_mut(list_idx)?;
        slots.try_reserve(1).ok()?;
        slots.push(bits);
        Some(())
    }

    /// Removes and returns the last element of `list` ([`IndexBoundsError`] if empty).
    pub fn list_pop(&mut self, handle: u64) -> Result<u64, IndexBoundsError> {
        if handle == 0 {
            return Err(IndexBoundsError);
        }
        let list_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.lists.get_mut(list_idx).ok_or(IndexBoundsError)?;
        slots.pop().ok_or(IndexBoundsError)
    }

    /// Allocates a new list containing all elements of `a` followed by all elements of `b` (`None` on OOM).
    pub fn list_concat(&mut self, a: u64, b: u64) -> Option<u64> {
        let a_slots = self.list_slots_clone(a);
        let b_slots = self.list_slots_clone(b);
        let total = a_slots.len().checked_add(b_slots.len())?;
        let mut combined = Vec::new();
        combined.try_reserve_exact(total).ok()?;
        combined.extend_from_slice(&a_slots);
        combined.extend_from_slice(&b_slots);
        self.alloc_list_from_vec(combined)
    }

    /// Allocates a sub-list `xs[start..end]` (`Err(IndexBoundsError)` if `start < 0`, `end < start`,
    /// or `end > len`; `Ok(None)` on OOM).
    pub fn list_slice(
        &mut self,
        handle: u64,
        start: i64,
        end: i64,
    ) -> Result<Option<u64>, IndexBoundsError> {
        if start < 0 || end < start {
            return Err(IndexBoundsError);
        }
        let s_idx = usize::try_from(start).map_err(|_| IndexBoundsError)?;
        let e_idx = usize::try_from(end).map_err(|_| IndexBoundsError)?;
        let list_idx = usize::try_from(handle).map_err(|_| IndexBoundsError)?;
        let slots = self.lists.get(list_idx).ok_or(IndexBoundsError)?;
        if e_idx > slots.len() {
            return Err(IndexBoundsError);
        }
        let sub_len = e_idx - s_idx;
        let mut sub = Vec::new();
        if sub.try_reserve_exact(sub_len).is_err() {
            return Ok(None);
        }
        sub.extend_from_slice(&slots[s_idx..e_idx]);
        Ok(self.alloc_list_from_vec(sub))
    }

    /// Copies a homogeneous `tuple` handle's elements into a newly allocated mutable list (`None` on OOM).
    pub fn tuple_to_list(&mut self, tuple_handle: u64) -> Option<u64> {
        let tup_slots = usize::try_from(tuple_handle)
            .ok()
            .and_then(|idx| self.tuples.get(idx))
            .cloned()
            .unwrap_or_default();
        let mut copy = Vec::new();
        copy.try_reserve_exact(tup_slots.len()).ok()?;
        copy.extend_from_slice(&tup_slots);
        self.alloc_list_from_vec(copy)
    }

    /// Allocates an immutable tuple of `len` 64-bit slots (`None` on OOM).
    pub fn alloc_tuple(&mut self, len: usize) -> Option<u64> {
        if len == 0 {
            return Some(0);
        }
        self.tuples.try_reserve(1).ok()?;
        let mut slots = Vec::new();
        slots.try_reserve_exact(len).ok()?;
        slots.resize(len, 0);
        let handle = u64::try_from(self.tuples.len()).ok()?;
        self.tuples.push(slots);
        Some(handle)
    }

    /// Populates field `index` of `tuple` during construction.
    pub fn tuple_init_set(&mut self, handle: u64, index: usize, bits: u64) {
        if let Ok(tup_idx) = usize::try_from(handle)
            && let Some(slots) = self.tuples.get_mut(tup_idx)
            && let Some(slot) = slots.get_mut(index)
        {
            *slot = bits;
        }
    }

    /// Returns the field count of `tuple`.
    #[must_use]
    pub fn tuple_len(&self, handle: u64) -> i64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.tuples.get(idx))
            .and_then(|v| i64::try_from(v.len()).ok())
            .unwrap_or(0)
    }

    /// Reads static field `index` of `tuple`.
    #[must_use]
    pub fn tuple_get(&self, handle: u64, index: usize) -> u64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.tuples.get(idx))
            .and_then(|v| v.get(index).copied())
            .unwrap_or(0)
    }

    /// Allocates a `range(start, stop, step)` value (`step` must be non-zero).
    pub fn alloc_range(
        &mut self,
        start: i64,
        stop: i64,
        step: i64,
    ) -> Result<u64, RangeAllocError> {
        let len_128 = compute_range_len(i128::from(start), i128::from(stop), i128::from(step));
        let len = i64::try_from(len_128).map_err(|_| RangeAllocError::LengthOverflow)?;
        if len == 0 {
            return Ok(0);
        }
        self.ranges
            .try_reserve(1)
            .map_err(|_| RangeAllocError::OutOfMemory)?;
        let handle = u64::try_from(self.ranges.len()).map_err(|_| RangeAllocError::OutOfMemory)?;
        self.ranges.push(RangeVal {
            start,
            stop,
            step,
            len,
        });
        Ok(handle)
    }

    /// Returns the element count of `range` handle.
    #[must_use]
    pub fn range_len(&self, handle: u64) -> i64 {
        usize::try_from(handle)
            .ok()
            .and_then(|idx| self.ranges.get(idx))
            .map_or(0, |r| r.len)
    }

    /// Computes element `index` (`start + index * step`) of `range` handle.
    #[must_use]
    pub fn range_get(&self, handle: u64, index: i64) -> i64 {
        let Some(r) = usize::try_from(handle)
            .ok()
            .and_then(|idx| self.ranges.get(idx))
        else {
            return 0;
        };
        let val = i128::from(r.start) + i128::from(index) * i128::from(r.step);
        i64::try_from(val).unwrap_or(0)
    }
}

fn compute_range_len(start: i128, stop: i128, step: i128) -> i128 {
    if step > 0 && start < stop {
        1 + (stop - 1 - start) / step
    } else if step < 0 && start > stop {
        let abs_step = -step;
        1 + (start - 1 - stop) / abs_step
    } else {
        0
    }
}

thread_local! {
    static STATE: RefCell<RuntimeState> = RefCell::new(RuntimeState::new());
}

/// Runs `f` with shared access to the active thread's [`RuntimeState`].
pub fn with_state<R>(f: impl FnOnce(&RuntimeState) -> R) -> R {
    STATE.with(|cell| f(&cell.borrow()))
}

/// Runs `f` with mutable access to the active thread's [`RuntimeState`].
pub fn with_state_mut<R>(f: impl FnOnce(&mut RuntimeState) -> R) -> R {
    STATE.with(|cell| f(&mut cell.borrow_mut()))
}
