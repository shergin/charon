//! Section B: the drop of large payloads.
//!
//! A drop on another thread is only useful when it is not slower there.
//! Thus the section times the drop of each payload on the thread that
//! built it and on another thread, and then the time that a charon drop
//! takes on the calling thread and on the drop thread.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use charon::BackgroundDrop;

use super::payload::{build, wait_record, Kind, Payload, Timed};
use super::statistics::{median, quantile};
use super::timer::{ticks, Timer};

/// The number of timed runs for each row. Two more runs come first as a
/// warm-up.
const RUNS: usize = 25;

enum Job {
    Build(Kind),
    Drop(Payload),
}

enum Reply {
    Built(Payload),
    Dropped(u64),
}

/// A thread that builds or drops payloads on request.
struct Worker {
    jobs: mpsc::Sender<Job>,
    replies: mpsc::Receiver<Reply>,
}

impl Worker {
    fn start() -> Self {
        let (jobs, job_receiver) = mpsc::channel::<Job>();
        let (reply_sender, replies) = mpsc::channel();
        thread::Builder::new()
            .name("worker".to_owned())
            .spawn(move || {
                for job in job_receiver {
                    let reply = match job {
                        Job::Build(kind) => Reply::Built(build(kind)),
                        Job::Drop(payload) => Reply::Dropped(time_drop(payload)),
                    };
                    reply_sender.send(reply).expect("The main thread waits");
                }
            })
            .expect("The worker starts");
        Self { jobs, replies }
    }

    fn build(&self, kind: Kind) -> Payload {
        self.jobs.send(Job::Build(kind)).expect("The worker runs");
        match self.replies.recv().expect("The worker replies") {
            Reply::Built(payload) => payload,
            Reply::Dropped(_) => unreachable!(),
        }
    }

    fn drop_payload(&self, payload: Payload) -> u64 {
        self.jobs.send(Job::Drop(payload)).expect("The worker runs");
        match self.replies.recv().expect("The worker replies") {
            Reply::Dropped(ticks) => ticks,
            Reply::Built(_) => unreachable!(),
        }
    }
}

/// Drops `payload` here and returns the ticks that the drop took.
fn time_drop(payload: Payload) -> u64 {
    let start = ticks();
    drop(payload);
    ticks() - start
}

pub fn run(timer: &Timer) {
    eprintln!("section B");
    let worker = Worker::start();
    let ms = |ticks: u64| timer.ticks_to_ns(ticks) / 1e6;
    let pause = || thread::sleep(Duration::from_millis(2));
    println!("## B. Large payloads");
    println!();
    println!("{RUNS} runs for each row. The rows of one payload take turns in each run.");
    println!();
    println!("| payload | measure | median | p10 | p90 |");
    println!("|---|---|---:|---:|---:|");
    for kind in Kind::ALL {
        let mut build_here = Vec::new();
        let mut here_here = Vec::new();
        let mut here_worker = Vec::new();
        let mut worker_worker = Vec::new();
        let mut worker_here = Vec::new();
        let mut caller = Vec::new();
        let mut drop_thread = Vec::new();
        let mut latency = Vec::new();
        for _ in 0..RUNS + 2 {
            let start = ticks();
            let payload = build(kind);
            build_here.push(ms(ticks() - start));
            here_here.push(ms(time_drop(payload)));
            pause();

            here_worker.push(ms(worker.drop_payload(build(kind))));
            pause();

            let payload = worker.build(kind);
            worker_worker.push(ms(worker.drop_payload(payload)));
            pause();

            worker_here.push(ms(time_drop(worker.build(kind))));
            pause();

            let wrapped = BackgroundDrop::new(Timed(Some(build(kind))));
            pause();
            let (ns, ()) = timer.measure(|| drop(wrapped));
            let returned = ticks();
            let (start, end) = wait_record();
            caller.push(ns / 1e3);
            drop_thread.push(ms(end - start));
            latency.push(timer.ticks_to_ns(start.saturating_sub(returned)) / 1e3);
            pause();
        }
        let rows: [(&str, &mut Vec<f64>); 8] = [
            ("build on the main thread (ms)", &mut build_here),
            ("built on main, plain drop on main (ms)", &mut here_here),
            ("built on main, dropped on worker (ms)", &mut here_worker),
            (
                "built on worker, dropped on worker (ms)",
                &mut worker_worker,
            ),
            ("built on worker, dropped on main (ms)", &mut worker_here),
            ("charon: time on the calling thread (µs)", &mut caller),
            (
                "charon: drop time on the drop thread (ms)",
                &mut drop_thread,
            ),
            (
                "charon: from the return of the caller to the start of the drop (µs)",
                &mut latency,
            ),
        ];
        for (name, values) in rows {
            let values = values.split_off(2);
            println!(
                "| {} | {name} | {:.3} | {:.3} | {:.3} |",
                kind.name(),
                median(&values),
                quantile(&values, 0.1),
                quantile(&values, 0.9)
            );
        }
    }
    println!();
}
