//! Tests of the contract of `BackgroundDrop` and `flush`.
//!
//! The drop thread is global to the process, and the tests in one file run
//! in parallel. Some tests block the drop thread or fill the queue. Thus
//! each test that sends a value to the drop thread holds `SERIAL` until it
//! ends. Before it ends, it waits until its values drop, so that the next
//! test starts with an empty queue.

use std::mem;
use std::panic;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Barrier, Mutex, MutexGuard, Once, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

use charon::BackgroundDrop;

/// The time after which a test fails instead of waiting longer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The number of values that can wait in the queue.
const CAPACITY: usize = 64;

/// The name of the drop thread.
const DROP_THREAD: &str = "charon";

static SERIAL: Mutex<()> = Mutex::new(());

/// Returns a guard that keeps the other tests of this file from running.
fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A record of one drop.
#[derive(Debug)]
struct Event {
    label: usize,
    thread: ThreadId,
    name: Option<String>,
}

impl Event {
    fn on_drop_thread(&self) -> bool {
        self.name.as_deref() == Some(DROP_THREAD)
    }
}

/// A value that sends an `Event` when it drops.
struct Probe {
    label: usize,
    events: Sender<Event>,
}

impl Probe {
    fn new(label: usize, events: &Sender<Event>) -> Self {
        Self {
            label,
            events: events.clone(),
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let thread = thread::current();
        let _ = self.events.send(Event {
            label: self.label,
            thread: thread.id(),
            name: thread.name().map(str::to_owned),
        });
    }
}

/// A value whose drop blocks until its `release` sender sends or drops.
struct Blocker {
    entered: Sender<()>,
    release: Receiver<()>,
}

impl Drop for Blocker {
    fn drop(&mut self) {
        let _ = self.entered.send(());
        let _ = self.release.recv();
    }
}

/// Blocks the drop thread inside the drop of a `Blocker`.
///
/// Returns when the drop thread is in that drop, so the queue is empty.
/// The drop thread continues when the returned sender drops. A failed
/// assertion drops it too, so the next test does not wait.
fn hold_drop_thread() -> Sender<()> {
    let (entered, entry) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    drop(BackgroundDrop::new(Blocker {
        entered,
        release: waiting,
    }));
    entry
        .recv_timeout(TIMEOUT)
        .expect("The drop thread starts the drop of the blocker");
    release
}

/// Returns the events that the channel holds now.
fn received(events: &Receiver<Event>) -> Vec<Event> {
    events.try_iter().collect()
}

#[test]
fn value_drops_on_the_drop_thread() {
    let _serial = serial();
    let (sender, events) = mpsc::channel();
    drop(BackgroundDrop::new(Probe::new(0, &sender)));
    let event = events.recv_timeout(TIMEOUT).expect("The value drops");
    assert_ne!(event.thread, thread::current().id());
    assert_eq!(event.name.as_deref(), Some(DROP_THREAD));
}

#[test]
fn values_of_one_thread_drop_in_sequence() {
    const PRODUCERS: usize = 4;
    const PER_PRODUCER: usize = CAPACITY / PRODUCERS;
    const ROUNDS: usize = 50;

    let _serial = serial();
    for _ in 0..ROUNDS {
        let (sender, events) = mpsc::channel();
        let barrier = Barrier::new(PRODUCERS);
        // Each round sends at most `CAPACITY` values to an empty queue.
        // Thus no value drops in place, and the interleaving of the
        // producers is the only thing that changes.
        thread::scope(|scope| {
            for producer in 0..PRODUCERS {
                let (sender, barrier) = (&sender, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    for index in 0..PER_PRODUCER {
                        let label = producer * PER_PRODUCER + index;
                        drop(BackgroundDrop::new(Probe::new(label, sender)));
                    }
                });
            }
        });
        charon::flush();
        let events = received(&events);
        assert_eq!(events.len(), PRODUCERS * PER_PRODUCER);
        assert!(events.iter().all(Event::on_drop_thread));
        for producer in 0..PRODUCERS {
            let indices: Vec<usize> = events
                .iter()
                .filter(|event| event.label / PER_PRODUCER == producer)
                .map(|event| event.label % PER_PRODUCER)
                .collect();
            assert_eq!(indices, (0..PER_PRODUCER).collect::<Vec<_>>());
        }
    }
}

#[test]
fn full_queue_drops_in_place() {
    let _serial = serial();
    let (sender, events) = mpsc::channel();
    let release = hold_drop_thread();
    // The drop thread drops the blocker. `CAPACITY` values wait.
    for label in 0..CAPACITY {
        drop(BackgroundDrop::new(Probe::new(label, &sender)));
    }
    assert!(
        received(&events).is_empty(),
        "The queue holds each value while the drop thread is blocked"
    );

    // A helper thread drops the next value. Thus a drop that waits for room
    // makes the test fail, not hang.
    let probe = Probe::new(CAPACITY, &sender);
    let helper = thread::spawn(move || drop(BackgroundDrop::new(probe)));
    let event = events
        .recv_timeout(TIMEOUT)
        .expect("The value drops in place, without a wait");
    assert_eq!(event.label, CAPACITY);
    assert_eq!(event.thread, helper.thread().id());
    helper.join().expect("The helper thread ends");

    drop(release);
    charon::flush();
    let events = received(&events);
    assert!(events.iter().all(Event::on_drop_thread));
    let labels: Vec<usize> = events.iter().map(|event| event.label).collect();
    assert_eq!(labels, (0..CAPACITY).collect::<Vec<_>>());
}

/// A value whose drop panics.
struct Panicking;

impl Drop for Panicking {
    fn drop(&mut self) {
        panic!("The drop of `Panicking` fails");
    }
}

/// Keeps the panic hook quiet for the panics of the drop thread.
///
/// The panics of the other threads, such as failed assertions, still show.
fn silence_drop_thread_panics() {
    static SILENCE: Once = Once::new();
    SILENCE.call_once(|| {
        let hook = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if thread::current().name() != Some(DROP_THREAD) {
                hook(info);
            }
        }));
    });
}

#[test]
fn panic_in_a_drop_does_not_stop_the_drop_thread() {
    let _serial = serial();
    silence_drop_thread_panics();
    let (sender, events) = mpsc::channel();
    drop(BackgroundDrop::new(Probe::new(0, &sender)));
    let first = events.recv_timeout(TIMEOUT).expect("The value drops");
    assert!(first.on_drop_thread());

    for label in 1..=3 {
        drop(BackgroundDrop::new(Panicking));
        drop(BackgroundDrop::new(Probe::new(label, &sender)));
    }
    charon::flush();
    let events = received(&events);
    let labels: Vec<usize> = events.iter().map(|event| event.label).collect();
    assert_eq!(labels, [1, 2, 3]);
    assert!(events.iter().all(|event| event.thread == first.thread));
}

/// A value with `BackgroundDrop` fields.
///
/// The fields drop in declaration sequence: first `inner`, then `after`.
/// No code reads them: they are there only for their drops.
#[allow(dead_code)]
struct Container {
    inner: Vec<BackgroundDrop<Probe>>,
    after: Probe,
}

#[test]
fn nested_background_drop_drops_in_place() {
    // More inner values than the queue holds. If they went into the queue
    // again, some would drop in place and the sequence would break.
    const INNER: usize = 2 * CAPACITY;

    let _serial = serial();
    let (sender, events) = mpsc::channel();
    let container = Container {
        inner: (0..INNER)
            .map(|label| BackgroundDrop::new(Probe::new(label, &sender)))
            .collect(),
        after: Probe::new(INNER, &sender),
    };
    drop(BackgroundDrop::new(container));
    charon::flush();

    let events = received(&events);
    assert!(events.iter().all(Event::on_drop_thread));
    // `after` drops last only when each inner value dropped in place, as
    // part of the drop of the container.
    let labels: Vec<usize> = events.iter().map(|event| event.label).collect();
    assert_eq!(labels, (0..=INNER).collect::<Vec<_>>());
}

#[test]
fn flush_waits_for_each_earlier_value() {
    const VALUES: usize = 10;

    let _serial = serial();
    let (sender, events) = mpsc::channel();
    let release = hold_drop_thread();
    for label in 0..VALUES {
        drop(BackgroundDrop::new(Probe::new(label, &sender)));
    }

    let (flushed, flush_end) = mpsc::channel();
    let flusher = thread::spawn(move || {
        charon::flush();
        let _ = flushed.send(());
    });
    // The blocker holds the drop thread, so `flush` cannot return yet.
    assert!(flush_end.try_recv().is_err());
    assert!(received(&events).is_empty());

    drop(release);
    flush_end
        .recv_timeout(TIMEOUT)
        .expect("`flush` returns when the drop thread continues");
    let labels: Vec<usize> = received(&events).iter().map(|event| event.label).collect();
    assert_eq!(labels, (0..VALUES).collect::<Vec<_>>());
    flusher.join().expect("The flusher thread ends");
}

#[test]
fn into_inner_returns_the_value_and_it_drops_in_place() {
    let _serial = serial();
    let (sender, events) = mpsc::channel();
    let probe = BackgroundDrop::into_inner(BackgroundDrop::new(Probe::new(7, &sender)));
    assert_eq!(probe.label, 7);
    charon::flush();
    assert!(
        received(&events).is_empty(),
        "No value goes to the drop thread"
    );

    drop(probe);
    let events = received(&events);
    assert_eq!(events.len(), 1, "The value drops in place");
    assert_eq!(events[0].thread, thread::current().id());
}

#[test]
fn layout_is_the_layout_of_the_value() {
    assert_eq!(
        mem::size_of::<BackgroundDrop<Vec<u8>>>(),
        mem::size_of::<Vec<u8>>()
    );
}
