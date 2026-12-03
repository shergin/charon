//! Section A: the fixed cost of one drop on the calling thread.
//!
//! The payload is a `Vec<u8>` with one allocation. Thus the drop itself is
//! as small as a drop can be, and the table shows what each crate adds.

use std::cell::Cell;
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use basedrop::{Collector, Handle, Owned};
use charon::BackgroundDrop;
use defer_drop::DeferDrop;

use super::statistics::{median, quantile, Summary};
use super::timer::{spin_for, ticks, Timer};

/// The number of timed drops in one cell.
const SAMPLES: usize = 20_000;

/// The number of drops before the timed drops of one cell.
const WARMUP: usize = 1_000;

/// The number of repeats of one batch.
const BATCH_REPEATS: usize = 11;

#[derive(Clone, Copy, PartialEq)]
enum Regime {
    /// The caller sleeps for about 1 ms before each drop.
    PauseSleep,
    /// The caller spins for about 1 ms before each drop, so its core stays
    /// at full clock.
    PauseSpin,
    /// The drops follow each other with no pause.
    BackToBack,
}

impl Regime {
    fn name(self) -> &'static str {
        match self {
            Regime::PauseSleep => "pause 1 ms, caller sleeps",
            Regime::PauseSpin => "pause 1 ms, caller spins",
            Regime::BackToBack => "back to back",
        }
    }
}

fn payload() -> Vec<u8> {
    Vec::with_capacity(1)
}

thread_local! {
    /// Is `true` only on the thread that runs the benchmark.
    static ON_CALLER: Cell<bool> = const { Cell::new(false) };
}

/// The number of `Probe` values that dropped on the thread that runs the
/// benchmark.
static DROPS_IN_PLACE: AtomicUsize = AtomicUsize::new(0);

/// A payload that counts its drops on the thread that runs the benchmark.
struct Probe(#[allow(dead_code)] Vec<u8>);

impl Drop for Probe {
    fn drop(&mut self) {
        if ON_CALLER.get() {
            DROPS_IN_PLACE.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Times `dispose` once for each value from `make`, after the pause of
/// `regime`. Returns the samples and the median cost of one counter read.
fn sample<W, R>(
    timer: &Timer,
    regime: Regime,
    mut make: impl FnMut() -> W,
    mut dispose: impl FnMut(W) -> R,
) -> (Vec<f64>, Option<f64>) {
    let mut samples = Vec::with_capacity(SAMPLES);
    let mut reads = Vec::with_capacity(SAMPLES);
    if regime != Regime::PauseSleep {
        spin_for(50_000);
    }
    let mut random = 0x9e37_79b9_7f4a_7c15u64;
    for index in 0..WARMUP + SAMPLES {
        let value = black_box(make());
        // The pause is 0.75 to 1.25 ms at random. A fixed pause keeps the
        // same phase against the 1 ms polls of the `basedrop` collector.
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let pause = 750 + random % 501;
        match regime {
            Regime::PauseSleep => thread::sleep(Duration::from_micros(pause)),
            Regime::PauseSpin => spin_for(pause),
            Regime::BackToBack => {}
        }
        let (ns, result) = timer.measure(|| dispose(value));
        let read = timer.read_ns();
        drop(result);
        if index >= WARMUP {
            samples.push(ns);
            reads.extend(read);
        }
    }
    settle();
    let read = (!reads.is_empty()).then(|| median(&reads));
    (samples, read)
}

/// Returns the mean time per drop of `SAMPLES` drops that run back to
/// back, once for each of `BATCH_REPEATS` repeats.
fn batch<W, R>(
    timer: &Timer,
    mut make: impl FnMut() -> W,
    mut dispose: impl FnMut(W) -> R,
) -> Vec<f64> {
    let mut means = Vec::with_capacity(BATCH_REPEATS);
    for _ in 0..BATCH_REPEATS {
        let values: Vec<W> = (0..SAMPLES).map(|_| make()).collect();
        spin_for(30_000);
        let mut results: Vec<R> = Vec::with_capacity(SAMPLES);
        let start = ticks();
        for value in values {
            results.push(dispose(black_box(value)));
        }
        let end = ticks();
        drop(results);
        settle();
        means.push(timer.ticks_to_ns(end - start) / SAMPLES as f64);
    }
    means
}

/// Waits until the background threads finish the drops of the last cell.
fn settle() {
    charon::flush();
    thread::sleep(Duration::from_millis(100));
}

/// The `basedrop` collector thread: it collects, then sleeps 1 ms.
struct BasedropThread {
    handle: Handle,
    stop: &'static AtomicBool,
    thread: thread::JoinHandle<()>,
}

impl BasedropThread {
    fn start() -> Self {
        let mut collector = Collector::new();
        let handle = collector.handle();
        let stop: &'static AtomicBool = Box::leak(Box::new(AtomicBool::new(false)));
        let thread = thread::Builder::new()
            .name("basedrop".to_owned())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    collector.collect();
                    thread::sleep(Duration::from_millis(1));
                }
                collector.collect();
            })
            .expect("The collector thread starts");
        Self {
            handle,
            stop,
            thread,
        }
    }

    fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().expect("The collector thread ends");
    }
}

struct Row {
    name: &'static str,
    regime: Regime,
    read_ns: Option<f64>,
    samples: Vec<f64>,
}

pub fn run(timer: &Timer) {
    ON_CALLER.set(true);
    let collector = BasedropThread::start();
    let handle = &collector.handle;
    let mut rows: Vec<Row> = Vec::new();
    for regime in [Regime::PauseSleep, Regime::PauseSpin, Regime::BackToBack] {
        eprintln!("section A, {}", regime.name());
        macro_rules! cell {
            ($name:expr, $make:expr, $dispose:expr) => {{
                let (samples, read_ns) = sample(timer, regime, $make, $dispose);
                rows.push(Row {
                    name: $name,
                    regime,
                    read_ns,
                    samples,
                });
            }};
        }
        cell!("timer floor (empty closure)", || (), |()| ());
        cell!("plain drop", payload, drop);
        cell!("`Box::new` only (freed after timing)", payload, Box::new);
        cell!(
            "charon `BackgroundDrop`",
            || BackgroundDrop::new(payload()),
            drop
        );
        cell!("defer-drop `DeferDrop`", || DeferDrop::new(payload()), drop);
        let mut construction = Vec::with_capacity(WARMUP + SAMPLES);
        let (drops, read_ns) = sample(
            timer,
            regime,
            || {
                let value = payload();
                let (ns, owned) = timer.measure(|| Owned::new(handle, value));
                construction.push(ns);
                owned
            },
            drop,
        );
        rows.push(Row {
            name: "basedrop `Owned` drop",
            regime,
            read_ns,
            samples: drops,
        });
        rows.push(Row {
            name: "basedrop `Owned::new` (construction)",
            regime,
            read_ns,
            samples: construction.split_off(WARMUP),
        });
        cell!("`thread::spawn` per drop", payload, |value| {
            thread::spawn(move || drop(value));
        });
    }

    println!("## A. Fixed cost of one drop on the calling thread");
    println!();
    println!("Nanoseconds, {SAMPLES} samples per row.");
    println!();
    println!(
        "| variant | regime | p50 | p90 | p99 | p99.9 | max | mean | share >= 2 µs | read ns |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for row in &rows {
        let summary = Summary::of(&row.samples);
        let read = row
            .read_ns
            .map_or_else(|| "-".to_owned(), |ns| format!("{ns:.1}"));
        println!(
            "| {} | {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.1}% | {read} |",
            row.name,
            row.regime.name(),
            summary.p50,
            summary.p90,
            summary.p99,
            summary.p999,
            summary.max,
            summary.mean,
            summary.slow_share * 100.0
        );
    }
    println!();

    eprintln!("section A, batches");
    let before = DROPS_IN_PLACE.load(Ordering::Relaxed);
    sample(
        timer,
        Regime::BackToBack,
        || BackgroundDrop::new(Probe(payload())),
        drop,
    );
    let timed_in_place = DROPS_IN_PLACE.load(Ordering::Relaxed) - before;
    let before = DROPS_IN_PLACE.load(Ordering::Relaxed);
    batch(timer, || BackgroundDrop::new(Probe(payload())), drop);
    let batch_in_place = DROPS_IN_PLACE.load(Ordering::Relaxed) - before;

    let batches = [
        ("plain drop", batch(timer, payload, drop)),
        ("`Box::new` only", batch(timer, payload, Box::new)),
        (
            "charon `BackgroundDrop`",
            batch(timer, || BackgroundDrop::new(payload()), drop),
        ),
        (
            "defer-drop `DeferDrop`",
            batch(timer, || DeferDrop::new(payload()), drop),
        ),
        (
            "basedrop `Owned` drop",
            batch(timer, || Owned::new(handle, payload()), drop),
        ),
        (
            "basedrop `Owned::new` (construction)",
            batch(timer, payload, |value| Owned::new(handle, value)),
        ),
        (
            "`thread::spawn` per drop",
            batch(timer, payload, |value| {
                thread::spawn(move || drop(value));
            }),
        ),
    ];
    println!("### A2. Back to back, without a timer around each drop");
    println!();
    println!(
        "Mean nanoseconds per drop over {SAMPLES} drops; the median, minimum and maximum of {BATCH_REPEATS} repeats."
    );
    println!();
    println!("| variant | median | min | max |");
    println!("|---|---:|---:|---:|");
    for (name, means) in batches {
        println!(
            "| {name} | {:.1} | {:.1} | {:.1} |",
            median(&means),
            quantile(&means, 0.0),
            quantile(&means, 1.0)
        );
    }
    println!();
    println!(
        "charon values that dropped in place because the queue was full: {timed_in_place} of {} in the timed back-to-back row, {batch_in_place} of {} in the batches.",
        WARMUP + SAMPLES,
        BATCH_REPEATS * SAMPLES
    );
    println!();
    collector.stop();
}
