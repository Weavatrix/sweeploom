//! Ring walks that do not clone every slot.

use crate::{CpuSummary, Ring, Sample};

/// CPU summary read from the rings. Does not clone their slots.
#[must_use]
pub fn summarize_rings(fast: &Ring<Sample>, slow: &Ring<Sample>) -> CpuSummary {
    let now_ms = fast.recent(0).map(|item| item.at_unix_ms).unwrap_or(0);
    CpuSummary {
        now: fast.recent(0).map(|item| item.cpu_percent).unwrap_or(0.0),
        peak: max_cpu(fast),
        avg_5m: ring_avg(fast, now_ms, 5 * 60 * 1000, 2 * 60 * 1000),
        avg_1h: ring_avg(slow, now_ms, 60 * 60 * 1000, 20 * 60 * 1000),
        fast_samples: fast.len(),
    }
}

/// Peak resident memory in the ring. Zero before the first sample.
#[must_use]
pub fn peak_rss(ring: &Ring<Sample>) -> u64 {
    let mut peak = 0_u64;
    let mut back = 0_usize;
    while let Some(sample) = ring.recent(back) {
        peak = peak.max(sample.rss_bytes);
        back += 1;
    }
    peak
}

/// Newest `n` CPU points, oldest of that tail first.
#[must_use]
pub fn spark_tail(ring: &Ring<Sample>, n: usize) -> Vec<f32> {
    let take = n.min(ring.len());
    let mut out = Vec::with_capacity(take);
    for step in 0..take {
        if let Some(sample) = ring.recent(take - 1 - step) {
            out.push(sample.cpu_percent);
        }
    }
    out
}

fn max_cpu(ring: &Ring<Sample>) -> f32 {
    let mut peak = 0.0_f32;
    let mut back = 0_usize;
    while let Some(sample) = ring.recent(back) {
        peak = peak.max(sample.cpu_percent);
        back += 1;
    }
    peak
}

/// Newest samples are walked first. Rings are pushed in time order.
fn ring_avg(ring: &Ring<Sample>, now_ms: u64, window_ms: u64, min_span_ms: u64) -> Option<f32> {
    let start = now_ms.saturating_sub(window_ms);
    let mut count = 0_usize;
    let mut sum = 0.0_f32;
    let mut newest = 0_u64;
    let mut oldest = 0_u64;
    let mut back = 0_usize;
    while let Some(sample) = ring.recent(back) {
        if sample.at_unix_ms < start {
            break;
        }
        if count == 0 {
            newest = sample.at_unix_ms;
        }
        oldest = sample.at_unix_ms;
        sum += sample.cpu_percent;
        count += 1;
        back += 1;
    }
    if count < 2 || newest.saturating_sub(oldest) < min_span_ms {
        return None;
    }
    Some(sum / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::summarize_cpu;

    fn sample(at: u64, cpu: f32) -> Sample {
        Sample {
            at_unix_ms: at,
            cpu_percent: cpu,
            rss_bytes: 1,
        }
    }

    #[test]
    fn summarize_rings_matches_slices() {
        let mut fast = Ring::new(8);
        let mut slow = Ring::new(8);
        for (at, cpu) in [(0_u64, 10.0), (60_000, 20.0), (120_000, 30.0)] {
            fast.push(sample(at, cpu));
        }
        slow.push(sample(0, 4.0));
        let from_ring = summarize_rings(&fast, &slow);
        let from_slice = summarize_cpu(&fast.chrono(), &slow.chrono(), 120_000);
        assert_eq!(from_ring, from_slice);
        assert_eq!(from_ring.avg_5m, Some(20.0));
        assert_eq!(from_ring.avg_1h, None);
        assert_eq!(spark_tail(&fast, 40), vec![10.0, 20.0, 30.0]);
        assert_eq!(peak_rss(&fast), 1);
    }
}
