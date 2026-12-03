//! Times the drop of a large map: a usual drop, the drop of a
//! `BackgroundDrop`, and the wait for the drop thread.
//!
//! Run it with `cargo run --release --example stopwatch`.

use std::collections::HashMap;
use std::time::Instant;

use charon::BackgroundDrop;

/// The number of books in the catalog. Each book owns one `String`.
const BOOKS: u64 = 1_000_000;

/// Builds the catalog of a large library.
fn catalog() -> HashMap<u64, String> {
    (0..BOOKS)
        .map(|number| (number, format!("Book number {number}")))
        .collect()
}

fn main() {
    let usual = catalog();
    let background = BackgroundDrop::new(catalog());

    // The first drop of a `BackgroundDrop` starts the drop thread. Start it
    // now, so that the times below do not include the start.
    drop(BackgroundDrop::new(String::from("the first passenger")));
    charon::flush();

    let start = Instant::now();
    drop(usual);
    let usual_time = start.elapsed();

    let start = Instant::now();
    drop(background);
    let background_time = start.elapsed();

    // `flush` waits until the drop thread drops the catalog.
    let start = Instant::now();
    charon::flush();
    let flush_time = start.elapsed();

    println!("A catalog of {BOOKS} books:");
    println!("  usual drop      {usual_time:>9.2?}  your thread frees each book");
    println!("  background drop {background_time:>9.2?}  your thread pays the fee and goes on");
    println!(
        "  flush           {flush_time:>9.2?}  you wait while the drop thread frees each book"
    );
    println!("The fee was {background_time:.2?}. Charon did the rowing.");
}
