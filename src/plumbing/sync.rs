// [LAYER: PLUMBING]
//! Poison-resilient synchronization primitives, striped lock pools, and bounded sliding-window rate limiters.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};

/// Thread-safe, task-fair, poison-free wrapper around `Arc<parking_lot::RwLock<T>>`.
#[derive(Debug)]
pub struct SharedState<T> {
    inner: Arc<RwLock<T>>,
}

impl<T: Default> Default for SharedState<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T> Clone for SharedState<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<T> SharedState<T> {
    pub fn new(value: T) -> Self {
        Self {
            inner: Arc::new(RwLock::new(value)),
        }
    }

    pub fn read(&self) -> RwLockReadGuard<'_, T> {
        self.inner.read()
    }

    pub fn write(&self) -> RwLockWriteGuard<'_, T> {
        self.inner.write()
    }
}

/// Fixed-size, bounded-memory striped mutex table indexed by key FNV-1a hash.
#[derive(Debug)]
pub struct StripedLocks<const N: usize> {
    stripes: Vec<Mutex<()>>,
}

impl<const N: usize> Default for StripedLocks<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> StripedLocks<N> {
    pub fn new() -> Self {
        let count = N.max(1);
        let mut stripes = Vec::with_capacity(count);
        for _ in 0..count {
            stripes.push(Mutex::new(()));
        }
        Self { stripes }
    }

    fn stripe_index(&self, key: &str) -> usize {
        let mut h: u64 = 0xcbf29ce484222325;
        for &b in key.as_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        (h as usize) % self.stripes.len()
    }

    pub fn lock_key(&self, key: &str) -> MutexGuard<'_, ()> {
        let idx = self.stripe_index(key);
        self.stripes[idx]
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Bounded-memory sliding-window rate limiter keyed by client IP or principal.
#[derive(Debug)]
pub struct SlidingWindowRateLimiter {
    window: Duration,
    max_requests: usize,
    buckets: SharedState<HashMap<String, VecDeque<Instant>>>,
}

impl SlidingWindowRateLimiter {
    pub fn new(window: Duration, max_requests: usize) -> Self {
        Self {
            window,
            max_requests: max_requests.max(1),
            buckets: SharedState::new(HashMap::new()),
        }
    }

    /// Returns `(allowed, remaining, retry_after_secs)`.
    pub fn check_and_record(&self, key: &str) -> (bool, usize, u64) {
        let now = Instant::now();
        let cutoff = now.checked_sub(self.window).unwrap_or(now);
        let mut map = self.buckets.write();
        if map.len() > 8192 {
            map.retain(|_, q| q.back().is_some_and(|ts| *ts >= cutoff));
        }
        let queue = map.entry(key.to_string()).or_default();
        while queue.front().is_some_and(|ts| *ts < cutoff) {
            queue.pop_front();
        }
        if queue.len() >= self.max_requests {
            let retry = queue
                .front()
                .map(|oldest| {
                    self.window
                        .saturating_sub(now.saturating_duration_since(*oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return (false, 0, retry);
        }
        queue.push_back(now);
        let remaining = self.max_requests.saturating_sub(queue.len());
        (true, remaining, 0)
    }
}
