//! One background job at a time, so network calls never freeze the window.

use std::sync::mpsc::{self, Receiver, TryRecvError};

/// A slot for one running job. A second start while busy is refused.
pub struct Job<T> {
    rx: Option<Receiver<T>>,
}

impl<T> Default for Job<T> {
    fn default() -> Self {
        Self { rx: None }
    }
}

/// What a frame sees when it looks at a job.
#[derive(Debug, PartialEq, Eq)]
pub enum Polled<T> {
    Nothing,
    Done(T),
    /// The worker ended without an answer.
    Lost,
}

impl<T: Send + 'static> Job<T> {
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// Runs `work` on its own thread. Returns false, and does not run it, when busy.
    pub fn start(&mut self, work: impl FnOnce() -> T + Send + 'static) -> bool {
        if self.busy() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            // The window may be gone by the time the work is done.
            let _ = tx.send(work());
        });
        true
    }

    pub fn poll(&mut self) -> Polled<T> {
        let Some(rx) = self.rx.as_ref() else {
            return Polled::Nothing;
        };
        match rx.try_recv() {
            Ok(value) => {
                self.rx = None;
                Polled::Done(value)
            }
            Err(TryRecvError::Empty) => Polled::Nothing,
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                Polled::Lost
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Job, Polled};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    fn wait<T: Send + 'static>(job: &mut Job<T>) -> Polled<T> {
        for _ in 0..500 {
            match job.poll() {
                Polled::Nothing => std::thread::sleep(Duration::from_millis(5)),
                other => return other,
            }
        }
        Polled::Nothing
    }

    #[test]
    fn second_start_while_busy_is_refused() {
        let runs = Arc::new(AtomicUsize::new(0));
        let (release, gate) = mpsc::channel::<()>();
        let mut job = Job::default();
        let counter = runs.clone();
        assert!(job.start(move || {
            let _ = gate.recv();
            counter.fetch_add(1, Ordering::SeqCst)
        }));
        let counter = runs.clone();
        assert!(!job.start(move || counter.fetch_add(1, Ordering::SeqCst)));
        assert!(job.busy());
        assert!(release.send(()).is_ok());
        assert_eq!(wait(&mut job), Polled::Done(0));
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert!(!job.busy());
    }

    #[test]
    fn worker_error_is_delivered_and_clears_busy() {
        let mut job: Job<Result<(), String>> = Job::default();
        assert!(job.start(|| Err("mirror down".to_string())));
        assert_eq!(wait(&mut job), Polled::Done(Err("mirror down".to_string())));
        assert!(!job.busy());
    }
}
