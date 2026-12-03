//! A test of `flush` in a destructor that runs on the drop thread.
//!
//! This file has one test. If `flush` waited for itself there, the drop
//! thread would stop for good, and each later test would wait for it.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use charon::BackgroundDrop;

/// The time after which the test fails instead of waiting longer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// A value whose drop calls `flush` and then reports that it returned.
struct Flushing(Sender<()>);

impl Drop for Flushing {
    fn drop(&mut self) {
        charon::flush();
        let _ = self.0.send(());
    }
}

#[test]
fn flush_on_the_drop_thread_returns() {
    let (sender, returned) = mpsc::channel();
    drop(BackgroundDrop::new(Flushing(sender)));
    returned
        .recv_timeout(TIMEOUT)
        .expect("`flush` returns on the drop thread");
    // The drop thread continues after that drop.
    charon::flush();
}
