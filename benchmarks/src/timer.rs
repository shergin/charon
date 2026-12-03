//! The clock of the benchmarks.
//!
//! On `aarch64`, the timer reads the virtual counter of the ARM generic
//! timer (`cntvct_el0`). On Apple silicon it ticks at 24 MHz, so one tick
//! is 41.67 ns. `Instant` reads the same clock. To measure below one tick,
//! `measure` starts the operation at a tick edge. After the operation, it
//! counts the counter reads until the next edge. These reads give the part
//! of the last tick that the operation did not use.
//!
//! The cost of one read follows the clock frequency of the core, and that
//! frequency changes from one millisecond to the next. Thus `measure` spins
//! over `CALIBRATION_TICKS` full ticks before each operation and gets the
//! cost of one read from that spin. The fixed overhead of `measure` is kept
//! in reads, not in nanoseconds, for the same reason.
//!
//! On other architectures, the timer reads `Instant` before and after the
//! operation and subtracts the median overhead of an empty operation. One
//! sample is then only as precise as `Instant` (tens of nanoseconds on most
//! systems). The batch tables, which time many operations together, give
//! the precise numbers there.

use std::cell::Cell;
use std::hint::black_box;

pub use counter::{ticks, NAME};

pub struct Timer {
    /// The duration of one tick of `ticks`, in nanoseconds.
    pub tick_ns: f64,
    /// The fixed overhead of `measure`, in counter reads on `aarch64` and
    /// in nanoseconds elsewhere.
    offset: f64,
    /// The cost of one counter read in the last `measure`. It is zero when
    /// the timer does not measure it.
    last_read_ns: Cell<f64>,
}

impl Timer {
    /// Measures the fixed overhead of `measure`.
    pub fn calibrate() -> Self {
        let mut timer = Self {
            tick_ns: 1e9 / counter::frequency() as f64,
            offset: 0.0,
            last_read_ns: Cell::new(0.0),
        };
        let mut offsets: Vec<f64> = (0..50_001)
            .map(|_| {
                let ns = timer.measure(|| ()).0;
                match timer.read_ns() {
                    Some(read_ns) => ns / read_ns,
                    None => ns,
                }
            })
            .collect();
        offsets.sort_by(f64::total_cmp);
        timer.offset = offsets[offsets.len() / 2];
        timer
    }

    /// Returns the cost of one counter read in the last `measure`, when the
    /// timer measures it.
    pub fn read_ns(&self) -> Option<f64> {
        let read_ns = self.last_read_ns.get();
        (read_ns > 0.0).then_some(read_ns)
    }

    /// Returns the duration of `operation` in nanoseconds, and its result.
    #[cfg(target_arch = "aarch64")]
    #[inline(always)]
    pub fn measure<R>(&self, operation: impl FnOnce() -> R) -> (f64, R) {
        let (read_ns, start) = loop {
            let (_, first) = counter::spin_past(ticks());
            let mut now = first;
            let mut reads = 0u64;
            for _ in 0..CALIBRATION_TICKS {
                let (spins, next) = counter::spin_past(now);
                reads += spins + 1;
                now = next;
            }
            // A preemption inside the spin skips ticks. Such a spin does not
            // give the cost of one read, so the timer spins again.
            if now - first == CALIBRATION_TICKS {
                break (CALIBRATION_TICKS as f64 * self.tick_ns / reads as f64, now);
            }
        };
        let result = black_box(operation());
        let (spins, end) = counter::spin_past(ticks());
        self.last_read_ns.set(read_ns);
        let ns = (end - start) as f64 * self.tick_ns - (spins as f64 + self.offset) * read_ns;
        (ns, result)
    }

    /// Returns the duration of `operation` in nanoseconds, and its result.
    #[cfg(not(target_arch = "aarch64"))]
    #[inline(always)]
    pub fn measure<R>(&self, operation: impl FnOnce() -> R) -> (f64, R) {
        let start = ticks();
        let result = black_box(operation());
        let end = ticks();
        ((end - start) as f64 * self.tick_ns - self.offset, result)
    }

    pub fn ticks_to_ns(&self, ticks: u64) -> f64 {
        ticks as f64 * self.tick_ns
    }
}

/// Spins for `micros` microseconds. A spin of some milliseconds also puts
/// the core at its full clock.
pub fn spin_for(micros: u64) {
    let until = ticks() + micros * counter::frequency() / 1_000_000;
    while ticks() < until {}
}

/// The number of full ticks that `measure` spins over to get the cost of
/// one counter read.
#[cfg(target_arch = "aarch64")]
const CALIBRATION_TICKS: u64 = 4;

#[cfg(target_arch = "aarch64")]
mod counter {
    use std::arch::asm;
    use std::hint::black_box;

    pub const NAME: &str = "`cntvct_el0` with a calibrated spin";

    /// Reads the virtual counter of the ARM generic timer.
    #[inline(always)]
    pub fn ticks() -> u64 {
        let value: u64;
        // SAFETY: macOS and Linux let EL0 read `cntvct_el0`. The `isb`
        // stops the read from going ahead of earlier instructions.
        unsafe {
            asm!(
                "isb",
                "mrs {value}, cntvct_el0",
                value = out(reg) value,
                options(nostack, preserves_flags),
            )
        };
        value
    }

    pub fn frequency() -> u64 {
        let value: u64;
        // SAFETY: EL0 can read `cntfrq_el0`.
        unsafe {
            asm!(
                "mrs {value}, cntfrq_el0",
                value = out(reg) value,
                options(nomem, nostack, preserves_flags),
            )
        };
        value
    }

    /// Reads the counter until it leaves `from`. Returns the number of
    /// reads that saw `from` and the first new value.
    #[inline(always)]
    pub fn spin_past(from: u64) -> (u64, u64) {
        let mut spins = 0;
        loop {
            let now = ticks();
            if now != from {
                return (spins, now);
            }
            spins += 1;
        }
    }

    /// Runs `count` dependent additions, about one cycle each.
    #[inline(always)]
    pub fn work(count: u64) {
        if count == 0 {
            return;
        }
        let mut counter = count;
        let mut value = 0u64;
        // SAFETY: the loop uses only registers.
        unsafe {
            asm!(
                "2:",
                "add {value}, {value}, #1",
                "subs {counter}, {counter}, #1",
                "b.ne 2b",
                value = inout(reg) value,
                counter = inout(reg) counter,
                options(nomem, nostack),
            )
        };
        black_box((value, counter));
    }
}

#[cfg(not(target_arch = "aarch64"))]
mod counter {
    use std::sync::OnceLock;
    use std::time::Instant;

    pub const NAME: &str = "`Instant`";

    /// Returns the nanoseconds since the first call.
    #[inline(always)]
    pub fn ticks() -> u64 {
        static BASE: OnceLock<Instant> = OnceLock::new();
        BASE.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }

    pub fn frequency() -> u64 {
        1_000_000_000
    }
}

/// Returns the median time of `count` dependent additions for some counts,
/// as a check of the precision of the timer.
#[cfg(target_arch = "aarch64")]
pub fn precision_check(timer: &Timer) -> Option<String> {
    let mut line = String::from("`work(n)` median ns (n dependent additions):");
    for count in [0u64, 16, 32, 64, 128, 256, 1024] {
        let mut samples: Vec<f64> = (0..20_001)
            .map(|_| timer.measure(|| counter::work(count)).0)
            .collect();
        samples.sort_by(f64::total_cmp);
        line += &format!(" n={count}: {:.1}", samples[samples.len() / 2]);
    }
    Some(line)
}

#[cfg(not(target_arch = "aarch64"))]
pub fn precision_check(_timer: &Timer) -> Option<String> {
    None
}
