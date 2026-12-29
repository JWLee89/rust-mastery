//! b07 fixed. Cause: a trait object is only `Send` if its type says so; `dyn FnOnce()` might
//! capture an `Rc`, so `Box<dyn FnOnce()>: !Send` and the Vec can't move to the worker.
//! Fix: `Box<dyn FnOnce() + Send>` (add `+ 'static`, implied for `Box<dyn ..>` in a type
//! alias, if you want to be explicit). Now only Send closures can be boxed as a `Job`.
use std::thread;

type Job = Box<dyn FnOnce() + Send + 'static>;

pub fn run_on_worker(jobs: Vec<Job>) {
    thread::spawn(move || {
        for job in jobs {
            job();
        }
    })
    .join()
    .unwrap();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn runs_jobs() {
        let n = Arc::new(AtomicUsize::new(0));
        let jobs: Vec<super::Job> = (0..3)
            .map(|_| {
                let n = Arc::clone(&n);
                Box::new(move || {
                    n.fetch_add(1, Ordering::Relaxed);
                }) as super::Job
            })
            .collect();
        super::run_on_worker(jobs);
        assert_eq!(n.load(Ordering::Relaxed), 3);
    }
}
