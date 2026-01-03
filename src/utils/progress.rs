// Thread-safe progress tracking
//
// Provides AtomicU64-based progress counter with indicatif ProgressBar.
// Safe for concurrent updates from parallel workers.

use std::sync::atomic::{AtomicU64, Ordering};
use indicatif::ProgressBar;

/// Thread-safe progress tracker for parallel file processing.
pub struct ConcurrentProgress {
    counter: AtomicU64,
    bar: ProgressBar,
}

impl ConcurrentProgress {
    /// Creates a new concurrent progress tracker.
    ///
    /// # Arguments
    /// * `total` - Total number of items to process
    pub fn new(total: u64) -> Self {
        let bar = ProgressBar::new(total);
        bar.set_style(indicatif::ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("##-"));

        Self {
            counter: AtomicU64::new(0),
            bar,
        }
    }

    /// Increments the progress counter by one.
    ///
    /// Uses Ordering::Relaxed which is sufficient for progress tracking
    /// since we don't need strict ordering guarantees.
    pub fn inc(&self) {
        let prev = self.counter.fetch_add(1, Ordering::Relaxed);
        self.bar.set_position(prev + 1);
    }

    /// Sets a message on the progress bar.
    pub fn set_message(&self, msg: &str) {
        self.bar.set_message(msg.to_string());
    }

    /// Returns the underlying progress bar for direct manipulation.
    pub fn bar(&self) -> &ProgressBar {
        &self.bar
    }

    /// Finishes the progress bar.
    pub fn finish(&self) {
        self.bar.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::sync::Arc;

    #[test]
    fn test_concurrent_progress_single_thread() {
        let progress = ConcurrentProgress::new(10);
        assert_eq!(progress.counter.load(Ordering::Relaxed), 0);

        progress.inc();
        assert_eq!(progress.counter.load(Ordering::Relaxed), 1);

        progress.inc();
        progress.inc();
        assert_eq!(progress.counter.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn test_concurrent_progress_multi_thread() {
        let progress = Arc::new(ConcurrentProgress::new(100));
        let mut handles = vec![];

        // Spawn 10 threads, each incrementing 10 times
        for _ in 0..10 {
            let progress_clone = Arc::clone(&progress);
            let handle = thread::spawn(move || {
                for _ in 0..10 {
                    progress_clone.inc();
                }
            });
            handles.push(handle);
        }

        // Wait for all threads to complete
        for handle in handles {
            handle.join().unwrap();
        }

        // Should have incremented 100 times total
        assert_eq!(progress.counter.load(Ordering::Relaxed), 100);
    }

    #[test]
    fn test_concurrent_progress_set_message() {
        let progress = ConcurrentProgress::new(10);
        progress.set_message("Processing files");
        // Message setting doesn't panic - visual verification would be manual
        progress.inc();
    }
}
