//! A plain FIFO thread pool.
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

type Job = Vec<u8>;

struct Q {
    jobs: VecDeque<Job>,
    busy: usize,
}

pub struct Pool {
    q: Mutex<Q>,
    cv: Condvar,
    idle: Condvar,
}

impl Pool {
    pub fn new(name: &str, n: usize, f: impl Fn(Job) + Send + Sync + 'static) -> Arc<Pool> {
        let p = Arc::new(Pool { q: Mutex::new(Q { jobs: VecDeque::new(), busy: 0 }), cv: Condvar::new(), idle: Condvar::new() });
        let f = Arc::new(f);
        for _ in 0..n {
            let (p, f) = (p.clone(), f.clone());
            thread::Builder::new().name(name.into()).stack_size(512 << 10).spawn(move || p.work(&*f)).expect("spawn");
        }
        p
    }

    fn work(&self, f: &dyn Fn(Job)) {
        let mut q = self.q.lock().unwrap();
        loop {
            while q.jobs.is_empty() {
                q = self.cv.wait(q).unwrap();
            }
            let j = q.jobs.pop_front().unwrap();
            q.busy += 1;
            drop(q);
            f(j);
            q = self.q.lock().unwrap();
            q.busy -= 1;
            if q.busy == 0 && q.jobs.is_empty() {
                self.idle.notify_all();
            }
        }
    }

    pub fn push(&self, j: Job) {
        self.q.lock().unwrap().jobs.push_back(j);
        self.cv.notify_one();
    }

    /// Wait until every queued job has finished.
    pub fn drain(&self) {
        let mut q = self.q.lock().unwrap();
        while q.busy > 0 || !q.jobs.is_empty() {
            q = self.idle.wait(q).unwrap();
        }
    }
}
