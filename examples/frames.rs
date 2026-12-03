//! Runs a game loop at 60 frames a second, and shows how the drop of the
//! old world changes the frame times.
//!
//! Each frame builds the next world from the old one and puts it in place
//! of the old one. The game runs two times: once with the world in a usual
//! field, and once with the world in a `BackgroundDrop` field. Only the
//! type of the field changes.
//!
//! Run it with `cargo run --release --example frames`.

use std::borrow::Borrow;
use std::thread;
use std::time::{Duration, Instant};

use charon::BackgroundDrop;

/// The time of one frame at 60 frames a second.
const FRAME: Duration = Duration::from_micros(16_667);

/// The number of frames that count: two seconds of the game.
const FRAMES: usize = 120;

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

        // Sleep for the rest of the frame, as a game waits for the screen.
        next_frame += FRAME;
        thread::sleep(next_frame.saturating_duration_since(Instant::now()));
    }
    times
}

/// Prints the median, the 99th percentile and the worst of `times`.
fn report(field: &str, mut times: Vec<Duration>) {
    times.sort_unstable();
    let median = times[times.len() / 2];
    let p99 = times[times.len() * 99 / 100];
    let worst = times[times.len() - 1];
    println!("  {field:<22} {median:>9.2?} {p99:>9.2?} {worst:>9.2?}");
}

fn main() {
    let usual = play(|world| world);
    let background = play(BackgroundDrop::new);
    charon::flush();

    println!("{FRAMES} frames at 60 a second, {SHIPS} ships, a new world in each frame:");
    println!("  field                     median       p99     worst");
    report("World", usual);
    report("BackgroundDrop<World>", background);
    println!("With `BackgroundDrop`, the old world crosses the river while the game sleeps.");
}
