//! Section D: the effect of a background drop on a hot thread that keeps
//! the vectors that it builds.
//!
//! In section C, the hot thread frees each vector right after it builds
//! it, so the allocator can give it the same block again and again. Here
//! the hot thread keeps each vector, as a game keeps the world that it
//! builds in a frame. Thus each vector needs a new block, while the drop
//! thread frees the blocks of the payload. The blocks of the hot thread
//! have 16, 32 or 64 bytes. The blocks of the payloads have 32 bytes (the
//! vectors) and 16 bytes (the strings of the map), so the section shows
//! the effect of the same size and of a different size.

use std::hint::black_box;
use std::thread;
use std::time::Duration;

use charon::BackgroundDrop;

use super::interference::{percent_range, HotRun, Paired};
use super::payload::{build, wait_record, Kind, Timed};
use super::statistics::{median, quantile};
use super::timer::{spin_for, ticks, Timer};

/// The number of chunks in the work of the hot thread.
const CHUNKS: usize = 250;

/// The number of vectors that the hot thread builds in one chunk.
const CHUNK_ITERATIONS: u64 = 2_000;

/// The number of vectors that the hot thread builds and keeps in one run.
const BLOCKS: usize = CHUNKS * CHUNK_ITERATIONS as usize;

/// The number of timed runs for each row. Two more rounds come first as a
/// warm-up.
const RUNS: usize = 41;

/// The spin before each run, in microseconds. It puts the core at its full
/// clock before the build of the payload.
const SPIN_MICROS: u64 = 10_000;

/// Builds 500,000 vectors of `LENGTH` `u64` values and keeps them in
/// `kept`. Writes the end tick of each chunk of 2,000 vectors into
/// `stamps`.
fn hot_work<const LENGTH: u64>(kept: &mut Vec<Vec<u64>>, stamps: &mut [u64]) {
    for (chunk, stamp) in stamps.iter_mut().enumerate() {
        for i in 0..CHUNK_ITERATIONS {
            let n = chunk as u64 * CHUNK_ITERATIONS + i;
            kept.push((1..=LENGTH).map(|k| n.wrapping_mul(k)).collect());
        }
        *stamp = ticks();
    }
}

/// Runs the hot work once. `kept` has a capacity of `BLOCKS` and is empty.
/// It is empty again at the end.
fn hot_run(length: u64, kind: Kind, in_background: bool, kept: &mut Vec<Vec<u64>>) -> HotRun {
    // Without the spin, the core of the run alone can be at a higher clock
    // at the start of the hot work, because it also drops the payload.
    spin_for(SPIN_MICROS);
    let payload = build(kind);
    let mut stamps = vec![0u64; CHUNKS];
    let mut in_place = None;
    if in_background {
        drop(BackgroundDrop::new(Timed(Some(payload))));
    } else {
        let start = ticks();
        drop(payload);
        in_place = Some(ticks() - start);
    }
    let start = ticks();
    match length {
        2 => hot_work::<2>(kept, &mut stamps),
        4 => hot_work::<4>(kept, &mut stamps),
        8 => hot_work::<8>(kept, &mut stamps),
        _ => unreachable!(),
    }
    black_box(&mut *kept);
    let background = in_background.then(wait_record);
    // The kept vectors drop in place, after the timing and after the
    // background drop. The capacity stays for the next run.
    kept.clear();
    HotRun {
        start,
        stamps,
        background,
        in_place,
    }
}

struct Config {
    length: u64,
    kind: Kind,
    in_background: bool,
}

pub fn run(timer: &Timer) {
    eprintln!("section D");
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
    let mut kept = Vec::with_capacity(BLOCKS);
    let mut runs: Vec<Vec<HotRun>> = configs.iter().map(|_| Vec::new()).collect();
    for round in 0..RUNS + 2 {
        for (index, config) in configs.iter().enumerate() {
            let run = hot_run(config.length, config.kind, config.in_background, &mut kept);
            thread::sleep(Duration::from_millis(20));
            if round >= 2 {
                runs[index].push(run);
            }
        }
    }

    println!("## D. Interference with a hot thread that keeps its vectors");
    println!();
    println!(
        "The hot thread builds {BLOCKS} `Vec<u64>` of `n` elements and keeps them. One vector of `n` elements is one block of `8n` bytes. {RUNS} runs for each row. A run with the background drop is compared with the run alone from the same round. The window is the part of the hot run until the end of the background drop. The drop of the payload is in place in a run alone, and on the drop thread in a run with a background drop."
    );
    println!();
    println!(
        "| hot n | hot block | payload | hot thread | total ms, median | p10 | p90 | paired difference of total, ms | drop of the payload, ms | drop on the drop thread against in place, median (p25 to p75) | hot time in the window, ms | same chunks alone, ms | slowdown in the window, median (p25 to p75) | drop ends after the hot work |"
    );
    println!("|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (index, config) in configs.iter().enumerate() {
        let totals: Vec<f64> = runs[index].iter().map(|run| ms(run.total())).collect();
        let columns = if config.in_background {
            // The alone run with the same `n` and payload comes two
            // configurations before.
            let paired = Paired::compare(&runs[index], &runs[index - 2], ms);
            format!(
                "| {:+.2} | {:.2} | {} | {:.2} | {:.2} | {} | {} of {} |",
                median(&paired.differences),
                median(&paired.background),
                percent_range(&paired.drop_ratios),
                median(&paired.window),
                median(&paired.window_alone),
                percent_range(&paired.ratios),
                paired.drop_outlasts,
                paired.ratios.len()
            )
        } else {
            let in_place: Vec<f64> = runs[index]
                .iter()
                .map(|run| ms(run.in_place.expect("A run alone records the drop in place")))
                .collect();
            format!("| - | {:.2} | - | - | - | - | - |", median(&in_place))
        };
        let hot = if config.in_background {
            "with a charon drop in the background"
        } else {
            "alone (payload dropped in place before)"
        };
        println!(
            "| {} | {} B | {} | {hot} | {:.2} | {:.2} | {:.2} {columns}",
            config.length,
            config.length * 8,
            config.kind.name(),
            median(&totals),
            quantile(&totals, 0.1),
            quantile(&totals, 0.9)
        );
    }
    println!();
}
