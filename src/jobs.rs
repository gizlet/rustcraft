//! Worker threads for the heavy work: loading or generating columns, and
//! lighting and meshing them. The main thread hands out a few jobs at a time,
//! nearest first, and collects the results each frame.

use crate::mesh::{self, Built};
use crate::save;
use crate::world::Column;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

pub enum Job {
    /// Load the column from the world folder, or generate it.
    Load { cx: i32, cz: i32, seed: u64, dir: Option<PathBuf> },
    Build { cx: i32, cz: i32, rev: u32, cols: Box<[Column; 9]> },
}

pub enum Done {
    Loaded { cx: i32, cz: i32, col: Column, extra: Option<save::ColumnExtra>, from_disk: bool },
    Built(Built),
}

struct Queue {
    jobs: VecDeque<Job>,
    quit: bool,
}

pub struct Pool {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    done: Receiver<Done>,
    threads: Vec<JoinHandle<()>>,
    pub in_flight: usize,
}

impl Pool {
    pub fn new(workers: usize) -> Pool {
        let shared = Arc::new((Mutex::new(Queue { jobs: VecDeque::new(), quit: false }), Condvar::new()));
        let (tx, rx) = channel();
        let threads = (0..workers.max(1))
            .map(|i| {
                let shared = shared.clone();
                let tx: Sender<Done> = tx.clone();
                std::thread::Builder::new()
                    .name(format!("rustcraft-worker-{i}"))
                    .spawn(move || worker(shared, tx))
                    .expect("worker thread")
            })
            .collect();
        Pool { shared, done: rx, threads, in_flight: 0 }
    }

    pub fn push(&mut self, job: Job) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().jobs.push_back(job);
        self.in_flight += 1;
        cv.notify_one();
    }

    /// Puts a job ahead of the queue (the player's own edits).
    pub fn push_front(&mut self, job: Job) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().jobs.push_front(job);
        self.in_flight += 1;
        cv.notify_one();
    }

    pub fn try_recv(&mut self) -> Option<Done> {
        let d = self.done.try_recv().ok();
        if d.is_some() {
            self.in_flight = self.in_flight.saturating_sub(1);
        }
        d
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        {
            let (lock, cv) = &*self.shared;
            let mut q = lock.lock().unwrap();
            q.quit = true;
            q.jobs.clear();
            cv.notify_all();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn worker(shared: Arc<(Mutex<Queue>, Condvar)>, tx: Sender<Done>) {
    loop {
        let job = {
            let (lock, cv) = &*shared;
            let mut q = lock.lock().unwrap();
            loop {
                if q.quit {
                    return;
                }
                if let Some(j) = q.jobs.pop_front() {
                    break j;
                }
                q = cv.wait(q).unwrap();
            }
        };
        let done = match job {
            Job::Load { cx, cz, seed, dir } => {
                let saved = dir.as_ref().and_then(|d| save::read_column(d, cx, cz));
                match saved {
                    Some((col, extra)) => Done::Loaded { cx, cz, col, extra: Some(extra), from_disk: true },
                    None => Done::Loaded { cx, cz, col: crate::gen::generate(seed, cx, cz), extra: None, from_disk: false },
                }
            }
            Job::Build { cx, cz, rev, cols } => Done::Built(mesh::build(cx, cz, rev, &cols)),
        };
        if tx.send(done).is_err() {
            return;
        }
    }
}
