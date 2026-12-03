//! A test of a panic whose payload panics when it drops.
//!
//! This file has one test. If the payload stopped the drop thread, each
//! later value would drop in place, and the other tests would fail for a
//! reason that is not theirs.

use std::panic;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, ThreadId};
use std::time::Duration;

use charon::BackgroundDrop;

/// The time after which the test fails instead of waiting longer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// A panic payload whose drop panics.
struct Bomb;

impl Drop for Bomb {
    fn drop(&mut self) {
        panic!("The drop of the panic payload fails");
    }
}

/// A value whose drop panics with a `Bomb` as the payload.
struct Thrower;

impl Drop for Thrower {
    fn drop(&mut self) {
        panic::panic_any(Bomb);
    }
}

/// A value that sends the thread that drops it.
struct Probe(Sender<(ThreadId, Option<String>)>);

impl Drop for Probe {
    fn drop(&mut self) {
        let thread = thread::current();
        let _ = self.0.send((thread.id(), thread.name().map(str::to_owned)));
    }
}

#[test]
fn panic_payload_that_panics_does_not_stop_the_drop_thread() {
    // Keeps the panic hook quiet for the panics of the drop thread. The
    // panics of the other threads, such as failed assertions, still show.
    let hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if thread::current().name() != Some("charon") {
            hook(info);
        }
    }));

    let (sender, drops) = mpsc::channel();
    drop(BackgroundDrop::new(Probe(sender.clone())));
    let (first, name) = drops.recv_timeout(TIMEOUT).expect("The value drops");
    assert_eq!(name.as_deref(), Some("charon"));

    for _ in 0..3 {
        drop(BackgroundDrop::new(Thrower));
        drop(BackgroundDrop::new(Probe(sender.clone())));
    }
    charon::flush();
    let threads: Vec<ThreadId> = drops.try_iter().map(|(thread, _)| thread).collect();
    assert_eq!(threads, [first; 3]);
}
