use std::{array, time};
use serde::Serialize;

const MINUTES: usize = 1440; // 24h

#[derive(Serialize, Debug)]
pub struct DataPoint {
    pub t: i64,  // epoch milliseconds
    pub v: Option<f64>,
}

fn epoch_minutes() -> i64 {
    let now = time::SystemTime::now();
    now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 / 60
}

struct TimeBucket {
    sum: f64,
    count: u32,
    min: f64,
    max: f64,
}

impl TimeBucket {
    fn empty() -> Self {
        Self {
            sum: 0.0,
            count: 0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
        }
    }
}

pub struct ProbeData {
    pub latest: Option<f32>,
    data: [TimeBucket; MINUTES],
    head: usize,
    current: i64,
}

impl ProbeData {
    pub fn new() -> Self {
        Self {
            latest: None,
            data: array::from_fn(|_| TimeBucket::empty()),
            head: 0,
            current: epoch_minutes(),
        }
    }

    fn advance_current(&mut self) {
        let now = epoch_minutes();
        let steps = (now - self.current).clamp(0, MINUTES as i64) as usize;

        for _ in 0..steps {
            // advance along the circular buffer one step at a time
            // reinitialising to an empty bucket. modulo to wrap around
            // the circle at the end.
            self.head = (self.head + 1) % MINUTES;
            self.data[self.head] = TimeBucket::empty();
        }

        self.current = now;
    }

    pub fn update(&mut self, value: f32) {
        let now = epoch_minutes();

        if now != self.current {
            self.advance_current();
        }

        self.latest = Some(value);

        let bucket = &mut self.data[self.head];
        bucket.sum += value as f64;
        bucket.count += 1;
        bucket.min = bucket.min.min(value as f64);
        bucket.max = bucket.max.max(value as f64);
    }

    pub fn clear_latest(&mut self) {
        self.latest = None;
    }

    pub fn avg_over_mins(&self, minutes: usize) -> Option<f64> {
        let mut sum = 0.0;
        let mut count = 0;

        // iterator clamped down to array length.
        // can't ask for average over longer than we have stored.
        for i in 0..minutes.min(MINUTES) {
            let idx = (self.head + MINUTES - i) % MINUTES;
            let bucket = &self.data[idx];
            sum += bucket.sum;
            count += bucket.count;
        }

        (count > 0).then(|| sum / count as f64)
    }

    pub fn history(&self, minutes: usize, bucket_size: usize) -> Vec<DataPoint> {
        let bucket_size = bucket_size.max(1);
        let total_minutes = minutes.min(MINUTES);
        let buckets = total_minutes / bucket_size;
        let mut result = Vec::with_capacity(buckets);

        for i in (0..buckets).rev() {
            let mut sum = 0.0;
            let mut count = 0;
            for j in 0..bucket_size {
                let offset_from_head = i * bucket_size + j;
                let idx = (self.head + MINUTES - offset_from_head) % MINUTES;
                let bucket = &self.data[idx];
                sum += bucket.sum;
                count += bucket.count;
            }

            let epoch_min = self.current - (i * bucket_size) as i64;
            let v = if count > 0 {
                Some(sum / count as f64)
            } else {
                None
            };

            result.push(DataPoint { t: epoch_min * 60 * 1000, v });
        }

        result
    }

    #[cfg(test)]
    fn advance_by(&mut self, minutes: i64) {
        self.current -= minutes;
        self.advance_current();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_update() {
        let mut probe = ProbeData::new();
        probe.update(25.0);

        assert_eq!(probe.latest, Some(25.0));
        assert_eq!(probe.avg_over_mins(1), Some(25.0));
    }

    #[test]
    fn test_multiple_updates_same_bucket() {
        let mut probe = ProbeData::new();
        probe.update(20.0);
        probe.update(30.0);

        assert_eq!(probe.latest, Some(30.0));
        assert_eq!(probe.avg_over_mins(1), Some(25.0));
    }

    #[test]
    fn test_empty_returns_none() {
        let probe = ProbeData::new();
        assert_eq!(probe.avg_over_mins(1), None);
        assert_eq!(probe.avg_over_mins(60), None);
    }

    #[test]
    fn test_clear_latest() {
        let mut probe = ProbeData::new();
        probe.update(25.0);
        probe.clear_latest();

        assert_eq!(probe.latest, None);
        // aggregate data should still be there
        assert_eq!(probe.avg_over_mins(1), Some(25.0));
    }

    #[test]
    fn test_advance_update() {
        let mut probe = ProbeData::new();
        probe.update(20.0);
        probe.advance_by(1);
        probe.update(30.0);

        // minute 0: 20, minute 1: 30
        assert_eq!(probe.avg_over_mins(1), Some(30.0));
        assert_eq!(probe.avg_over_mins(2), Some(25.0));
    }

    #[test]
    fn test_avg_over_multiple_minutes() {
        let mut probe = ProbeData::new();

        // add 10, 20, 30 across three minutes
        probe.update(10.0);
        probe.advance_by(1);
        probe.update(20.0);
        probe.advance_by(1);
        probe.update(30.0);

        assert_eq!(probe.avg_over_mins(1), Some(30.0));
        assert_eq!(probe.avg_over_mins(2), Some(25.0));
        assert_eq!(probe.avg_over_mins(3), Some(20.0));
    }

    #[test]
    fn test_circular_wrap() {
        let mut probe = ProbeData::new();
        probe.update(100.0);

        // advance past the buffer size
        probe.advance_by(MINUTES as i64 + 5);
        probe.update(50.0);

        assert_eq!(probe.avg_over_mins(MINUTES), Some(50.0));
    }

    #[test]
    fn test_avg_clamped_to_buffer_size() {
        let mut probe = ProbeData::new();
        probe.update(25.0);

        // asking for more than buffer size should still work
        assert_eq!(probe.avg_over_mins(MINUTES + 100), Some(25.0));
    }

    #[test]
    fn test_history_no_downsampling() {
        let mut probe = ProbeData::new();
        probe.update(10.0);
        probe.advance_by(1);
        probe.update(20.0);
        probe.advance_by(1);
        probe.update(30.0);

        let history = probe.history(3, 1);
        assert_eq!(history.len(), 3);
        // chronological order: oldest first
        assert_eq!(history[0].v, Some(10.0));
        assert_eq!(history[1].v, Some(20.0));
        assert_eq!(history[2].v, Some(30.0));
    }

    #[test]
    fn test_history_with_downsampling() {
        let mut probe = ProbeData::new();

        // add data across 4 minutes: 10, 20, 30, 40
        probe.update(10.0);
        probe.advance_by(1);
        probe.update(20.0);
        probe.advance_by(1);
        probe.update(30.0);
        probe.advance_by(1);
        probe.update(40.0);

        // request 4 minutes with bucket_size=2 -> 2 buckets
        let history = probe.history(4, 2);
        assert_eq!(history.len(), 2);
        // bucket 0 (oldest): minutes 2-3 ago -> avg(10, 20) = 15
        // bucket 1 (newest): minutes 0-1 ago -> avg(30, 40) = 35
        assert_eq!(history[0].v, Some(15.0));
        assert_eq!(history[1].v, Some(35.0));
    }

    #[test]
    fn test_history_empty_buckets() {
        let mut probe = ProbeData::new();
        probe.update(25.0);
        probe.advance_by(2); // skip a minute

        let history = probe.history(3, 1);
        assert_eq!(history.len(), 3);
        assert_eq!(history[0].v, Some(25.0)); // oldest has data
        assert_eq!(history[1].v, None);       // empty
        assert_eq!(history[2].v, None);       // empty (current, no update)
    }

    #[test]
    fn test_history_clamped_to_buffer() {
        let mut probe = ProbeData::new();
        probe.update(25.0);

        // request more than buffer with bucket_size > 1
        // should not overflow or read stale data
        let history = probe.history(MINUTES + 100, 2);
        assert_eq!(history.len(), MINUTES / 2);
    }

    #[test]
    fn test_history_timestamps_chronological() {
        let mut probe = ProbeData::new();
        probe.update(10.0);
        probe.advance_by(1);
        probe.update(20.0);

        let history = probe.history(2, 1);
        assert_eq!(history.len(), 2);
        // timestamps should be increasing (oldest to newest)
        assert!(history[0].t < history[1].t);
    }
}
