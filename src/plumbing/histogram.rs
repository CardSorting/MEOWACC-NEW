// [LAYER: PLUMBING]
//! Fixed-memory, O(1) mergeable log-linear HDR latency histogram (`0 ms`..`3_600_000 ms`).
//!
//! Uses 22 powers-of-two octaves with 8 linear sub-buckets per octave (176 buckets = 1.4 KiB),
//! giving <= 12.5% worst-case relative error across 6+ orders of magnitude with zero heap growth.

use serde::{Deserialize, Serialize};

const SUB_BUCKET_BITS: u32 = 3; // 8 linear sub-buckets per octave
const SUB_BUCKETS: usize = 1 << SUB_BUCKET_BITS;
const NUM_OCTAVES: usize = 22; // covers up to ~4_194_304 ms (~69 minutes)
const TOTAL_BUCKETS: usize = NUM_OCTAVES * SUB_BUCKETS;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct LatencyPercentiles {
    pub count: u64,
    pub min_ms: u64,
    pub p50_ms: u64,
    pub p90_ms: u64,
    pub p95_ms: u64,
    pub p99_ms: u64,
    pub max_ms: u64,
    pub mean_ms: f64,
}

#[derive(Debug, Clone)]
pub struct HdrHistogram {
    buckets: [u64; TOTAL_BUCKETS],
    count: u64,
    sum: u128,
    min: u64,
    max: u64,
}

impl Default for HdrHistogram {
    fn default() -> Self {
        Self::new()
    }
}

impl HdrHistogram {
    pub fn new() -> Self {
        Self {
            buckets: [0u64; TOTAL_BUCKETS],
            count: 0,
            sum: 0,
            min: u64::MAX,
            max: 0,
        }
    }

    #[inline]
    fn bucket_index(value: u64) -> usize {
        if value < SUB_BUCKETS as u64 {
            return value as usize;
        }
        let highest_bit = 63 - value.leading_zeros();
        let octave = (highest_bit - SUB_BUCKET_BITS) as usize + 1;
        if octave >= NUM_OCTAVES {
            return TOTAL_BUCKETS - 1;
        }
        let shift = highest_bit - SUB_BUCKET_BITS;
        let sub = ((value >> shift) as usize) & (SUB_BUCKETS - 1);
        octave * SUB_BUCKETS + sub
    }

    #[inline]
    fn bucket_upper_bound(index: usize) -> u64 {
        if index < SUB_BUCKETS {
            return index as u64;
        }
        let octave = index / SUB_BUCKETS;
        let sub = (index % SUB_BUCKETS) as u64;
        let shift = (octave - 1) as u32;
        ((SUB_BUCKETS as u64 + sub + 1) << shift).saturating_sub(1)
    }

    pub fn record(&mut self, value_ms: u64) {
        let idx = Self::bucket_index(value_ms);
        self.buckets[idx] = self.buckets[idx].saturating_add(1);
        self.count = self.count.saturating_add(1);
        self.sum = self.sum.saturating_add(value_ms as u128);
        if value_ms < self.min {
            self.min = value_ms;
        }
        if value_ms > self.max {
            self.max = value_ms;
        }
    }

    pub fn merge(&mut self, other: &Self) {
        if other.count == 0 {
            return;
        }
        for i in 0..TOTAL_BUCKETS {
            self.buckets[i] = self.buckets[i].saturating_add(other.buckets[i]);
        }
        self.count = self.count.saturating_add(other.count);
        self.sum = self.sum.saturating_add(other.sum);
        if other.min < self.min {
            self.min = other.min;
        }
        if other.max > self.max {
            self.max = other.max;
        }
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn percentile(&self, p: f64) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let clamped = p.clamp(0.0, 100.0);
        let rank = ((clamped / 100.0) * (self.count as f64)).ceil().max(1.0) as u64;
        let mut cumulative = 0u64;
        for (idx, &c) in self.buckets.iter().enumerate() {
            cumulative = cumulative.saturating_add(c);
            if cumulative >= rank {
                return Self::bucket_upper_bound(idx).min(self.max).max(self.min);
            }
        }
        self.max
    }

    pub fn snapshot(&self) -> LatencyPercentiles {
        if self.count == 0 {
            return LatencyPercentiles::default();
        }
        LatencyPercentiles {
            count: self.count,
            min_ms: self.min,
            p50_ms: self.percentile(50.0),
            p90_ms: self.percentile(90.0),
            p95_ms: self.percentile(95.0),
            p99_ms: self.percentile(99.0),
            max_ms: self.max,
            mean_ms: (self.sum as f64) / (self.count as f64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_histogram_tracks_percentiles_and_merges() {
        let mut h1 = HdrHistogram::new();
        let mut h2 = HdrHistogram::new();
        for ms in 1..=500 {
            h1.record(ms);
        }
        for ms in 501..=1000 {
            h2.record(ms);
        }
        h1.merge(&h2);
        let snap = h1.snapshot();
        assert_eq!(snap.count, 1000);
        assert_eq!(snap.min_ms, 1);
        assert_eq!(snap.max_ms, 1000);
        assert!((480..=560).contains(&snap.p50_ms), "p50={}", snap.p50_ms);
        assert!((920..=1000).contains(&snap.p95_ms), "p95={}", snap.p95_ms);
        assert!((970..=1000).contains(&snap.p99_ms), "p99={}", snap.p99_ms);
    }
}
