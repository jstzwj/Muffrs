//! Performance & diagnostic helpers — mirrors `G:\github\Muffin\src\diagnostics\`.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, Default)]
pub struct ParseMetrics {
    pub parse_duration: Duration,
    pub block_count: usize,
    pub byte_len: usize,
}

pub struct ScopedTimer {
    start: Instant,
}

impl ScopedTimer {
    pub fn start() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }
}
