//! A test of `flush` before the first value goes to the drop thread.
//!
//! This file has one test. Thus no other test starts the drop thread before
//! it.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use charon::BackgroundDrop;

/// The time after which the test fails instead of waiting longer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// A value that sends the name of the thread that drops it.
struct Probe(mpsc::Sender<Option<String>>);

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = self.0.send(thread::current().name().map(str::to_owned));
    }
}

#[test]
fn flush_before_the_first_send_returns() {
    let (flushed, flush_end) = mpsc::channel();
    thread::spawn(move || {
        charon::flush();
        let _ = flushed.send(());
    });
    flush_end
        .recv_timeout(TIMEOUT)
        .expect("`flush` returns when no value went to the drop thread");

    // `flush` does not stop the first drop of a `BackgroundDrop` from
    // starting the drop thread.
    let (sender, names) = mpsc::channel();
    drop(BackgroundDrop::new(Probe(sender)));
    let name = names.recv_timeout(TIMEOUT).expect("The value drops");
    assert_eq!(name.as_deref(), Some("charon"));
}
