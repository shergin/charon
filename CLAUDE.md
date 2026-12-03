# Working in this repository

`charon` drops slow values on another thread. The public API is one
type, `BackgroundDrop<T>`, and one function, `flush`. Keep it that way: a
new public item needs a case that the current API cannot express.

## Rules of the project

- The contract is the product: the drop of a `BackgroundDrop` does not
  wait for the drop thread, adds no panic, and keeps at most 64 values in
  the queue; when the value cannot go to the drop thread, it drops in
  place. A change that weakens one of these promises does not go in.
- No flavors, strategies, handles or settings. One global drop thread,
  started by the first drop of a `BackgroundDrop`, with a bounded
  `std::sync::mpsc` channel. The reasons and the measurements are in the
  README and in `benchmarks/RESULTS.md`.
- No dependencies except the optional `serde`. No `unsafe` except the two
  `ManuallyDrop::take` calls.
- A number in the README or the crate docs comes from
  `benchmarks/RESULTS.md`, with machine, toolchain and date. When a number
  moves, update every place that quotes it in the same change.

## Writing

- All public text (README, crate docs, comments, changelog) is in
  ASD-STE100 Simplified Technical English: short sentences with one idea
  each, active voice, present tense, simple common words, and the same
  word for the same thing every time. Function docs start with a verb in
  the third person: "Returns the value", not "Return the value".
- The words: "the drop thread" (the one thread that drops the values of
  `BackgroundDrop`s), "the queue" (the values that wait for the drop
  thread), "send to the drop thread", "drop in place" (drop on the thread
  that drops the `BackgroundDrop`). Do not use "defer" or "deferred" for
  this crate: in Rust, "defer" means a scope guard.
- Examples use everyday domains (ships, libraries, games, documents).

## Checks

Run what CI runs before a commit:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- `cargo test --all-features`
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features`
- `cargo check --target wasm32-unknown-unknown`
- `cargo bench -p charon-benchmarks --no-run`
