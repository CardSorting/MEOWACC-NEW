// [LAYER: INFRASTRUCTURE]
//! Local sliding-window rate-limit coordinator adapter.

use std::time::Duration;

use crate::domain::{IRateLimitCoordinator, RateLimitDecision};
use crate::plumbing::SlidingWindowRateLimiter;

#[derive(Debug)]
pub struct LocalRateLimitCoordinator {
    limiter: SlidingWindowRateLimiter,
}

impl LocalRateLimitCoordinator {
    pub fn new(window: Duration, max_requests: usize) -> Self {
        Self {
            limiter: SlidingWindowRateLimiter::new(window, max_requests),
        }
    }
}

impl IRateLimitCoordinator for LocalRateLimitCoordinator {
    fn check_rate_limit(&self, key: &str) -> RateLimitDecision {
        let (allowed, remaining, retry_after_secs) = self.limiter.check_and_record(key);
        RateLimitDecision {
            allowed,
            remaining,
            retry_after_secs,
        }
    }
}
