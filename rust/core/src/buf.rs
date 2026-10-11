//! A tiny fixed-capacity vector, so `core` needs no allocator.

/// Fixed-capacity, stack-allocated list. Pushing past capacity returns an
/// error instead of panicking.
#[derive(Clone, Debug)]
pub struct ArrayVec<T, const N: usize> {
    items: [Option<T>; N],
    len: usize,
}

impl<T, const N: usize> Default for ArrayVec<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> ArrayVec<T, N> {
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: core::array::from_fn(|_| None),
            len: 0,
        }
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Appends `item`, or hands it back if the list is full.
    ///
    /// # Errors
    ///
    /// Returns `Err(item)` when the list is full.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        match self.items.get_mut(self.len) {
            Some(slot) => {
                *slot = Some(item);
                self.len = self.len.saturating_add(1);
                Ok(())
            }
            None => Err(item),
        }
    }

    pub fn clear(&mut self) {
        for slot in &mut self.items {
            *slot = None;
        }
        self.len = 0;
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        self.items.get(i).and_then(Option::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter().take(self.len).filter_map(Option::as_ref)
    }

    /// Removes and yields all items in order.
    pub fn drain(&mut self) -> impl Iterator<Item = T> + '_ {
        let len = self.len;
        self.len = 0;
        self.items.iter_mut().take(len).filter_map(Option::take)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_until_full_then_hand_back() {
        let mut v: ArrayVec<u8, 3> = ArrayVec::new();
        assert_eq!(v.capacity(), 3);
        assert_eq!(v.len(), 0);
        assert!(v.is_empty());
        assert_eq!(v.push(10), Ok(()));
        assert!(!v.is_empty());
        assert_eq!(v.len(), 1);
        assert_eq!(v.push(20), Ok(()));
        assert_eq!(v.push(30), Ok(()));
        assert_eq!(v.len(), 3);
        assert_eq!(v.push(40), Err(40));
        assert_eq!(v.len(), 3);
        assert_eq!(v.capacity(), 3);
        assert_eq!(v.get(0), Some(&10));
        assert_eq!(v.get(2), Some(&30));
        assert_eq!(v.get(3), None);
        assert!(v.iter().copied().eq([10, 20, 30]));
    }

    #[test]
    fn drain_and_clear_empty_the_list() {
        let mut v: ArrayVec<u8, 4> = ArrayVec::default();
        assert_eq!(v.capacity(), 4);
        v.push(1).unwrap();
        v.push(2).unwrap();
        assert!(v.drain().eq([1, 2]));
        assert!(v.is_empty());
        assert_eq!(v.get(0), None);
        v.push(3).unwrap();
        assert_eq!(v.get(0), Some(&3));
        v.clear();
        assert_eq!(v.len(), 0);
        assert_eq!(v.get(0), None);
        assert_eq!(v.iter().count(), 0);
    }
}
