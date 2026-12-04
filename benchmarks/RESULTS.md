# Benchmark results

This file is the source of each number in the README and in the crate
documentation. When a number here changes, update each place that quotes
it in the same change. The output of the `frames` example in the README
comes from [The `frames` example](#the-frames-example).

Run the benchmarks with:

```sh
cargo run -p charon-benchmarks --release -- all > report.md
```

The argument selects one section: `a`, `b`, `c`, `d` or `all`. The
program writes a Markdown report to the standard output. One run of `all`
takes about 8 minutes. Section D takes about 30 seconds.

## Headline numbers

The tables in this part come from run 4. The numbers in brackets are the
lowest and the highest value of runs 1, 3 and 4. All numbers are on the
machine in [Setup](#setup).

### Cost of one drop on the calling thread

The value is a `Vec<u8>` with one allocation. The time is in nanoseconds.
"Asleep" is the regime "pause 1 ms, caller spins": the drop comes when the
drop thread sleeps. "Awake" is the regime "back to back": the drops come
one after the other. The basedrop drop does not wake its collector thread
in either regime.

| variant | asleep, p50 | asleep, p90 | awake, p50 | awake, p90 |
|---|---:|---:|---:|---:|
| charon `BackgroundDrop` | 1,076 (1,025 to 1,167) | 4,250 (4,229 to 4,354) | 62 (62 to 62) | 562 (562 to 592) |
| defer-drop `DeferDrop` | 1,188 (1,062 to 1,331) | 4,812 (4,284 to 4,812) | 153 (153 to 552) | 187 (179 to 677) |
| basedrop `Owned` drop | 34 (34 to 36) | 60 (48 to 187) | 8 (8 to 10) | 12 (12 to 12) |
| basedrop `Owned::new` | 31 (31 to 31) | 62 (54 to 177) | 21 (21 to 22) | 34 (34 to 34) |
| plain drop | 127 (127 to 135) | 3,031 (252 to 3,031) | 21 (21 to 25) | 34 (34 to 34) |

When the caller also sleeps before the drop, its own core is at a low
clock. Then a charon drop takes 3,046 ns at p50 (2,917 to 3,213) and
6,850 ns at p90 (6,850 to 7,475). A plain drop takes 512 ns at p50 in the
same regime.

In a loop with no timer around each drop (table A2), one plain drop takes
11.4 ns (10.4 to 13.4) and one charon drop takes 124.5 ns (119.0 to
139.8). In that loop, the caller sends values faster than the drop thread
drops them, so 43% of the charon values (41% to 47%) drop in place
because the queue is full.

### Large payloads

| payload | plain drop | charon, time on the calling thread | charon, drop time on the drop thread |
|---|---:|---:|---:|
| `Vec<Vec<u64>>`, 200,000 vectors of 4 | 2.54 ms (2.53 to 2.54) | 4.2 µs (3.8 to 4.2) | 2.54 ms (2.53 to 2.54) |
| `HashMap<u64, String>`, 200,000 entries | 2.21 ms (2.21 to 2.56) | 4.0 µs (4.0 to 4.6) | 2.32 ms (2.26 to 2.73) |

### Interference

While the drop thread drops one large payload, a thread that allocates
and frees at full speed (section C) is slower by -0.1% to +1.5% (the
median of each row in run 4; -0.1% to +2.3% in runs 1, 3 and 4). The
total time of that thread grows by 0.09 to 0.30 ms in run 4. The drop
thread works for about 2.5 ms in that time.

Run 5 shows a second state of the machine. In it, the drop of the vectors
takes 2.83 ms instead of 2.65 ms, and the hot thread is 3.9% to 4.5%
slower for the vectors (0.5% to 1.0% for the map). Thus the slowdown is 0%
to 5%, and it changes from run to run.

One row is different in each run: for the map and `n = 2`, the run alone
is slower, and the "slowdown" is -6.7% (-7.7% to -6.4%).

A thread that allocates and keeps its blocks (section D) is usually also
-0.1% to +3.8% slower. These runs are from 2026-12-03, on battery power.
But in 6 of 9 runs of one build, the row with blocks of 32 bytes in both
threads is much slower. With `MallocNanoZone=0`, the hot thread needs 2.2
to 2.4 times the time of the run alone (+119% to +136%), and the drop
thread needs 1.8 to 2.0 times the time of the drop in place. In the
default environment, the hot thread is 18% to 22% slower, and the drop
is 15% to 20% slower. Another build with the same machine code did not
show this in 20 runs. The cause is not known.

## Setup

| item | value |
|---|---|
| date | 2026-11-29 |
| machine | MacBook Pro, Apple M1 Pro: 8 performance cores in two clusters, 2 efficiency cores, 32 GB |
| operating system | macOS 26.7.3 (25G342), on AC power |
| toolchain | rustc 1.100.0 (0ef1bc386 2026-11-09), LLVM 23.1.5 |
| profile | `release` with the default settings: `opt-level = 3`, 16 codegen units, no LTO |
| crates | charon 0.1.0 (this repository), defer-drop 1.3.0, basedrop 0.1.3 |
| environment | `MallocNanoZone=0` (from the shell of the user). [Checks](#checks) gives a run without it. |
| load | The desktop ran as usual: a browser and the window server used about 0.5 of one core. No other benchmark ran. The load average was 2.7 to 3.1 in runs 1 and 4. Run 3 started at a load average of 11, which came from run 2 and fell to 4 at the end of run 3. |

The quality-of-service class of the main thread is 0x21 (user
interactive). The class of a new thread and of the drop thread is 0x15
(default).

There are 5 runs of `all`. Run 2 is not in this file: another process
used many cores during it (load average 12). In run 5, system services
(the Spotlight index and others) used 2 to 3 cores during section A, so
this file uses only its section C.

Section D and a second run of section C are from 2026-12-03, on battery
power. [State of the machine](#state-of-the-machine) gives the state for
them.

## Timer

The timer reads the virtual counter of the ARM generic timer
(`cntvct_el0`). On this machine it ticks at 24 MHz, so one tick is
41.667 ns. That is too long for a drop of 20 ns. Thus the timer starts
each operation at a tick edge. After the operation, it counts the counter
reads until the next edge. One read costs about 10 to 14 ns at full clock.
The timer measures that cost before each operation, and it subtracts the
part of the last tick that the operation did not use. Thus the resolution
is about one counter read, 10 ns.

The timer check times a loop of `n` dependent additions. One addition
takes one cycle, about 0.32 ns at 3.2 GHz. Below about 10 ns, the timer
shows less than the real time.

| n | 0 | 16 | 32 | 64 | 128 | 256 | 1024 |
|---|---:|---:|---:|---:|---:|---:|---:|
| median ns | 0.0 | 2.5 | 10.4 | 20.8 | 41.7 | 93.8 | 326.0 |

On other architectures, the program uses `Instant`. Then one sample is
only as precise as `Instant`, and table A2 gives the precise numbers.

## Method

### A. Fixed cost of one drop

The payload is a `Vec<u8>` with one allocation, so the drop itself is
very small. Each row times 20,000 drops, one at a time, after 1,000 drops
of warm-up. The time is the time on the calling thread only.

The variants:

- **plain drop**: `drop(vec)` on the calling thread.
- **`Box::new` only**: the first step of a charon drop. The box is freed
  after the timer stops.
- **charon `BackgroundDrop`**: the drop of `BackgroundDrop<Vec<u8>>`.
- **defer-drop `DeferDrop`**: the drop of `DeferDrop<Vec<u8>>`. Its
  background thread reads an unbounded `crossbeam-channel` queue.
- **basedrop `Owned`**: the drop of `Owned<Vec<u8>>`, and in another row
  `Owned::new` (the construction). `Owned::new` puts the value in a node
  and allocates that node. The drop only links the node into a lock-free
  queue with one atomic swap. It never wakes a thread. basedrop has no
  thread of its own: the benchmark starts a collector thread that
  collects and then sleeps 1 ms, in a loop.
- **`thread::spawn` per drop**: a new thread for each drop.

The regimes:

- **pause 1 ms, caller sleeps**: the caller sleeps 0.75 to 1.25 ms (at
  random) before each drop. The drop thread sleeps when the drop comes.
  The core of the caller also goes to a low clock, so each variant is
  slower, the plain drop too.
- **pause 1 ms, caller spins**: the caller spins 0.75 to 1.25 ms before
  each drop. The drop thread sleeps when the drop comes, but the core of
  the caller stays at full clock. This regime shows the cost of the wake.
- **back to back**: the drops follow each other with no pause. Only the
  timer runs between them (about 0.2 µs). The drop thread is mostly awake.

Table A2 times 20,000 drops in a loop with no timer between them, and
gives the mean time of one drop. It repeats this 11 times.

### B. Large payloads

Two payloads, each with 200,000 allocations:

- `Vec<Vec<u64>>`: 200,000 vectors of 4 `u64` values.
- `HashMap<u64, String>`: 200,000 entries.

The section first checks that a drop on another thread is not slower. It
times the drop on the thread that built the payload and on a worker
thread, for each pair of threads. Then it times a charon drop: the time on
the calling thread, the time of the drop on the drop thread, and the time
from the return of the caller to the start of the drop. Each row has 25
runs, after 2 runs of warm-up.

### C. Interference

A drop on another thread does not remove the work. It moves the work to
the drop thread. This section measures how much that work slows a hot
thread.

The hot thread builds and drops 2,000,000 `Vec<u64>` of `n` elements, in
200 chunks of 10,000. It records the time at the end of each chunk. In a
run "with a charon drop", the hot thread sends one large payload (from
section B) to the drop thread just before it starts. In a run "alone", it
drops the same payload in place before it starts.

The window is the part of the hot run until the end of the background
drop: the chunks that end before the drop thread finishes. The slowdown
compares the time of these chunks with the time of the same chunks in the
run alone from the same round. Each row has 41 runs, after 2 rounds of
warm-up.

### D. Interference with a thread that keeps its blocks

In section C, the hot thread frees each vector right after it builds it.
Thus the allocator can give it the same block again and again, and the
hot thread seldom meets the drop thread in the allocator. A game does not
work like this. It builds a new world, keeps it, and frees the old world
later. In this section, the hot thread keeps each vector that it builds.
Thus each vector needs a new block while the drop thread frees the
blocks of the payload.

The hot thread builds 500,000 `Vec<u64>` of `n` elements, in 250 chunks
of 2,000, and keeps them. It records the time at the end of each chunk.
One vector of `n` elements is one block of `8n` bytes. The payloads are
the payloads of section B. The vectors have 200,000 blocks of 32 bytes.
The map has one table of about 8 MB and 200,000 strings. Each string asks
for a block of 12 bytes, and the allocator gives it a block of 16 bytes
(`malloc_size` in a test program). Thus:

| hot `n` | hot block | the same block size as |
|---:|---:|---|
| 8 | 64 bytes | no payload |
| 4 | 32 bytes | the vectors |
| 2 | 16 bytes | the strings of the map |

Each run does these steps:

1. It spins for 10 ms. This puts the core at its full clock. Without the
   spin, the run alone can start the hot work at a higher clock than the
   run with a charon drop, because it also drops the payload before the
   hot work.
2. It builds the payload.
3. It sends the payload to the drop thread (the run "with a charon drop
   in the background"), or it drops the payload in place and records the
   time of that drop (the run "alone").
4. It runs the hot work.
5. It waits for the drop thread. Then it drops the kept vectors in place.
   This step is not in the time. The list of the kept vectors keeps its
   capacity from run to run, so the hot work does not allocate it.

The window and the slowdown are as in section C. The table also compares
the time of the background drop with the time of the drop in place in the
run alone from the same round. Each row has 41 runs, after 2 rounds of
warm-up. The rows take turns in each round, in the sequence of the table.

## A. Fixed cost of one drop on the calling thread (run 4)

Nanoseconds, 20,000 samples per row. "read ns" is the median cost of one
counter read, which follows the clock of the core.

| variant | regime | p50 | p90 | p99 | p99.9 | max | mean | share >= 2 µs | read ns |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| timer floor (empty closure) | pause 1 ms, caller sleeps | 5 | 28 | 194 | 338 | 134021 | 26 | 0.0% | 20.8 |
| plain drop | pause 1 ms, caller sleeps | 512 | 1338 | 3968 | 73861 | 4060283 | 1358 | 6.7% | 20.8 |
| `Box::new` only (freed after timing) | pause 1 ms, caller sleeps | 688 | 1517 | 5963 | 98242 | 4895775 | 1554 | 8.1% | 18.5 |
| charon `BackgroundDrop` | pause 1 ms, caller sleeps | 3046 | 6850 | 54583 | 752242 | 5724655 | 8804 | 83.0% | 20.8 |
| defer-drop `DeferDrop` | pause 1 ms, caller sleeps | 3375 | 7500 | 41700 | 490042 | 7358296 | 7585 | 91.6% | 20.8 |
| basedrop `Owned` drop | pause 1 ms, caller sleeps | 77 | 183 | 1067 | 3375 | 168908 | 153 | 0.2% | 18.5 |
| basedrop `Owned::new` (construction) | pause 1 ms, caller sleeps | 104 | 278 | 1380 | 6146 | 101038 | 199 | 0.5% | 18.5 |
| `thread::spawn` per drop | pause 1 ms, caller sleeps | 39569 | 79546 | 396179 | 4225069 | 6660792 | 67329 | 100.0% | 20.8 |
| timer floor (empty closure) | pause 1 ms, caller spins | 22 | 34 | 167 | 3089 | 9302 | 44 | 0.5% | 10.4 |
| plain drop | pause 1 ms, caller spins | 127 | 3031 | 3194 | 5490 | 11201 | 610 | 16.6% | 10.4 |
| `Box::new` only (freed after timing) | pause 1 ms, caller spins | 42 | 414 | 1967 | 4883 | 26222 | 157 | 1.0% | 10.4 |
| charon `BackgroundDrop` | pause 1 ms, caller spins | 1076 | 4250 | 9187 | 12896 | 261675 | 2100 | 34.6% | 10.4 |
| defer-drop `DeferDrop` | pause 1 ms, caller spins | 1188 | 4812 | 9586 | 13314 | 56103 | 2351 | 41.3% | 10.4 |
| basedrop `Owned` drop | pause 1 ms, caller spins | 34 | 60 | 3312 | 3823 | 38437 | 128 | 2.2% | 10.4 |
| basedrop `Owned::new` (construction) | pause 1 ms, caller spins | 31 | 62 | 339 | 583 | 9048 | 50 | 0.0% | 10.4 |
| `thread::spawn` per drop | pause 1 ms, caller spins | 12451 | 16823 | 23708 | 45990 | 5947383 | 13455 | 100.0% | 10.4 |
| timer floor (empty closure) | back to back | 0 | 2 | 12 | 12 | 60 | -1 | 0.0% | 10.4 |
| plain drop | back to back | 21 | 34 | 34 | 135 | 169 | 26 | 0.0% | 10.4 |
| `Box::new` only (freed after timing) | back to back | 21 | 34 | 34 | 42 | 76 | 24 | 0.0% | 10.4 |
| charon `BackgroundDrop` | back to back | 62 | 562 | 758 | 2125 | 8135 | 181 | 0.1% | 10.4 |
| defer-drop `DeferDrop` | back to back | 153 | 187 | 417 | 685 | 6444 | 159 | 0.0% | 10.4 |
| basedrop `Owned` drop | back to back | 8 | 12 | 62 | 73 | 948 | 8 | 0.0% | 10.4 |
| basedrop `Owned::new` (construction) | back to back | 21 | 34 | 92 | 156 | 9010 | 26 | 0.0% | 10.4 |
| `thread::spawn` per drop | back to back | 12042 | 15179 | 20448 | 35925 | 56083 | 11982 | 100.0% | 10.4 |

### A2. Back to back, without a timer around each drop (run 4)

Mean nanoseconds per drop over 20,000 drops: the median, minimum and
maximum of 11 repeats.

| variant | median | min | max |
|---|---:|---:|---:|
| plain drop | 11.4 | 10.5 | 12.3 |
| `Box::new` only | 15.3 | 13.6 | 19.0 |
| charon `BackgroundDrop` | 124.5 | 94.8 | 281.2 |
| defer-drop `DeferDrop` | 146.4 | 94.2 | 492.1 |
| basedrop `Owned` drop | 7.3 | 6.6 | 50.4 |
| basedrop `Owned::new` (construction) | 15.7 | 15.3 | 22.7 |
| `thread::spawn` per drop | 12139.8 | 11880.9 | 12321.2 |

charon values that dropped in place because the queue was full: 222 of
21,000 in the timed back-to-back row, 93,755 of 220,000 in the batches.

## B. Large payloads (run 4)

25 runs for each row. The rows of one payload take turns in each run.

| payload | measure | median | p10 | p90 |
|---|---|---:|---:|---:|
| `Vec<Vec<u64>>`, 200k x 4 | build on the main thread (ms) | 2.606 | 2.562 | 2.750 |
| `Vec<Vec<u64>>`, 200k x 4 | built on main, plain drop on main (ms) | 2.542 | 2.457 | 2.626 |
| `Vec<Vec<u64>>`, 200k x 4 | built on main, dropped on worker (ms) | 2.534 | 2.451 | 2.568 |
| `Vec<Vec<u64>>`, 200k x 4 | built on worker, dropped on worker (ms) | 2.529 | 2.455 | 2.643 |
| `Vec<Vec<u64>>`, 200k x 4 | built on worker, dropped on main (ms) | 2.501 | 2.433 | 2.565 |
| `Vec<Vec<u64>>`, 200k x 4 | charon: time on the calling thread (µs) | 4.199 | 3.599 | 5.589 |
| `Vec<Vec<u64>>`, 200k x 4 | charon: drop time on the drop thread (ms) | 2.535 | 2.456 | 2.556 |
| `Vec<Vec<u64>>`, 200k x 4 | charon: from the return of the caller to the start of the drop (µs) | 5.125 | 3.583 | 8.833 |
| `HashMap<u64, String>`, 200k | build on the main thread (ms) | 9.652 | 8.790 | 12.282 |
| `HashMap<u64, String>`, 200k | built on main, plain drop on main (ms) | 2.205 | 2.131 | 2.856 |
| `HashMap<u64, String>`, 200k | built on main, dropped on worker (ms) | 2.248 | 2.140 | 2.805 |
| `HashMap<u64, String>`, 200k | built on worker, dropped on worker (ms) | 2.205 | 2.135 | 2.846 |
| `HashMap<u64, String>`, 200k | built on worker, dropped on main (ms) | 2.179 | 2.130 | 2.738 |
| `HashMap<u64, String>`, 200k | charon: time on the calling thread (µs) | 4.003 | 3.175 | 6.824 |
| `HashMap<u64, String>`, 200k | charon: drop time on the drop thread (ms) | 2.324 | 2.185 | 2.885 |
| `HashMap<u64, String>`, 200k | charon: from the return of the caller to the start of the drop (µs) | 4.542 | 3.833 | 5.167 |

## C. Interference with a hot thread (run 4)

The hot thread builds and drops 2,000,000 `Vec<u64>` of `n` elements. 41
runs for each row. A run with the background drop is compared with the run
alone from the same round.

| hot n | payload | hot thread | total ms, median | p10 | p90 | paired difference of total, ms | background drop, ms | hot time in the window, ms | same chunks alone, ms | slowdown in the window, median (p25 to p75) |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 65.08 | 64.92 | 65.31 | - | - | - | - | - |
| 8 | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 64.14 | 63.83 | 64.39 | - | - | - | - | - |
| 8 | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 65.31 | 64.97 | 65.59 | +0.14 | 2.66 | 2.47 | 2.47 | -0.0% (-0.2% to +0.3%) |
| 8 | `HashMap<u64, String>`, 200k | with a charon drop in the background | 64.26 | 64.01 | 64.80 | +0.09 | 2.52 | 2.36 | 2.34 | +0.2% (-1.6% to +1.6%) |
| 4 | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 67.57 | 67.32 | 67.93 | - | - | - | - | - |
| 4 | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 66.62 | 66.34 | 66.93 | - | - | - | - | - |
| 4 | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 67.89 | 67.64 | 68.07 | +0.28 | 2.66 | 2.57 | 2.57 | +0.1% (-0.1% to +0.5%) |
| 4 | `HashMap<u64, String>`, 200k | with a charon drop in the background | 66.83 | 66.47 | 67.00 | +0.21 | 2.45 | 2.38 | 2.38 | +1.5% (-0.2% to +3.0%) |
| 2 | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 60.57 | 60.36 | 61.04 | - | - | - | - | - |
| 2 | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 59.78 | 59.49 | 60.19 | - | - | - | - | - |
| 2 | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 60.83 | 60.64 | 61.15 | +0.30 | 2.65 | 2.63 | 2.63 | -0.1% (-1.1% to +0.6%) |
| 2 | `HashMap<u64, String>`, 200k | with a charon drop in the background | 59.69 | 59.43 | 59.99 | -0.07 | 2.71 | 2.60 | 2.87 | -6.7% (-9.1% to -2.1%) |

## D. Interference with a hot thread that keeps its blocks (2026-12-03)

### State of the machine

The machine, the operating system and the toolchain are as in
[Setup](#setup). The date is 2026-12-03, and the runs are from 19:15 to
19:53. The machine was on battery power in each run: the charge fell
from 81% to 72%. Low power mode was off. The display was on in some runs
and off in others. The 1-minute load average was 1.4 to 3.8 before and
after each run. At the start of each run, the timer check gave 323 to
354 ns for `work(1024)` (510 ns in one run). Thus the performance cores
ran at about 2.9 to 3.2 GHz at that time.

"Shell" is the environment of the user, with `MallocNanoZone=0`.
"Default" is the same environment without `MallocNanoZone`
(`env -u MallocNanoZone`), as in a new shell. The two environments took
turns. From 19:30 to 19:38, the Spotlight index used 2 to 3 cores (load
average up to 18). This section has no run from that time.

### Two builds

The runs used two builds of the same code:

- Build A is the code of the commit that adds section D.
- Build B is the code before `cargo fmt`: one statement in
  `interference.rs` is on three lines, not on one line. The two
  executable files differ only in the line numbers of 6 panic messages,
  in the UUID and in the code signature. The machine code is the same.
  The runs at 19:15 and 19:16 used an earlier build of this code, which
  is not kept.

The large slowdown below occurs only with build B, in 6 of its 9 runs.
Build A did not show it in 20 runs: the 14 runs below, and 6 more runs in
the shell environment (4 of them with one more environment variable of 1
to 41 bytes). The cause is not known.

### Build A

The median of each row: the lowest and the highest value of the runs.
"Hot work alone" is the full hot run (500,000 vectors) in the run alone.

| environment | hot `n` | payload | hot work alone, ms | drop in place, ms | background drop, ms | slowdown in the window |
|---|---:|---|---:|---:|---:|---:|
| shell, 8 runs | 8 | `Vec<Vec<u64>>`, 200k x 4 | 8.92 to 9.08 | 2.53 to 2.65 | 2.54 to 2.65 | -0.1% to +2.8% |
| shell, 8 runs | 8 | `HashMap<u64, String>`, 200k | 8.58 to 8.79 | 2.21 to 2.41 | 2.78 to 2.90 | +0.9% to +2.2% |
| shell, 8 runs | 4 | `Vec<Vec<u64>>`, 200k x 4 | 8.38 to 8.56 | 2.53 to 2.65 | 2.54 to 2.65 | +0.1% to +3.1% |
| shell, 8 runs | 4 | `HashMap<u64, String>`, 200k | 8.06 to 8.28 | 2.22 to 2.36 | 2.60 to 2.86 | +1.4% to +2.8% |
| shell, 8 runs | 2 | `Vec<Vec<u64>>`, 200k x 4 | 7.71 to 7.86 | 2.53 to 2.64 | 2.53 to 2.64 | -0.1% to +3.1% |
| shell, 8 runs | 2 | `HashMap<u64, String>`, 200k | 7.40 to 7.61 | 2.21 to 2.42 | 2.53 to 2.71 | +1.6% to +3.7% |
| default, 6 runs | 8 | `Vec<Vec<u64>>`, 200k x 4 | 6.81 to 7.02 | 2.57 to 2.65 | 2.56 to 2.66 | -0.0% to +0.9% |
| default, 6 runs | 8 | `HashMap<u64, String>`, 200k | 6.61 to 6.81 | 2.35 to 2.55 | 2.90 to 3.07 | +1.1% to +2.1% |
| default, 6 runs | 4 | `Vec<Vec<u64>>`, 200k x 4 | 6.22 to 6.39 | 2.56 to 2.65 | 2.55 to 2.65 | +0.1% to +0.9% |
| default, 6 runs | 4 | `HashMap<u64, String>`, 200k | 6.05 to 6.22 | 2.35 to 2.53 | 2.75 to 3.01 | +1.3% to +2.7% |
| default, 6 runs | 2 | `Vec<Vec<u64>>`, 200k x 4 | 5.45 to 5.69 | 2.57 to 2.65 | 2.56 to 2.65 | -0.1% to +1.6% |
| default, 6 runs | 2 | `HashMap<u64, String>`, 200k | 5.33 to 5.43 | 2.35 to 2.63 | 2.68 to 3.00 | +0.7% to +3.8% |

### Build B: the row with blocks of 32 bytes

The row with `n = 4` and the vectors, in each run of build B. The last
column gives the slowdown of the other 5 rows of the same run.

| start | environment | slowdown in the window, median (p25 to p75) | hot time in the window, ms | same chunks alone, ms | drop in place, ms | background drop, ms | paired difference of total, ms | other rows |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 19:15 | shell | +136.1% (+115.9% to +217.5%) | 4.95 | 2.07 | 2.54 | 4.98 | +2.78 | +0.8% to +2.3% |
| 19:16 | default | +22.3% (+19.0% to +26.4%) | 2.94 | 2.45 | 2.46 | 2.93 | +0.57 | +2.6% to +3.4% |
| 19:44 | shell | +119.1% (+115.2% to +125.0%) | 4.57 | 2.08 | 2.55 | 4.57 | +2.47 | +0.1% to +2.2% |
| 19:45 | shell | +125.5% (+120.0% to +128.5%) | 4.51 | 2.04 | 2.54 | 4.53 | +2.50 | +0.2% to +2.1% |
| 19:47 | shell | +125.6% (+118.1% to +131.3%) | 4.68 | 2.07 | 2.65 | 4.72 | +2.51 | +0.2% to +2.6% |
| 19:48 | shell | +3.0% (+0.5% to +4.6%) | 2.64 | 2.55 | 2.65 | 2.65 | +0.13 | +1.3% to +2.8% |
| 19:52 | default | +18.5% (+17.4% to +20.2%) | 3.05 | 2.58 | 2.65 | 3.06 | +0.54 | +0.0% to +2.2% |
| 19:52 | shell | +0.1% (-1.1% to +1.6%) | 2.56 | 2.56 | 2.54 | 2.57 | +0.06 | +0.2% to +2.0% |
| 19:53 | default | +1.0% (-0.1% to +2.9%) | 2.59 | 2.56 | 2.59 | 2.58 | +0.02 | +0.8% to +2.4% |

The full report of the run at 19:44 (build B, shell). 41 runs for each
row:

| hot n | hot block | payload | hot thread | total ms, median | p10 | p90 | paired difference of total, ms | drop of the payload, ms | drop on the drop thread against in place, median (p25 to p75) | hot time in the window, ms | same chunks alone, ms | slowdown in the window, median (p25 to p75) | drop ends after the hot work |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 64 B | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 8.99 | 8.91 | 9.39 | - | 2.55 | - | - | - | - | - |
| 8 | 64 B | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 8.67 | 8.62 | 9.24 | - | 2.25 | - | - | - | - | - |
| 8 | 64 B | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 9.07 | 9.01 | 9.30 | +0.09 | 2.55 | +0.1% (-1.0% to +1.4%) | 2.55 | 2.53 | +1.2% (-0.0% to +1.4%) | 0 of 41 |
| 8 | 64 B | `HashMap<u64, String>`, 200k | with a charon drop in the background | 8.77 | 8.70 | 9.09 | +0.08 | 2.80 | +24.3% (+19.3% to +30.8%) | 2.80 | 2.75 | +1.6% (+0.3% to +2.6%) | 0 of 41 |
| 4 | 32 B | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 8.43 | 8.32 | 8.69 | - | 2.55 | - | - | - | - | - |
| 4 | 32 B | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 8.16 | 8.10 | 8.58 | - | 2.21 | - | - | - | - | - |
| 4 | 32 B | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 10.92 | 10.43 | 11.11 | +2.47 | 4.57 | +79.3% (+75.0% to +83.7%) | 4.57 | 2.08 | +119.1% (+115.2% to +125.0%) | 0 of 41 |
| 4 | 32 B | `HashMap<u64, String>`, 200k | with a charon drop in the background | 8.24 | 8.17 | 8.58 | +0.08 | 2.73 | +20.8% (+16.5% to +24.3%) | 2.73 | 2.68 | +2.2% (+1.3% to +3.3%) | 0 of 41 |
| 2 | 16 B | `Vec<Vec<u64>>`, 200k x 4 | alone (payload dropped in place before) | 7.72 | 7.66 | 7.87 | - | 2.54 | - | - | - | - | - |
| 2 | 16 B | `HashMap<u64, String>`, 200k | alone (payload dropped in place before) | 7.46 | 7.39 | 7.67 | - | 2.25 | - | - | - | - | - |
| 2 | 16 B | `Vec<Vec<u64>>`, 200k x 4 | with a charon drop in the background | 7.82 | 7.74 | 7.93 | +0.09 | 2.55 | +0.3% (-0.1% to +2.3%) | 2.55 | 2.54 | +0.1% (-0.2% to +1.0%) | 0 of 41 |
| 2 | 16 B | `HashMap<u64, String>`, 200k | with a charon drop in the background | 7.57 | 7.47 | 7.83 | +0.09 | 2.59 | +15.3% (+13.1% to +21.8%) | 2.59 | 2.56 | +1.5% (+0.4% to +2.7%) | 0 of 41 |

### What the runs show

- In most runs, the hot thread that keeps its blocks is -0.1% to +3.8%
  slower in the window, in each row. This is the same range as in
  section C.
- In 6 of 9 runs of build B, one row is much slower: the row in which
  the hot thread and the payload use blocks of 32 bytes. In the shell
  environment, the hot thread needs 2.2 to 2.4 times the time of the run
  alone for the same chunks (+119% to +136%). The drop thread needs 1.8
  to 2.0 times the time of the drop in place (+77% to +96%). Thus both
  threads are slower. The full hot run takes 2.5 to 2.8 ms longer, for
  8.4 ms of work alone. In the default environment, the hot thread is
  18% to 22% slower, and the drop is 15% to 20% slower.
- In the same runs, the other 5 rows stay at +0.0% to +3.4%. These rows
  have blocks of a different size, or blocks of 16 bytes with the map.
  The strings of the map also have blocks of 16 bytes. Thus the same
  block size is necessary for the large slowdown in these runs, but it
  is not sufficient.
- In each run, the drop of the map takes 11% to 27% more time on the
  drop thread than in place, also when the hot thread is not slower. The
  drop of the vectors takes -2% to +3% more time. In section B, without
  a hot thread, the drop of the map takes 5% more time on the drop
  thread (2.32 ms against 2.21 ms).
- The hot work needs about 25% less time in the default environment
  than in the shell environment (6.2 to 6.4 ms against 8.4 to 8.6 ms for
  `n = 4`).

Diagnostic copies of this section, which are not in this repository,
gave the results below. They come from other builds, and the build
changes the result. Thus they are only a guide:

- One copy also recorded the core of each thread in each round (from
  `TPIDR_EL0`). In one run, both threads were on the same cluster of
  performance cores in each round. The row with 32-byte blocks was
  +110% at the median, and the other rows were +0.6% to +3.1%. In a run
  under the load of the Spotlight index, both threads were also on the
  same cluster in each round, and that row was +2.0%. In a run with 3
  more threads that only spin, the two threads were mostly on different
  clusters. Then that row was +3% to +16%, but +390% to +470% in 3 of
  the first 4 rounds. In the 6 rounds with both threads on the same
  cluster, it was +120% to +134%.
- A payload of 200,000 vectors of 2 `u64` values (blocks of 16 bytes,
  freed in the sequence of the build) did not slow down the hot thread
  with `n = 2` (-0.6% to +1.3%, 3 runs). Two payloads with 200,000
  blocks of 32 bytes, freed in a random sequence (a
  `HashMap<u64, Vec<u64>>` and a shuffled `Vec<Vec<u64>>`), did not slow
  down the hot thread with `n = 4` (+0.6% to +2.0%, 3 runs each). These
  runs did not have the row with the vectors and `n = 4`. Thus they do
  not show if the process was in the state with the large slowdown.
- With only the rows of `n = 4`, that row was +4.6%. With the rows of
  `n = 8` and `n = 4`, it was +96%. With all rows, it was +206%. Each is
  one run, so this does not show that the rows before are the cause.

## Checks

### Repeatability

The same numbers in runs 1, 3 and 4.

| measure | run 1 | run 3 | run 4 |
|---|---:|---:|---:|
| charon, asleep, p50 / p90 (ns) | 1,025 / 4,229 | 1,167 / 4,354 | 1,076 / 4,250 |
| charon, awake, p50 / p90 (ns) | 62 / 573 | 62 / 592 | 62 / 562 |
| charon, caller sleeps, p50 / p90 (ns) | 2,917 / 6,925 | 3,213 / 7,475 | 3,046 / 6,850 |
| defer-drop, asleep, p50 / p90 (ns) | 1,062 / 4,284 | 1,331 / 4,743 | 1,188 / 4,812 |
| defer-drop, awake, p50 / p90 (ns) | 156 / 179 | 552 / 677 | 153 / 187 |
| basedrop drop, asleep, p50 / p90 (ns) | 34 / 48 | 36 / 187 | 34 / 60 |
| basedrop drop, awake, p50 / p90 (ns) | 10 / 12 | 10 / 12 | 8 / 12 |
| A2: plain drop / charon (ns) | 13.4 / 139.8 | 10.4 / 119.0 | 11.4 / 124.5 |
| A2: charon values that dropped in place | 89,213 of 220,000 | 104,124 of 220,000 | 93,755 of 220,000 |
| B: plain drop, vectors / map (ms) | 2.537 / 2.213 | 2.532 / 2.560 | 2.542 / 2.205 |
| B: charon, calling thread, vectors / map (µs) | 3.778 / 4.607 | 3.857 / 4.236 | 4.199 / 4.003 |
| B: charon, drop thread, vectors / map (ms) | 2.537 / 2.264 | 2.534 / 2.726 | 2.535 / 2.324 |
| C: slowdown in the window, lowest / highest row, without the map at `n = 2` | -0.1% / +0.7% | +0.0% / +2.3% | -0.1% / +1.5% |
| C: map at `n = 2` | -7.2% | -6.4% | -6.7% |
| C: paired difference of total, lowest / highest row (ms) | -0.03 / +0.21 | -0.13 / +0.35 | -0.07 / +0.30 |
| C: background drop of the vectors (ms) | 2.65 | 2.65 | 2.66 |

Section C of run 5:

| measure | vectors | map |
|---|---:|---:|
| background drop (ms) | 2.82 to 2.83 | 2.33 to 2.50 |
| slowdown in the window, `n = 8` / `n = 4` / `n = 2` | +4.1% / +4.5% / +3.9% | +0.5% / +1.0% / -7.7% |
| paired difference of total, `n = 8` / `n = 4` / `n = 2` (ms) | +0.24 / +0.39 / +0.28 | +0.17 / +0.10 / +0.03 |

### Without `MallocNanoZone=0`

One run of section A without `MallocNanoZone=0`, so with the default
allocator of macOS for small values. The ranges stay the same.

| measure | value |
|---|---:|
| charon, asleep, p50 / p90 (ns) | 997 / 4,174 |
| charon, awake, p50 / p90 (ns) | 49 / 518 |
| defer-drop, asleep, p50 / p90 (ns) | 1,020 / 4,206 |
| defer-drop, awake, p50 / p90 (ns) | 133 / 174 |
| basedrop drop, asleep, p50 / p90 (ns) | 32 / 42 |
| A2: plain drop / `Box::new` only / charon / defer-drop (ns) | 13.8 / 8.9 / 81.1 / 28.0 |

### One codegen unit

One run of section C with `codegen-units = 1`. The hot thread is about
15% faster (49.9 ms instead of 58.6 ms for `n = 8` and the vectors). The
slowdown in the window stays in the same range: -0.0% to +2.6% for each
row, and +1.4% for the map at `n = 2`.

### Section C on 2026-12-03

One run of section C in each environment, with build A, in the state of
the machine in [section D](#state-of-the-machine). Build A and build B
have the same section C. The shell run started at 19:53, the default run
at 19:54. The load average was 2.2 to 3.1.

| measure | shell | default |
|---|---:|---:|
| hot thread alone, `n = 8` and the vectors (ms) | 64.79 | 48.00 |
| slowdown in the window, `n = 8`: vectors / map | -10.6% / -10.1% | +1.9% / +2.1% |
| slowdown in the window, `n = 4`: vectors / map | -0.2% / +1.1% | +1.6% / +2.3% |
| slowdown in the window, `n = 2`: vectors / map | +0.8% / +2.4% | +1.8% / +5.2% |
| paired difference of total, lowest / highest row (ms) | -0.16 / +0.31 | +0.14 / +0.42 |
| background drop, vectors / map (ms) | 2.66 to 2.67 / 2.40 to 2.41 | 2.66 to 2.73 / 2.44 to 2.54 |

The hot thread of section C needs 26% less time in the default
environment. In the shell environment, both rows of `n = 8` are at -10%:
the run alone is slower in the window, as for the map at `n = 2` in runs
1, 3, 4 and 5. The other rows are at -0.2% to +5.2%.

At 20:01, one more run in the shell environment used section C of the
commit before section D. It gave -8.3% to +6.2% for the rows, and the
background drop of the vectors took 2.87 ms. The load average was 1.6 to
1.9, on battery power. Thus on this day, a row of section C can be up to
10% from zero in each direction.

## Conclusions

- A charon drop costs the caller about 1 µs at p50 and 4 µs at p90 when
  the drop thread sleeps. Most of this is the wake of the drop thread.
  When the drop thread is awake, the drop costs 62 ns at p50 and about
  0.6 µs at p90.
- defer-drop costs the same when its thread sleeps. Both crates wake a
  thread that sleeps, so they pay the same wake.
- basedrop costs the caller 8 to 36 ns at p50, because its drop never
  wakes a thread. The cost moves to the construction, which allocates the
  node, and to the collector, which must run on a schedule of its own.
- A thread per drop costs 10 to 40 µs. Do not use it.
- A drop on another thread is only useful for a value whose drop takes
  longer than a few microseconds. A plain drop of one allocation takes 10
  to 14 ns.
- For a payload with 200,000 allocations, a plain drop takes 2.2 to
  2.6 ms. With charon, the caller spends about 4 µs, and the drop thread
  needs about the same time as a plain drop: the same for the vectors,
  and 2% to 7% more for the map.
- In a loop that drops small `BackgroundDrop` values with no pause, the
  caller is faster than the drop thread. Then the queue becomes full, and
  about 41% to 47% of the values drop in place. This is the designed
  limit of the queue.
- While the drop thread frees a large payload, a thread that allocates
  and frees at full speed is 0% to 5% slower in the median of a row
  (section C). The value changes from run to run: it is at most 2.6% in
  runs 1, 3 and 4 and in the run with one codegen unit, and at most 4.5%
  in run 5. The total time of the hot thread grows by up to 0.39 ms, for
  2.3 to 2.8 ms of work on the drop thread. A thread that allocates and
  keeps its blocks is usually -0.1% to +3.8% slower (section D).
- But a thread that allocates blocks of the same size as the blocks that
  the drop thread frees can be much slower. In 6 of 9 runs of one build
  of section D, the hot thread with blocks of 32 bytes needs 2.2 to 2.4
  times the time with `MallocNanoZone=0`, and 1.2 times the time in the
  default environment. The drop thread is then also slower: 1.8 to 2.0
  times, and 1.15 to 1.2 times. Another build with the same machine code
  did not show this in 20 runs, and the cause is not known. In section D,
  only a row with the same block size shows it, but not each such row:
  the row with blocks of 16 bytes in both threads stays at 0% to 4%. The
  `frames` example has blocks of 16 bytes in both threads, and it shows
  the same effect when the drop thread is late. Then a frame needs 2.2 to
  2.5 times the CPU time of a frame that drops the old world in place
  with `MallocNanoZone=0`, and 1.1 to 1.35 times in the default
  environment (see [The `frames` example](#the-frames-example)).
- In the regime "pause 1 ms, caller spins", a plain drop also has slow
  samples: 4% to 17% of them take about 3 µs. These samples come from the
  allocator or the operating system, not from the crates.

## The `frames` example

The README shows one output of the `frames` example. This section gives
each run of the example, and the measurements behind its design. Run it
with:

```sh
cargo run --release --example frames
```

The example plays 600 frames at 60 frames a second with a `World` field,
and then 600 frames with a `BackgroundDrop<World>` field. Each frame
builds a world of 100,000 ships from the old world and assigns it over
the old world. Then the game waits for the next refresh of the screen. A
late frame misses one refresh or more. The work time of a frame is the
time of the build and the assignment. The example prints the median and
the 99th percentile of the work time. The 99th percentile is the 6th
slowest frame of 600.

### Runs

The machine, the operating system and the toolchain are as in
[Setup](#setup). The date is 2026-12-03. "Shell" is the environment of
the user, with `MallocNanoZone=0`. "Default" is an environment without
`MallocNanoZone`, as in a new shell. The two environments took turns.
The machine was on battery power, and the display was off. The load
average was 0.8 to 1.3. In this state, the performance cores ran at
about 2.4 GHz.

Milliseconds:

| run | environment | `World` median | `World` p99 | `BackgroundDrop<World>` median | `BackgroundDrop<World>` p99 |
|---:|---|---:|---:|---:|---:|
| 1 | shell | 6.56 | 7.31 | 3.79 | 4.24 |
| 1 | default | 5.94 | 6.76 | 3.02 | 3.43 |
| 2 | shell | 6.51 | 7.49 | 3.80 | 4.46 |
| 2 | default | 5.94 | 6.78 | 3.02 | 3.50 |
| 3 | shell | 6.56 | 7.49 | 3.78 | 4.22 |
| 3 | default | 5.91 | 6.76 | 3.05 | 3.49 |
| 4 | shell | 6.58 | 7.42 | 3.81 | 4.26 |
| 4 | default | 5.96 | 6.77 | 3.04 | 3.46 |
| 5 | shell | 6.49 | 7.43 | 3.81 | 4.54 |
| 5 | default | 5.95 | 7.32 | 3.03 | 3.42 |
| 6 | shell | 6.40 | 7.67 | 3.78 | 4.25 |
| 6 | default | 5.96 | 7.07 | 3.04 | 3.46 |

The README shows run 4 in the default environment.

Some minutes before, the performance cores ran at full clock, and the
load average was 1.6 to 3.5. Then a copy of the example ran 6 times in
each environment. It had the same game loop, and it also printed the
slowest frame. Milliseconds, lowest to highest of the 6 runs:

| environment | `World` median | `World` p99 | `World` slowest | `BackgroundDrop<World>` median | `BackgroundDrop<World>` p99 | `BackgroundDrop<World>` slowest |
|---|---:|---:|---:|---:|---:|---:|
| shell | 4.68 to 4.71 | 4.94 to 5.44 | 5.38 to 14.96 | 2.90 to 2.93 | 3.10 to 3.53 | 3.40 to 16.83 |
| default | 3.73 to 3.74 | 3.93 to 4.66 | 4.15 to 16.15 | 1.90 to 1.91 | 2.01 to 2.06 | 2.13 to 2.35 |

In 2 of the 6 shell runs, the slowest frame of `BackgroundDrop<World>`
(12.76 and 16.83 ms) was slower than the slowest frame of `World` (8.41
and 5.45 ms). In each run, the median and the 99th percentile of
`BackgroundDrop<World>` were lower than those of `World`.

### Measurements behind the design

A diagnostic copy of the example, which is not in this repository,
recorded for each frame: the CPU time of the game thread, the part of it
on the performance cores (from `proc_pid_rusage`), the page faults, and
the start and the end of each drop on the drop thread. Each run had
1,200 frames. The quiet runs had a load average of 1.4 to 1.8, with the
performance cores at full clock and the shell environment.

- The slowest frame of a run comes from the system. In 5 of 8 quiet
  runs, the slowest frame is a frame that macOS ran on an efficiency
  core, for all or a part of the frame: 12.1 to 16.2 ms with `World` (3
  runs), and 8.1 and 9.8 ms with `BackgroundDrop<World>` (2 runs). The
  medians are 4.7 and 2.9 ms. Such a frame occurs 0 to 3 times in 1,200
  frames, in either run. In the other 3 runs, the slowest frame is at
  most 1.25 times the median. Thus in a short run, this frame can hit
  one field and miss the other. For this reason, the example prints the
  99th percentile of 600 frames, and not the slowest frame.
- When the drop thread is done before the next frame starts, the next
  build is not slower: it takes 2.92 ms at the median in both runs. In
  the default environment (load average 4 to 6), it takes 1.93 ms with
  `World` and 1.94 ms with `BackgroundDrop<World>`. In the quiet runs, no
  frame after the warm-up has more than 1 page fault, in both runs.
- In the quiet runs, the drop thread starts 0.04 ms after the send at the
  median, and at most 0.2 ms after it. It needs about 1.8 ms for one
  world. Thus it is done long before the next frame starts.
- When the drop thread is not done, the two threads use the allocator at
  the same time, and both are slower. With no wait between frames (load
  average 5 to 9, 3 runs of 600 frames), the game thread needs 6.7 to
  7.4 ms of CPU time for a frame with `BackgroundDrop<World>` in the
  shell environment. It needs 3.0 ms when the old world drops after the
  frame on the same thread, and 4.7 to 5.0 ms with `World`. The drop on
  the drop thread takes 5.3 to 5.7 ms instead of 1.8 ms. In the default
  environment, the frame needs 2.2 to 2.7 ms instead of 2.0 ms, and
  3.9 to 4.0 ms with `World`.
- An earlier version of the example did not skip a missed refresh. After a
  late frame, it ran the next frames back to back until it was on time
  again, so the drop thread was not done when the next frame started.
  Under load (load average 8 to 14), one stall of 168 ms gave 16 such
  frames, of 4.9 to 8.7 ms each, against a median of 3.2 ms. A game that
  waits for the screen does not run frames back to back. Thus the example
  now skips the refreshes that it missed.
- Under the same load, the drop thread sometimes started late: up to
  88 ms after the send. Then it dropped the old world during the next
  frame, as above.
- The state of the machine changes each number. In the 12 runs of the
  example above, the performance cores ran at 2.43 GHz. In the quiet
  runs, some minutes before, they ran at 3.15 GHz. Both times, the
  machine was on battery power and the display was off. The cause of the
  change is not known. Each median of the example was 1.3 to 1.6 times
  higher at the low clock. The number of cycles for one build did not
  change: 9.1 to 9.2 million.
