//! Fixed-capacity lists, so `core` needs no allocator: `heapless::Vec`, which
//! the firmware already linked (ADR 0100). The name stays so call sites read
//! as before.

/// Fixed-capacity, stack-allocated list. Pushing past capacity returns an
/// error instead of panicking.
pub type ArrayVec<T, const N: usize> = heapless::Vec<T, N>;
