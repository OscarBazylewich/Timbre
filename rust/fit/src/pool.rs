//! A run's tasks on threads (engines.run_tasks for Best fit): each thread takes the next task in the list's order, as
//! the Python app's pool of worker processes did. The first task that fails ends the run with its error at once: the
//! others stop at their next least-squares step (Python ended its worker processes; threads can't be ended, so each
//! fit reads the stop itself), and no task not started yet begins. After Cancel, too, a task not started yet does no
//! work: grow reads the flag before anything else.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use curves::Filter;

use crate::data::FitData;
use crate::grow::{ByCount, FitError, Method, Watch, grow};
use crate::task::Task;

/// Every task grown on `threads` threads, `watch(i)` following the i-th: the results in the tasks' order. Err: the
/// first failure (a task that panicked: its message), else Stopped when a watch stopped its task.
pub fn grow_all<W, F>(
    data: &FitData,
    tasks: &[Task],
    method: Method,
    threads: usize,
    watch: F,
) -> Result<Vec<ByCount>, FitError>
where
    W: Watch,
    F: Fn(usize) -> W + Sync,
{
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let first: Mutex<Option<FitError>> = Mutex::new(None);
    let results: Vec<Mutex<Option<Result<ByCount, FitError>>>> = tasks.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, tasks.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= tasks.len() {
                        break;
                    }
                    let done = if failed.load(Ordering::SeqCst) {
                        Err(FitError::Stopped)
                    } else {
                        let task = || grow(data, &tasks[i], method, &mut Failing { inner: watch(i), failed: &failed });
                        match catch_unwind(AssertUnwindSafe(task)) {
                            Ok(done) => done,
                            Err(panic) => {
                                let words = panic
                                    .downcast_ref::<&str>()
                                    .map(|s| s.to_string())
                                    .or_else(|| panic.downcast_ref::<String>().cloned())
                                    .unwrap_or_else(|| "a fit failed".to_owned());
                                let mut first = first.lock().unwrap_or_else(|e| e.into_inner());
                                first.get_or_insert(FitError::Failed(words.clone()));
                                failed.store(true, Ordering::SeqCst);
                                Err(FitError::Failed(words))
                            }
                        }
                    };
                    *results[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(done);
                }
            });
        }
    });
    if let Some(e) = first.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    results
        .into_iter()
        .map(|r| r.into_inner().unwrap_or_else(|e| e.into_inner()).unwrap_or(Err(FitError::Stopped)))
        .collect()
}

/// A task's watch that also stops it when another task failed.
struct Failing<'a, W> {
    inner: W,
    failed: &'a AtomicBool,
}

impl<W: Watch> Watch for Failing<'_, W> {
    fn stopped(&self) -> bool {
        self.failed.load(Ordering::SeqCst) || self.inner.stopped()
    }

    fn go_on(&mut self, n: usize) -> bool {
        self.inner.go_on(n)
    }

    fn fitted(&mut self, n: usize) {
        self.inner.fitted(n);
    }

    fn kept(&mut self, n: usize, filters: &[Filter]) -> bool {
        self.inner.kept(n, filters)
    }

    fn ended(&mut self, fitted: usize) {
        self.inner.ended(fitted);
    }
}
