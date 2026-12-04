//! The drop thread and its queue.
//!
//! One thread drops each value that a `BackgroundDrop` sends to it. The first
//! drop of a `BackgroundDrop` starts it. A bounded channel is its queue.

use std::cell::Cell;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;
use std::thread;

/// The number of values that can wait in the queue.
///
/// A value that comes when the queue is full drops in place. Thus the memory
/// of the values that wait has a limit when the drop thread falls behind.
const CAPACITY: usize = 64;

/// A value that waits in the queue.
type Garbage = Box<dyn Send>;

/// The queue of the drop thread.
///
/// It is `None` when the platform cannot start a thread. The first drop of
/// a `BackgroundDrop` starts the thread, and `flush` does not start it.
static QUEUE: OnceLock<Option<SyncSender<Garbage>>> = OnceLock::new();

thread_local! {
    /// Is `true` only on the drop thread.
    static ON_DROP_THREAD: Cell<bool> = const { Cell::new(false) };
}

/// Sends `value` to the drop thread, or drops it in place.
///
/// The value drops in place when the caller is the drop thread, when the
/// platform cannot start a thread, or when the queue is full.
pub(crate) fn send<T: Send + 'static>(value: T) {
    // A value that the drop thread drops can contain a `BackgroundDrop`. If
    // that `BackgroundDrop` went into the queue, it could fill the queue, and
    // the values of other threads would then drop in place.
    if ON_DROP_THREAD.get() {
        return;
    }
    let Some(queue) = QUEUE.get_or_init(start) else {
        return;
    };
    // When the queue is full, the error holds the box, and the box drops
    // here with the error.
    let _ = queue.try_send(Box::new(value));
}

/// Blocks until the drop thread drops each value that went into the queue
/// before this call.
///
/// Use `flush` when a drop has an effect that must occur before your next
/// step: before the process exits, before a test checks the effect, or
/// before a benchmark starts the clock. It does not affect a value that
/// dropped in place, because that drop is already complete.
///
/// `flush` returns at once when no value went to the drop thread, when the
/// platform cannot start a thread, and when the caller is the drop thread
/// itself (from a destructor, for example), because there it cannot wait
/// for itself.
///
/// # Deadlocks
///
/// `flush` waits for the drop thread, and the drop thread waits for each
/// destructor in the queue. Thus a destructor must not wait for the thread
/// that calls `flush`. For example, a thread locks a `Mutex` and then calls
/// `flush`. A value in the queue locks the same `Mutex` when it drops. Each
/// thread now waits for the other, and neither one continues. Do not call
/// `flush` while you hold a lock that a destructor in the queue can need.
///
/// # Examples
///
/// ```rust
/// use std::sync::atomic::{AtomicBool, Ordering};
/// use std::sync::Arc;
///
/// use charon::BackgroundDrop;
///
/// // A light that goes off when its switch drops.
/// struct Switch(Arc<AtomicBool>);
///
/// impl Drop for Switch {
///     fn drop(&mut self) {
///         self.0.store(false, Ordering::SeqCst);
///     }
/// }
///
/// let light = Arc::new(AtomicBool::new(true));
/// drop(BackgroundDrop::new(Switch(light.clone())));
///
/// charon::flush();
/// assert!(!light.load(Ordering::SeqCst));
/// ```
pub fn flush() {
    if ON_DROP_THREAD.get() {
        return;
    }
    let Some(Some(queue)) = QUEUE.get() else {
        return;
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    // The drop thread drops the values in queue sequence. Thus, when it
    // drops this signal, it has dropped each value before it.
    if queue.send(Box::new(Signal(sender))).is_err() {
        return;
    }
    let _ = receiver.recv();
}

/// A value that tells `flush` that the drop thread came to it.
struct Signal(SyncSender<()>);

impl Drop for Signal {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// Starts the drop thread and returns the sender of its queue.
///
/// Returns `None` when the platform cannot start a thread. Then each value
/// drops in place.
fn start() -> Option<SyncSender<Garbage>> {
    let (sender, receiver) = mpsc::sync_channel::<Garbage>(CAPACITY);
    thread::Builder::new()
        .name("charon".to_owned())
        .spawn(move || {
            ON_DROP_THREAD.set(true);
            for value in receiver {
                // A panic in one drop must not stop the thread. Otherwise
                // each later value would drop in place. The panic hook
                // still shows the message.
                if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(move || drop(value))) {
                    // The drop of the payload can also panic, and that
                    // panic would stop the thread. Thus the thread forgets
                    // the payload. This leaks a few bytes for each panic.
                    mem::forget(payload);
                }
            }
        })
        .ok()?;
    Some(sender)
}
