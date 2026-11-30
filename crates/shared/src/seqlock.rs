//! Lock-free shared-memory primitives: inline UTF-8 strings ([`FixedStr`]), single-writer [`SeqLock`], and
//! single-producer/single-consumer [`KeyQueue`].

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU32, Ordering, fence};

/// Single-producer, single-consumer queue of `N` key codes in shared memory (`N` a power of two, so the
/// counters wrap cleanly). When full, new keys are dropped.
#[repr(C)]
pub struct KeyQueue<const N: usize = 16> {
    head: AtomicU32,
    tail: AtomicU32,
    keys: [AtomicU32; N],
}

impl<const N: usize> KeyQueue<N> {
    const LEN: u32 = {
        assert!(N.is_power_of_two() && N <= 1 << 16);
        N as u32
    };

    /// Must only be called from one writer at a time. Returns false if the queue was full.
    pub fn push(&self, key: u32) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= Self::LEN {
            return false;
        }
        self.keys[(tail % Self::LEN) as usize].store(key, Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// Must only be called from one reader at a time.
    pub fn pop(&self) -> Option<u32> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let key = self.keys[(head % Self::LEN) as usize].load(Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(key)
    }
}

/// A UTF-8 string stored inline in shared memory: NUL-padded, truncated at a character boundary.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FixedStr<const N: usize>([u8; N]);

impl<const N: usize> FixedStr<N> {
    pub fn new(value: &str) -> Self {
        let mut end = value.len().min(N);
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0u8; N];
        bytes[..end].copy_from_slice(&value.as_bytes()[..end]);
        Self(bytes)
    }

    pub fn as_str(&self) -> &str {
        let len = self.0.iter().position(|&b| b == 0).unwrap_or(N);
        // Bytes always come from a &str cut at a character boundary, but shared memory is written by
        // another process; fall back to the longest valid prefix rather than trusting it.
        match std::str::from_utf8(&self.0[..len]) {
            Ok(text) => text,
            Err(error) => std::str::from_utf8(&self.0[..error.valid_up_to()]).unwrap_or_default(),
        }
    }
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self([0; N])
    }
}

impl<const N: usize> std::fmt::Debug for FixedStr<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(feature = "serde")]
impl<const N: usize> serde::Serialize for FixedStr<N> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Single-writer sequence lock for plain data shared across processes. The writer's process may die in the
/// middle of a write (the game crashing), leaving the sequence odd: readers then give up rather than wait
/// for ever ([`SeqLock::read`]), and the next writer starts from an even sequence again.
#[repr(C)]
pub struct SeqLock<T: Plain> {
    sequence: AtomicU32,
    value: UnsafeCell<T>,
}

/// Plain data a [`SeqLock`] may hold: a read that overlapped a write (thrown away after) still makes a valid
/// value, each of its bytes taken whole from one of two valid values. Integers, floats, `bool`s (a byte each)
/// and byte strings, in `#[repr(C)]` structs, qualify; enums, references and pointers don't.
///
/// # Safety
/// Any mix of the bytes of two valid values, byte by byte, must be a valid value.
pub unsafe trait Plain: Copy {}

// SAFETY: the value is only ever written by one writer at a time (`write`'s contract) and read whole, a
// read that overlapped a write being thrown away (`read`).
unsafe impl<T: Plain> Sync for SeqLock<T> {}

/// How many times [`SeqLock::read`] tries before deciding a write will never finish.
pub const SEQLOCK_READ_TRIES: u32 = 100_000;

impl<T: Plain> SeqLock<T> {
    /// Must only be called from one writer at a time.
    pub fn write(&self, value: &T) {
        // Even, whatever a writer that died mid-write left (odd), so odd means "being written" again.
        let sequence = self.sequence.load(Ordering::Relaxed) & !1;
        self.sequence.store(sequence.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        // SAFETY: the cell is ours to write: one writer at a time, readers only copying it out.
        unsafe { std::ptr::write_volatile(self.value.get(), *value) };
        fence(Ordering::Release);
        self.sequence.store(sequence.wrapping_add(2), Ordering::Release);
    }

    /// A consistent snapshot, retrying while a write is in progress; `None` if one never finishes (its
    /// writer died in the middle of it), after [`SEQLOCK_READ_TRIES`] tries (a write takes well under a
    /// microsecond).
    pub fn read(&self) -> Option<T> {
        for _ in 0..SEQLOCK_READ_TRIES {
            let before = self.sequence.load(Ordering::Acquire);
            if before % 2 == 1 {
                std::hint::spin_loop();
                continue;
            }
            // SAFETY: a copy of plain data (`Plain`): valid even if a write overlapped it, and then thrown away.
            let value = unsafe { std::ptr::read_volatile(self.value.get()) };
            fence(Ordering::Acquire);
            if self.sequence.load(Ordering::Relaxed) == before {
                return Some(value);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Telemetry, TruckInfo};

    // SAFETY: integers only (see `Plain`).
    unsafe impl Plain for [u64; 8] {}
    // SAFETY: an integer (see `Plain`).
    unsafe impl Plain for u32 {}

    #[test]
    fn seqlock_round_trip() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(Telemetry::default()) };
        let value = Telemetry { speed: 22.5, game_time: 600, electric_enabled: true, ..Default::default() };
        lock.write(&value);
        assert_eq!(lock.read(), Some(value));
    }

    #[test]
    fn readers_never_see_a_write_half_done() {
        // A value whose halves always match when written whole.
        let lock = std::sync::Arc::new(SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new([0u64; 8]) });
        let writer = {
            let lock = lock.clone();
            std::thread::spawn(move || {
                for i in 1..=200_000u64 {
                    lock.write(&[i; 8]);
                }
            })
        };
        let mut read = 0;
        while !writer.is_finished() {
            if let Some(value) = lock.read() {
                assert!(value.iter().all(|&part| part == value[0]), "torn: {value:?}");
                read += 1;
            }
        }
        writer.join().unwrap();
        assert!(read > 0);
        assert_eq!(lock.read(), Some([200_000; 8]));
    }

    #[test]
    fn a_writer_dying_mid_write_neither_hangs_readers_nor_breaks_the_next_writer() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(7u32) };
        lock.write(&1);
        // The game crashed between the two sequence stores: odd, and never finished.
        lock.sequence.fetch_add(1, Ordering::Relaxed);
        let started = std::time::Instant::now();
        assert_eq!(lock.read(), None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        // The next session writes: readers get its value, and stay right for the writes after.
        lock.write(&2);
        assert_eq!(lock.read(), Some(2));
        lock.write(&3);
        assert_eq!(lock.read(), Some(3));
        assert_eq!(lock.sequence.load(Ordering::Relaxed) % 2, 0);
    }

    #[test]
    fn fixed_str_round_trip() {
        let text = FixedStr::<16>::new("XG+");
        assert_eq!(text.as_str(), "XG+");
        assert_eq!(FixedStr::<16>::default().as_str(), "");
    }

    #[test]
    fn fixed_str_truncates_at_char_boundary() {
        // "ö" is two bytes; a 4-byte buffer cannot hold "Kröl" (5 bytes) and must not split the "ö".
        assert_eq!(FixedStr::<4>::new("Kröl").as_str(), "Krö");
        assert_eq!(FixedStr::<3>::new("Kröl").as_str(), "Kr");
    }

    #[test]
    fn fixed_str_tolerates_invalid_bytes() {
        let mut bytes = [0u8; 8];
        bytes[..4].copy_from_slice(&[b'D', b'A', 0xC3, b'F']);
        assert_eq!(FixedStr::<8>(bytes).as_str(), "DA");
    }

    #[test]
    fn truck_info_through_seqlock() {
        let lock = SeqLock { sequence: AtomicU32::new(0), value: UnsafeCell::new(TruckInfo::default()) };
        let truck = TruckInfo {
            brand_id: FixedStr::new("daf"),
            brand: FixedStr::new("DAF"),
            id: FixedStr::new("vehicle.daf.2021"),
            name: FixedStr::new("XG+"),
            head: [-0.722, 1.696, 0.686],
            plate: FixedStr::new("CA 324KD"),
            plate_country: FixedStr::new("italy"),
        };
        lock.write(&truck);
        assert_eq!(lock.read(), Some(truck));
    }

    #[test]
    fn key_queue_keeps_order_and_drops_when_full() {
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let queue: KeyQueue = unsafe { std::mem::zeroed() };
        assert_eq!(queue.pop(), None);
        for key in 0..16 {
            assert!(queue.push(key));
        }
        assert!(!queue.push(99), "full");
        assert_eq!(queue.pop(), Some(0));
        assert!(queue.push(100));
        let rest: Vec<u32> = std::iter::from_fn(|| queue.pop()).collect();
        assert_eq!(rest.first(), Some(&1));
        assert_eq!(rest.last(), Some(&100));
        assert_eq!(rest.len(), 16);
        // A longer one holds as many.
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let typed: KeyQueue<64> = unsafe { std::mem::zeroed() };
        assert_eq!((0..100).filter(|&key| typed.push(key)).count(), 64);
    }

    #[test]
    fn key_queue_survives_counter_wraparound() {
        // SAFETY: a key queue is atomics only: all zeros is a valid, empty queue.
        let queue: KeyQueue = unsafe { std::mem::zeroed() };
        queue.head.store(u32::MAX - 1, Ordering::Relaxed);
        queue.tail.store(u32::MAX - 1, Ordering::Relaxed);
        for key in 1..=4 {
            assert!(queue.push(key));
        }
        assert_eq!(std::iter::from_fn(|| queue.pop()).collect::<Vec<_>>(), [1, 2, 3, 4]);
    }
}
