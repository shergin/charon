//! The large payloads of sections B and C, and the record of their drops.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::timer::ticks;

/// The number of parts in one large payload.
const LENGTH: u64 = 200_000;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Vectors,
    Map,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Vectors, Kind::Map];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Vectors => "`Vec<Vec<u64>>`, 200k x 4",
            Kind::Map => "`HashMap<u64, String>`, 200k",
        }
    }
}

/// A payload with 200,000 allocations.
#[allow(dead_code)]
pub enum Payload {
    Vectors(Vec<Vec<u64>>),
    Map(HashMap<u64, String>),
}

pub fn build(kind: Kind) -> Payload {
    match kind {
        Kind::Vectors => Payload::Vectors((0..LENGTH).map(|i| vec![i; 4]).collect()),
        Kind::Map => Payload::Map((0..LENGTH).map(|i| (i, format!("value {i}"))).collect()),
    }
}

/// The start and end ticks of the drop of the last `Timed` value.
struct Record {
    start: AtomicU64,
    end: AtomicU64,
    done: AtomicBool,
}

static RECORD: Record = Record {
    start: AtomicU64::new(0),
    end: AtomicU64::new(0),
    done: AtomicBool::new(false),
};

/// A payload that writes the ticks of its own drop to `RECORD`.
pub struct Timed(pub Option<Payload>);

impl Drop for Timed {
    fn drop(&mut self) {
        let start = ticks();
        drop(self.0.take());
        let end = ticks();
        RECORD.start.store(start, Ordering::Relaxed);
        RECORD.end.store(end, Ordering::Relaxed);
        RECORD.done.store(true, Ordering::Release);
    }
}

/// Waits until the drop thread drops the last `Timed` value sent to it.
/// Returns the start and end ticks of that drop.
pub fn wait_record() -> (u64, u64) {
    charon::flush();
    assert!(
        RECORD.done.swap(false, Ordering::Acquire),
        "A `Timed` value dropped before the end of `flush`"
    );
    (
        RECORD.start.load(Ordering::Relaxed),
        RECORD.end.load(Ordering::Relaxed),
    )
}
