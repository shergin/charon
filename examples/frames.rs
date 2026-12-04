//! Runs a game loop at 60 frames a second, and shows how the drop of the
//! old world changes the frame times.
//!
//! Each frame builds the next world from the old one and puts it in place
//! of the old one. Then the game waits for the next refresh of the screen.
//! The game runs two times: once with the world in a usual field, and once
//! with the world in a `BackgroundDrop` field. Only the type of the field
//! changes.
//!
//! With a `BackgroundDrop` field, the drop thread drops the old world while
//! the game waits. If the drop thread is late, it drops the old world
//! during the next frame. Then the two threads use the allocator at the
//! same time, and that frame is slower. It can be slower than with a usual
//! field.
//!
//! Run it with `cargo run --release --example frames`.

use std::borrow::Borrow;
use std::thread;
use std::time::{Duration, Instant};

use charon::BackgroundDrop;

/// The time of one frame at 60 frames a second.
const FRAME: Duration = Duration::from_micros(16_667);

/// The number of frames that count: ten seconds of the game. The system
/// makes a few frames slow in each run. With many frames, these frames
/// change the 99th percentile less.
const FRAMES: usize = 600;

/// The number of frames before the count starts. These frames touch new
/// memory, so they are slower.
const WARM_UP: usize = 10;

/// The number of ships in the world.
const SHIPS: usize = 100_000;

/// A ship and the last two points of its path.
struct Ship {
    name: String,
    path: Vec<[f32; 2]>,
}

impl Ship {
    /// Returns the ship one step later.
    fn next(&self) -> Self {
        let [x, y] = self.path[1];
        Self {
            name: self.name.clone(),
            path: vec![[x, y], [x + 1.0, y]],
        }
    }
}

/// The state of the world in one frame. Its drop frees each ship.
struct World {
    ships: Vec<Ship>,
}

impl World {
    /// Builds the world of the first frame.
    fn new() -> Self {
        let ships = (0..SHIPS)
            .map(|number| Ship {
                name: format!("Ship {number}"),
                path: vec![[0.0, number as f32]; 2],
            })
            .collect();
        Self { ships }
    }

    /// Builds the world of the next frame.
    fn next(&self) -> Self {
        let ships = self.ships.iter().map(Ship::next).collect();
        Self { ships }
    }
}

/// A game that keeps its world in a field of type `W`.
struct Game<W> {
    world: W,
}

/// Runs the game and returns the work time of each frame that counts.
///
/// `wrap` puts a world in the field type: `World` or
/// `BackgroundDrop<World>`.
fn play<W: Borrow<World>>(wrap: fn(World) -> W) -> Vec<Duration> {
    let mut game = Game {
        world: wrap(World::new()),
    };
    let mut times = Vec::with_capacity(FRAMES);
    let mut next_frame = Instant::now();
    for frame in 1..=WARM_UP + FRAMES {
        let start = Instant::now();
        let world = game.world.borrow().next();
        // The assignment drops the old world.
        game.world = wrap(world);
        if frame > WARM_UP {
            times.push(start.elapsed());
        }

        // Wait for the next refresh of the screen, as a game does. A late
        // frame misses one refresh or more: the game does not run frames
        // back to back to catch up.
        let now = Instant::now();
        while next_frame <= now {
            next_frame += FRAME;
        }
        thread::sleep(next_frame - now);
    }
    times
}

/// Prints the median and the 99th percentile of `times`.
///
/// It does not print the slowest frame. In each run, the system can stop
/// the game for a moment, or run it on an efficiency core, which is slower.
/// Thus the slowest frame changes from run to run.
fn report(field: &str, mut times: Vec<Duration>) {
    times.sort_unstable();
    let median = times[times.len() / 2];
    let p99 = times[times.len() * 99 / 100];
    println!("  {field:<22} {median:>9.2?} {p99:>9.2?}");
}

fn main() {
    println!("{FRAMES} frames at 60 a second, {SHIPS} ships, a new world in each frame:");
    println!("  field                     median       p99");
    report("World", play(|world| world));
    report("BackgroundDrop<World>", play(BackgroundDrop::new));
    charon::flush();
    println!("With `BackgroundDrop`, the old world crosses the river while the game waits.");
    println!("When the drop thread is late, the next frame can be slower than with `World`.");
}
