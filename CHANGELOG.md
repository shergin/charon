# Changelog

All notable changes to this crate are in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version
numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 0.1.1 - 2026-12-04

### Fixed

- The documentation said that a thread that allocates while the drop
  thread frees memory is 0 to 5 percent slower. That is true for a thread
  that frees each block soon after it allocates it. A thread that keeps
  blocks of the same size as the blocks that the drop thread frees can be
  much slower: in some runs on macOS, up to 22 percent, and up to 2.4
  times the time with `MallocNanoZone=0`. The README and the crate
  documentation now say this.

## 0.1.0 - 2026-12-04

The first release.

### Added

- `BackgroundDrop<T>`, a value that drops on another thread. `T` must be
  `Send` and `'static`. `BackgroundDrop<T>` has the same memory layout as
  `T`.
- `BackgroundDrop::new` wraps a value. It is a `const fn`.
- `BackgroundDrop::into_inner` unwraps the value, so that it drops in
  place again. It is an associated function, so that it does not hide a
  method of `T`.
- `Deref`, `DerefMut`, `AsRef<T>`, `AsMut<T>`, `Borrow<T>`, `BorrowMut<T>`
  and `From<T>` for `BackgroundDrop<T>`.
- `Debug`, `Display`, `Clone`, `Default`, `PartialEq`, `Eq`, `PartialOrd`,
  `Ord` and `Hash` for `BackgroundDrop<T>`, forwarded to `T`. `clone_from`
  is not forwarded, so the old value goes to the drop thread.
- `FromIterator` for `BackgroundDrop<T>`, and `IntoIterator` for
  `&BackgroundDrop<T>` and `&mut BackgroundDrop<T>`, forwarded to `T`.
  Thus `collect` and a `for` loop over `&wrapped` or `&mut wrapped` work.
- `flush`, which blocks until the drop thread drops each value that went
  into the queue before the call. Use it before the process exits, before
  a test checks the effect of a drop, and before a benchmark starts the
  clock. Do not call it while you hold a lock that a destructor in the
  queue can need.
- One drop thread, with the name `charon`. The first drop of a
  `BackgroundDrop` starts it. There is nothing to set up.
- The guarantees:
  - The drop of a `BackgroundDrop` does not wait for the drop thread, and
    the crate adds no panic to it.
  - At most 64 values wait in the queue. When the queue is full, the
    value drops in place.
  - When a destructor panics on the drop thread, the drop thread catches
    the panic and continues with the next value.
  - A `BackgroundDrop` inside a value on the drop thread drops in place
    there. It does not go into the queue again.
  - When the platform cannot start a thread (for example,
    `wasm32-unknown-unknown`), each value drops in place.
  - The values that one thread sends to the queue drop in the sequence in
    which that thread sent them.
- The `serde` feature: `BackgroundDrop<T>` serializes and deserializes as
  `T`.
- The minimum supported Rust version is 1.73.
