//! Benchmarks of `charon` and of other ways to drop a value on another
//! thread.
//!
//! Run with `cargo run -p charon-benchmarks --release -- <section>`, where
//! the section is `a`, `b`, `c` or `all`. The program writes a Markdown
//! report to the standard output and its progress to the standard error.
//! `benchmarks/RESULTS.md` gives the method and the results.

mod fixed_cost;
mod interference;
mod large_payloads;
mod payload;
mod platform;
mod statistics;
mod timer;

use timer::Timer;

fn main() {
    let section = std::env::args().nth(1).unwrap_or_else(|| "all".to_owned());
    if !["a", "b", "c", "all"].contains(&section.as_str()) {
        eprintln!("Usage: charon-benchmarks [a|b|c|all]");
        std::process::exit(2);
    }
    // A spin of 300 ms first puts the core at its full clock for the
    // calibration.
    timer::spin_for(300_000);
    let timer = Timer::calibrate();
    print_header(&timer);
    if section == "a" || section == "all" {
        fixed_cost::run(&timer);
    }
    if section == "b" || section == "all" {
        large_payloads::run(&timer);
    }
    if section == "c" || section == "all" {
        interference::run(&timer);
    }
}

fn print_header(timer: &Timer) {
    println!("# charon benchmarks");
    println!();
    timer.measure(|| ());
    let read = timer
        .read_ns()
        .map_or_else(String::new, |ns| format!("; one counter read {ns:.2} ns"));
    println!(
        "Timer: {}, tick {:.3} ns{read}.",
        timer::NAME,
        timer.tick_ns
    );
    println!();
    if let Some(line) = timer::precision_check(timer) {
        println!("Timer check, {line}.");
        println!();
    }
    if let Some(line) = platform::qos_line() {
        println!("{line}.");
        println!();
    }
}
