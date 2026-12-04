# charon

[![crates.io](https://img.shields.io/crates/v/charon.svg)](https://crates.io/crates/charon)
[![docs.rs](https://docs.rs/charon/badge.svg)](https://docs.rs/charon)
[![CI](https://github.com/shergin/charon/actions/workflows/ci.yml/badge.svg)](https://github.com/shergin/charon/actions/workflows/ci.yml)

**Your slow drops cross the river on another thread. You pay one obol and
go on.**

In the myth, Charon is the ferryman of the dead. He takes them across the
river Styx, and his fee is one obol, a small coin. This crate is a ferry
for dead values. You give it a value that is slow to drop. It takes the
value to another thread, and the drop occurs there. The fee is a few
microseconds.

Some values are slow to drop. A map with a million entries has a million
allocations, and its drop frees each one. That takes tens of
milliseconds, and your thread waits. A game that must draw the next
frame, or a server that must answer the next request, cannot wait that
long.

Wrap the field in a `BackgroundDrop`. That is all.

## What it looks like

```rust
use std::collections::HashMap;

use charon::BackgroundDrop;

// A library with a large catalog. The drop of the catalog is slow.
#[derive(Debug, Default, Clone)]
struct Library {
    name: String,
    catalog: BackgroundDrop<HashMap<u64, String>>,
}

let mut library = Library::default();
library.catalog.insert(1, "The Odyssey".to_owned());
assert_eq!(library.catalog[&1], "The Odyssey");

// Returns in microseconds. The catalog drops on the drop thread.
drop(library);
```

You use the field as before, through `Deref` and `DerefMut`. The choice
is on the type, so it covers each way a `Library` can drop: the end of a
scope, an assignment that replaces it, the drop of the last `Arc`. The
struct keeps its `#[derive]`: `BackgroundDrop<T>` forwards `Debug`,
`Display`, `Clone`, `Default`, `PartialEq`, `Eq`, `PartialOrd`, `Ord` and
`Hash` to `T`. A `for` loop over `&library.catalog` or
`&mut library.catalog` works as before, and `collect` can make a
`BackgroundDrop` directly.

To move one drop only to the drop thread, write
`drop(BackgroundDrop::new(old_catalog))`. To take the value out, so that
it drops in place again, call `BackgroundDrop::into_inner(catalog)`.

There is nothing to set up: no handle, collector, runtime, strategy or
setting. The first drop of a `BackgroundDrop` starts the drop thread. Its
name is `charon`, so you can find it in a profiler.

Install it with `cargo add charon`. It needs Rust 1.73 or later and has
no dependencies.

## Never worse than a usual drop

- The drop of a `BackgroundDrop` does not wait for the drop thread, and
  charon adds no panic to it.
- At most 64 values wait in the queue. When the queue is full, the value
  drops in place, on your thread. Thus the memory that waits has a limit,
  and the worst case is the usual drop that you had before, plus a few
  tens of nanoseconds for the box and the failed send.
- When a destructor panics on the drop thread, the drop thread catches
  the panic and continues with the next value. The panic hook shows the
  message as usual.
- A `BackgroundDrop` inside a value on the drop thread drops in place
  there. It does not go into the queue again.
- On a target that cannot start a thread, such as
  `wasm32-unknown-unknown`, each value drops in place.
- The values that one thread sends to the queue drop in the sequence in
  which that thread sent them. A value that drops in place drops at once,
  so it can drop before values that wait in the queue.

When a value drops in place, its own destructor runs on your thread, as
in a usual drop. No other crate in the [comparison](#other-crates) gives
all of these promises.

## The fee

The drop of a `BackgroundDrop` puts the value in a `Box` and sends the
box through a bounded `std::sync::mpsc` channel. When the drop thread
sleeps, the send also wakes it. Most of the fee is that wake, a system
call. The box costs only a few nanoseconds.

| On your thread | Median | 90th percentile |
| --- | ---: | ---: |
| Drop of a `BackgroundDrop`, the drop thread is awake | 0.06 µs | 0.6 µs |
| Drop of a `BackgroundDrop`, the drop thread sleeps | 1 µs | 4 µs |
| Usual drop, for each allocation | 10 to 14 ns | |
| Usual drop of a `HashMap<u64, String>` with 200,000 entries | 2.2 ms | |
| Drop of a `BackgroundDrop` of that map | 4 µs | |
| Usual drop of a `Vec<Vec<u64>>` with 200,000 vectors | 2.5 ms | |

The other crates with a drop thread pay the same wake: `defer-drop` takes
1.2 µs at the median when its thread sleeps. `basedrop` takes only 34 ns,
because its drop wakes nobody: you run its collector yourself.

So wrap values with thousands of allocations. For a few hundred
allocations or fewer, a usual drop is faster. Do not pay the ferry to
cross a puddle.

The work moves. It does not disappear. The drop thread needs about the
same time to free the same memory. Meanwhile, a thread that allocates at
full speed is usually 0 to 5 percent slower. But it can be much slower
when it allocates blocks of the same size as the blocks that the drop
thread frees. In some runs on macOS, such a thread needed up to 22
percent more time, and up to 2.4 times the time with `MallocNanoZone=0`.
The drop thread was also slower. This does not occur in each run, and
the cause is not known.

When you drop many small `BackgroundDrop` values back to back, the queue
fills and 41 to 47 percent of them drop in place: you pay for the box and
the usual drop, and you do not wait. The first drop of a `BackgroundDrop`
also starts the drop thread, one time. To pay for that early, drop a
small one at startup: `drop(charon::BackgroundDrop::new(()))`.

Measured on an Apple M1 Pro with macOS 26.7, rustc 1.100 and the system
allocator, on 2026-11-29 and 2026-12-03. [benchmarks/RESULTS.md](https://github.com/shergin/charon/blob/main/benchmarks/RESULTS.md)
has the full tables and the method.

## Try it

`stopwatch` drops a map of one million books in two ways, and then waits
for the drop thread:

```text
$ cargo run --release --example stopwatch
A catalog of 1000000 books:
  usual drop        42.81ms  your thread frees each book
  background drop    4.92µs  your thread pays the fee and goes on
  flush             49.21ms  you wait while the drop thread frees each book
The fee was 4.92µs. Charon did the rowing.
```

`frames` runs a game loop at 60 frames a second. Each frame builds a
world of 100,000 ships and drops the old one. Then the game waits for the
next refresh of the screen. The game runs 600 frames with a `World` field,
and then 600 frames with a `BackgroundDrop<World>` field:

```text
$ cargo run --release --example frames
600 frames at 60 a second, 100000 ships, a new world in each frame:
  field                     median       p99
  World                     5.96ms    6.77ms
  BackgroundDrop<World>     3.04ms    3.46ms
With `BackgroundDrop`, the old world crosses the river while the game waits.
When the drop thread is late, the next frame can be slower than with `World`.
```

Both outputs are from an Apple M1 Pro. Your numbers will be different.
The p99 column is the 6th slowest of 600 frames. The example does not
show the slowest frame, because it comes from the system: for one frame,
macOS can stop the game or run it on an efficiency core, in either run.

If the drop thread is not done when the next frame starts, the two
threads use the allocator at the same time, and that frame is slower. It
can be slower than with `World`. Thus `BackgroundDrop` helps most when
your thread waits between frames, as a game waits for the screen.

## Shared values

Put the `BackgroundDrop` inside the `Arc`: `Arc<BackgroundDrop<T>>`. The
value goes to the drop thread when the last `Arc` drops.
`BackgroundDrop<T>` has the same memory layout as `T`, so this adds no
indirection. Do not write `BackgroundDrop<Arc<T>>`: it sends each `Arc`
that drops to the drop thread. Most of these drops only decrease the
count, and each one pays the fee.

## `flush`: exit, tests and benchmarks

`charon::flush()` blocks until the drop thread drops each value that went
into the queue before the call. Charon waits for nobody, but `flush`
waits for Charon. Call it:

- before the process exits, when a drop has an effect outside memory
  (for example, a `BufWriter` that writes its buffer to a file);
- before a test checks the effect of a drop;
- before a benchmark starts the clock, so that old drops do not run while
  you measure.

Do not call `flush` while you hold a lock that a destructor in the queue
can need. `flush` waits for the drop thread, and the drop thread waits
for that lock, so neither one continues.

At exit, values in the queue can stay without a drop, as with
`std::mem::forget`. The operating system gets the memory back.

## When not to use it

- **For small values.** The box and the send cost more than the drop.
- **On a hard real-time thread, such as an audio callback.** The drop
  allocates a box and can make a system call. Use
  [`basedrop`](https://crates.io/crates/basedrop): it allocates when you
  make the value, so its drop does not allocate, lock or make a system
  call.
- **For a lock-free data structure that must know when no reader uses a
  value.** Use an epoch or hazard-pointer crate, such as
  [`crossbeam-epoch`](https://crates.io/crates/crossbeam-epoch).

## Other crates

This table compares what you must set up, what occurs when the drops
come faster than the thread can do them, and what occurs when a
destructor panics. It comes from the source of the latest version of
each crate, read on 2026-11-28.

| Crate | You set up | When the thread falls behind | When a destructor panics |
| --- | --- | --- | --- |
| `charon` 0.1.1 | nothing: wrap the field | at most 64 values wait; the next value drops in place | the thread catches the panic and continues |
| [`defer-drop`](https://crates.io/crates/defer-drop) 1.3.0 | nothing: wrap the field | the queue has no limit, so memory grows | the thread stops; each later drop panics on the thread that drops the value |
| [`backdrop`](https://crates.io/crates/backdrop) 0.1.11 | a strategy type parameter on each wrapped type | it depends on the strategy; with `GlobalTrashThreadStrategy`, your thread waits while the queue of 10 values is full | with `GlobalTrashThreadStrategy`, the thread stops; later values drop in place without a warning |
| [`dropout`](https://crates.io/crates/dropout) 0.1.0 | a `Dropper<T>` handle for each type, with its own thread; you pass it to each drop site | the queue has no limit, so memory grows; the drop of the last handle waits for its thread | the thread stops; later values drop in place without a warning |
| [`bgdrop`](https://crates.io/crates/bgdrop) 0.1.2 | a `Bgdrop` handle; you call `bgdrop.drop(value)` at each drop site | the queue has no limit, so memory grows | the thread stops; with one thread, later values drop in place without a warning |
| [`basedrop`](https://crates.io/crates/basedrop) 0.1.3 | a `Collector`, its handle at each `Owned::new`, and calls to `collect` from your code | there is no thread: values wait until you call `collect` | the panic occurs in your `collect` call |

## Small enough to read

The library has three files and about 200 lines of code. Most of
the lines forward traits to `T`. It uses std only. It has two `unsafe`
blocks, and both are `ManuallyDrop::take`: one in `drop` and one in
`into_inner`. The compiler rejects any other `unsafe` block. [src/drop_thread.rs](https://github.com/shergin/charon/blob/main/src/drop_thread.rs) holds the whole
mechanism. You can read it in five minutes.

## Features

- `serde`: `BackgroundDrop<T>` serializes and deserializes as `T`. It is
  off by default: `cargo add charon --features serde`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <https://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
