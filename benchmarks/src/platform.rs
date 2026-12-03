//! Facts about the platform for the header of the report.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

use charon::BackgroundDrop;

/// Returns the quality-of-service class of the calling thread on macOS.
#[cfg(target_os = "macos")]
fn qos() -> Option<u32> {
    use std::ffi::c_void;

    extern "C" {
        fn pthread_get_qos_class_np(
            thread: *mut c_void,
            class: *mut u32,
            priority: *mut i32,
        ) -> i32;
        fn pthread_self() -> *mut c_void;
    }

    let mut class = 0;
    let mut priority = 0;
    // SAFETY: the call reads the class of the calling thread into two
    // local variables.
    let status = unsafe { pthread_get_qos_class_np(pthread_self(), &mut class, &mut priority) };
    (status == 0).then_some(class)
}

#[cfg(not(target_os = "macos"))]
fn qos() -> Option<u32> {
    None
}

/// The class that the drop thread had when it dropped a `QosProbe`.
static DROP_THREAD_QOS: AtomicU32 = AtomicU32::new(0);

/// A value that writes the class of the thread that drops it.
struct QosProbe;

impl Drop for QosProbe {
    fn drop(&mut self) {
        DROP_THREAD_QOS.store(qos().unwrap_or(0), Ordering::Relaxed);
    }
}

/// Returns a line with the quality-of-service classes of the main thread,
/// of a new thread and of the drop thread, on macOS.
pub fn qos_line() -> Option<String> {
    let main = qos()?;
    let spawned = thread::spawn(qos)
        .join()
        .expect("The thread ends")
        .unwrap_or(0);
    drop(BackgroundDrop::new(QosProbe));
    charon::flush();
    let drop_thread = DROP_THREAD_QOS.load(Ordering::Relaxed);
    Some(format!(
        "QoS class: main thread 0x{main:x}, new thread 0x{spawned:x}, drop thread 0x{drop_thread:x}"
    ))
}
