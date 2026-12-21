//! A queue with one writer and one reader, of a fixed size, that never waits: `push` says when it is full, `pop`
//! when it is empty. Each side only reads the other side's count and moves its own, so neither side ever holds a lock
//! or waits for the other: the sound card's thread reads the engine's changes from one such queue and hands back what
//! it let go through another. Nothing here allocates after `ring` made the queue.

use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Ring<T> {
    cells: Box<[UnsafeCell<Option<T>>]>,
    /// `cells.len() - 1`: the length is a power of two, so a count's cell is `count & mask`, also after it wraps
    mask: usize,
    /// how many items the reader took, ever (only the reader moves it)
    taken: AtomicUsize,
    /// how many items the writer put, ever (only the writer moves it)
    put: AtomicUsize,
}

// SAFETY: a cell is touched by one side at a time. The writer fills only the cell at `put`, and only while
// `put - taken` is below the length, so the reader is done with it; the reader empties only the cell at `taken`, and
// only while `taken` is below `put`, so the writer has filled it. Each side moves its count with Release after its
// cell's work, and reads the other side's count with Acquire before its own.
unsafe impl<T: Send> Sync for Ring<T> {}

/// The writing end (one only: it can't be copied).
pub struct Writer<T> {
    ring: Arc<Ring<T>>,
}

/// The reading end (one only: it can't be copied).
pub struct Reader<T> {
    ring: Arc<Ring<T>>,
}

/// A queue that holds at least `size` items (a power of two at least: 2, 4, 8 …).
pub fn ring<T>(size: usize) -> (Writer<T>, Reader<T>) {
    let len = size.max(2).next_power_of_two();
    let ring = Arc::new(Ring {
        cells: (0..len).map(|_| UnsafeCell::new(None)).collect(),
        mask: len - 1,
        taken: AtomicUsize::new(0),
        put: AtomicUsize::new(0),
    });
    (Writer { ring: Arc::clone(&ring) }, Reader { ring })
}

impl<T> Writer<T> {
    /// The item at the end of the queue; the item back when the queue is full.
    pub fn push(&mut self, item: T) -> Result<(), T> {
        let ring = &*self.ring;
        let put = ring.put.load(Ordering::Relaxed);
        if put.wrapping_sub(ring.taken.load(Ordering::Acquire)) > ring.mask {
            return Err(item);
        }
        // SAFETY: (the Sync note above) the reader has emptied this cell and won't read it until `put` moves on.
        unsafe { *ring.cells[put & ring.mask].get() = Some(item) };
        ring.put.store(put.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// Whether `push` would take an item now (room only grows until this side pushes: only the reader frees cells).
    pub fn has_room(&self) -> bool {
        let ring = &*self.ring;
        ring.put.load(Ordering::Relaxed).wrapping_sub(ring.taken.load(Ordering::Acquire)) <= ring.mask
    }
}

impl<T> Reader<T> {
    /// The item at the front of the queue, or None when it is empty.
    pub fn pop(&mut self) -> Option<T> {
        let ring = &*self.ring;
        let taken = ring.taken.load(Ordering::Relaxed);
        if taken == ring.put.load(Ordering::Acquire) {
            return None;
        }
        // SAFETY: (the Sync note above) the writer has filled this cell and won't touch it until `taken` moves on.
        let item = unsafe { (*ring.cells[taken & ring.mask].get()).take() };
        ring.taken.store(taken.wrapping_add(1), Ordering::Release);
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_order_until_full_then_room_again() {
        let (mut w, mut r) = ring(3);
        let pushed: Vec<bool> = (0..5).map(|i| w.push(i).is_ok()).collect();
        assert_eq!(pushed, [true, true, true, true, false], "a size of 3 holds 4 (the next power of two)");
        assert!(!w.has_room());
        assert_eq!(r.pop(), Some(0));
        assert!(w.has_room());
        assert!(w.push(9).is_ok());
        let rest: Vec<i32> = std::iter::from_fn(|| r.pop()).collect();
        assert_eq!(rest, [1, 2, 3, 9]);
        assert_eq!(r.pop(), None);
    }

    #[test]
    fn two_threads_pass_every_item_once_in_order() {
        let (mut w, mut r) = ring::<Box<u64>>(8);
        let count = 200_000u64;
        let writer = std::thread::spawn(move || {
            let mut i = 0;
            while i < count {
                match w.push(Box::new(i)) {
                    Ok(()) => i += 1,
                    Err(_) => std::hint::spin_loop(),
                }
            }
        });
        let mut next = 0;
        while next < count {
            if let Some(item) = r.pop() {
                assert_eq!(*item, next);
                next += 1;
            } else {
                std::hint::spin_loop();
            }
        }
        writer.join().expect("the writer thread");
        assert_eq!(r.pop(), None);
    }

    #[test]
    fn items_left_in_the_queue_are_dropped_with_it() {
        let item = Arc::new(());
        let (mut w, r) = ring(4);
        assert!(w.push(Arc::clone(&item)).is_ok());
        drop((w, r));
        assert_eq!(Arc::strong_count(&item), 1);
    }
}
