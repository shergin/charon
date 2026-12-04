//! Drops your slow values on another thread.
//!
//! Some values take a long time to drop. A large map or a deep tree has
//! many parts, and its drop frees each part. For a few hundred thousand
//! parts, this takes milliseconds. Code that must answer fast cannot wait
//! for that.
//!
//! Wrap such a value in a [`BackgroundDrop`]. You use the value as
//! before, through `Deref` and `DerefMut`. When the `BackgroundDrop`
//! drops, it sends the value to the drop thread and returns at once. The
//! drop thread drops the value a moment later. There is nothing to set up:
//! the first drop of a `BackgroundDrop` starts the thread.
//!
//! ```rust
//! use std::collections::HashMap;
//!
//! use charon::BackgroundDrop;
//!
//! // The index of a library. It has many words, so its drop is slow.
//! struct Index {
//!     words: BackgroundDrop<HashMap<String, Vec<u32>>>,
//! }
//!
//! let mut index = Index { words: BackgroundDrop::default() };
//! index.words.insert("river".to_owned(), vec![1, 7, 42]);
//! assert_eq!(index.words["river"], [1, 7, 42]);
//!
//! // Returns at once. The map drops on the drop thread.
//! drop(index);
//! ```
//!
//! # Guarantees
//!
//! - The drop of a `BackgroundDrop` does not wait for the drop thread, and this
//!   crate adds no panic to it. (When the value drops in place, its own
//!   destructor runs there, as in a usual drop.)
//! - At most 64 values wait for the drop thread. When the queue is full,
//!   the value drops in place, on the thread that drops the `BackgroundDrop`.
//!   Thus the memory of the values that wait has a limit, and the worst
//!   case is a usual drop plus a few tens of nanoseconds (the box and the
//!   failed send).
//! - When the platform cannot start a thread (for example,
//!   `wasm32-unknown-unknown`), each value drops in place.
//! - When a drop on the drop thread panics, the drop thread catches the
//!   panic and continues with the next value. The panic hook shows the
//!   message as usual.
//! - A `BackgroundDrop` that drops on the drop thread drops in place
//!   there. This occurs when a value on the drop thread contains a
//!   `BackgroundDrop`. The inner value does not go into the queue again.
//! - The values that one thread sends to the queue drop in the sequence in
//!   which that thread sent them. A value that drops in place drops at
//!   once, so it can drop before values that wait in the queue.
//!
//! # Cost
//!
//! The drop of a `BackgroundDrop` puts the value in a `Box` and sends the box
//! through a bounded channel. When the drop thread sleeps, the send also
//! wakes it. Most of the cost is that wake. These are the times on the
//! thread that drops the `BackgroundDrop`:
//!
//! | The drop thread | Median | 90th percentile |
//! | --- | ---: | ---: |
//! | is awake | 0.06 µs | 0.6 µs |
//! | sleeps | 1 µs | 4 µs |
//!
//! A usual drop frees one allocation in about 10 to 14 ns. Thus use
//! `BackgroundDrop` for values with thousands of allocations, not for small
//! values. For example, the usual drop of a `HashMap<u64, String>` with
//! 200,000 entries takes 2.2 ms, and the drop of a `BackgroundDrop` of it takes
//! 4 µs.
//!
//! The drop thread does the same work as a usual drop: the work moves, it
//! does not disappear. While the drop thread frees memory, a thread that
//! allocates at full speed is usually 0 to 5 percent slower. It can be much
//! slower when it allocates blocks of the same size as the blocks that the
//! drop thread frees. In some runs on macOS, such a thread needed up to 22
//! percent more time, and up to 2.4 times the time with `MallocNanoZone=0`.
//! This does not occur in each run.
//!
//! These numbers are from an Apple M1 Pro with macOS 26.7 and rustc 1.100,
//! on 2026-11-29 and 2026-12-03. The file `benchmarks/RESULTS.md` in the repository has
//! the full tables and the method.
//!
//! The first drop of a `BackgroundDrop` also starts the drop thread, one time.
//! To pay for this before your fast code runs, drop a small `BackgroundDrop`
//! when your program starts: `drop(charon::BackgroundDrop::new(()))`.
//!
//! # Exit
//!
//! When the process exits, values in the queue can stay without a drop,
//! as with [`std::mem::forget`]. The operating system gets the memory back.
//! When a drop has an effect outside memory (for example, a `BufWriter`
//! that writes its buffer to a file), call [`flush`] before the process
//! exits.
//!
//! # When not to use it
//!
//! - For small values: the box and the send cost more than the drop.
//! - On a hard real-time thread, such as an audio callback: the drop
//!   allocates a box and can make a system call to wake the drop thread.
//!   Use a crate that allocates before the drop, such as `basedrop`.
//! - For a lock-free data structure that must know when no reader uses a
//!   value: use an epoch or hazard-pointer crate, such as `crossbeam-epoch`.
//!
//! # Features
//!
//! - `serde`: `BackgroundDrop<T>` serializes and deserializes as `T`.

// The crate has two `unsafe` blocks, both `ManuallyDrop::take`. Each one has
// an `allow` on its function and a `SAFETY` comment.
#![deny(unsafe_code)]
#![warn(missing_docs)]
#![warn(clippy::undocumented_unsafe_blocks)]

mod background_drop;
mod drop_thread;

pub use background_drop::BackgroundDrop;
pub use drop_thread::flush;
