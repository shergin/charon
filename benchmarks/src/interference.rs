//! Section C: the effect of a background drop on a hot thread.
//!
//! The drop thread frees memory while the main thread allocates and frees
//! at full speed. Both use the same allocator. The section times the main
//! thread alone and with one large payload sent to the drop thread at its
//! start, and compares the part of the run that overlaps the background
//! drop.

use std::hint::black_box;
use std::thread;
use std::time::Duration;

use charon::BackgroundDrop;

use super::payload::{build, wait_record, Kind, Timed};
use super::statistics::{median, quantile};
use super::timer::{ticks, Timer};

/// The number of chunks in the work of the hot thread.
const CHUNKS: usize = 200;

/// The number of vectors that the hot thread builds in one chunk.
const CHUNK_ITERATIONS: u64 = 10_000;

/// The number of timed runs for each row. Two more rounds come first as a
/// warm-up.
const RUNS: usize = 41;

/// Builds and drops 2,000,000 vectors of `LENGTH` `u64` values. Writes the
/// end tick of each chunk of 10,000 vectors into `stamps`.
fn hot_work<const LENGTH: u64>(stamps: &mut [u64; CHUNKS]) -> u64 {
    let mut checksum = 0u64;
    for (chunk, stamp) in stamps.iter_mut().enumerate() {
        for i in 0..CHUNK_ITERATIONS {
            let n = chunk as u64 * CHUNK_ITERATIONS + i;
            let values: Vec<u64> = (1..=LENGTH).map(|k| n.wrapping_mul(k)).collect();
            let values = black_box(values);
            checksum = checksum.rotate_left(7)
                ^ values
                    .iter()
                    .fold(0u64, |sum, v| sum.wrapping_add(v ^ (v >> 3)));
        }
        *stamp = ticks();
    }
    checksum
}

struct HotRun {
    start: u64,
    stamps: [u64; CHUNKS],
    /// The start and end ticks of the background drop, if there is one.
    background: Option<(u64, u64)>,
}

impl HotRun {
    fn total(&self) -> u64 {
        self.stamps[CHUNKS - 1] - self.start
    }

    /// Returns the number of chunks that ended before `tick`.
    fn chunks_before(&self, tick: u64) -> usize {
        self.stamps
            .iter()
            .take_while(|stamp| **stamp <= tick)
            .count()
    }
}

fn hot_run(length: u64, kind: Kind, in_background: bool) -> HotRun {
    let payload = build(kind);
    let mut stamps = [0u64; CHUNKS];
    if in_background {
        drop(BackgroundDrop::new(Timed(Some(payload))));
    } else {
        drop(payload);
    }
    let start = ticks();
    let checksum = match length {
        2 => hot_work::<2>(&mut stamps),
        4 => hot_work::<4>(&mut stamps),
        8 => hot_work::<8>(&mut stamps),
        _ => unreachable!(),
    };
    black_box(checksum);
    let background = in_background.then(wait_record);
    HotRun {
        start,
        stamps,
        background,
    }
}

struct Config {
    length: u64,
    kind: Kind,
    in_background: bool,
}

pub fn run(timer: &Timer) {
    eprintln!("section C");
    let ms = |ticks: u64| timer.ticks_to_ns(ticks) / 1e6;
    let mut configs = Vec::new();
    for length in [8u64, 4, 2] {
        for in_background in [false, true] {
            for kind in Kind::ALL {
                configs.push(Config {
                    length,
                    kind,
                    in_background,
                });
            }
        }
    }
    let mut runs: Vec<Vec<HotRun>> = configs.iter().map(|_| Vec::new()).collect();
    for round in 0..RUNS + 2 {
        for (index, config) in configs.iter().enumerate() {
            let run = hot_run(config.length, config.kind, config.in_background);
            thread::sleep(Duration::from_millis(20));
            if round >= 2 {
                runs[index].push(run);
            }
        }
    }

    println!("## C. Interference with a hot thread");
    println!();
    println!(
        "The hot thread builds and drops 2,000,000 `Vec<u64>` of `n` elements. {RUNS} runs for each row. A run with the background drop is compared with the run alone from the same round. The window is the part of the hot run until the end of the background drop."
    );
    println!();
    println!(
        "| hot n | payload | hot thread | total ms, median | p10 | p90 | paired difference of total, ms | background drop, ms | hot time in the window, ms | same chunks alone, ms | slowdown in the window, median (p25 to p75) |"
    );
    println!("|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (index, config) in configs.iter().enumerate() {
        let totals: Vec<f64> = runs[index].iter().map(|run| ms(run.total())).collect();
        let mut columns = String::from("| - | - | - | - | - |");
        if config.in_background {
            // The alone run with the same `n` and payload comes two
            // configurations before.
            let alone = &runs[index - 2];
            let mut differences = Vec::new();
            let mut background = Vec::new();
            let mut window = Vec::new();
            let mut window_alone = Vec::new();
            let mut ratios = Vec::new();
            for (run, other) in runs[index].iter().zip(alone) {
                let (start, end) = run
                    .background
                    .expect("A run with a background drop records its drop");
                differences.push(ms(run.total()) - ms(other.total()));
                background.push(ms(end - start));
                let chunks = run.chunks_before(end).max(1);
                let with = ms(run.stamps[chunks - 1] - run.start);
                let without = ms(other.stamps[chunks - 1] - other.start);
                window.push(with);
                window_alone.push(without);
                ratios.push(with / without - 1.0);
            }
            columns = format!(
                "| {:+.2} | {:.2} | {:.2} | {:.2} | {:+.1}% ({:+.1}% to {:+.1}%) |",
                median(&differences),
                median(&background),
                median(&window),
                median(&window_alone),
                median(&ratios) * 100.0,
                quantile(&ratios, 0.25) * 100.0,
                quantile(&ratios, 0.75) * 100.0
            );
        }
        let hot = if config.in_background {
            "with a charon drop in the background"
        } else {
            "alone (payload dropped in place before)"
        };
        println!(
            "| {} | {} | {hot} | {:.2} | {:.2} | {:.2} {columns}",
            config.length,
            config.kind.name(),
            median(&totals),
            quantile(&totals, 0.1),
            quantile(&totals, 0.9)
        );
    }
    println!();
}
