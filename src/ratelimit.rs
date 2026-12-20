//! The login's rate limit.
//!
//! The login takes one password with no account, so nothing else stops a client from trying candidates forever.
//! Each address gets a token bucket: five tries at once, and one more every twenty seconds.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A try costs this much of a bucket, which holds `BURST` tries.
const TOKEN: u64 = 1000;
const BURST: u64 = 5;
/// How long one try takes to come back, in milliseconds.
const REFILL_MILLIS: u64 = 20_000;
/// A bucket that nobody used for this long is dropped.
const BUCKET_TTL_MILLIS: u64 = 30 * 60 * 1000;
/// Past this many addresses the oldest state is given up rather than kept without bound.
const MAX_BUCKETS: usize = 10_000;

struct Bucket {
    /// In thousandths of a try.
    tokens: u64,
    seen: Instant,
}

struct Buckets {
    // A BTreeMap, since a client picks the keys and Rattle's HashMap has a fixed seed.
    by_address: BTreeMap<String, Bucket>,
    swept: Instant,
}

pub struct LoginLimiter {
    buckets: Mutex<Buckets>,
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl LoginLimiter {
    pub fn new() -> LoginLimiter {
        LoginLimiter { buckets: Mutex::new(Buckets { by_address: BTreeMap::new(), swept: Instant::now() }) }
    }

    /// Takes one try from `address`'s bucket; if none is left, the error is how long until one is.
    pub fn take(&self, address: &str) -> Result<(), Duration> {
        self.take_at(address, Instant::now())
    }

    fn take_at(&self, address: &str, now: Instant) -> Result<(), Duration> {
        let mut buckets = match self.buckets.lock() {
            Ok(buckets) => buckets,
            // Only a panic poisons a lock, and a panic ends the process.
            Err(_) => return Ok(()),
        };
        sweep(&mut buckets, now);
        let refill = REFILL_MILLIS;
        let full = BURST * TOKEN;
        let tokens = match buckets.by_address.get(address) {
            Some(bucket) => {
                let rested = millis(now.saturating_duration_since(bucket.seen));
                bucket.tokens.saturating_add(rested.saturating_mul(TOKEN) / refill).min(full)
            }
            None => full,
        };
        let (left, taken) = if tokens >= TOKEN { (tokens - TOKEN, Ok(())) } else { (tokens, Err(Duration::from_millis((TOKEN - tokens) * refill / TOKEN))) };
        buckets.by_address.insert(address.to_string(), Bucket { tokens: left, seen: now });
        taken
    }

    /// Gives `address` its tries back, after a login that succeeded.
    pub fn reset(&self, address: &str) {
        if let Ok(mut buckets) = self.buckets.lock() {
            buckets.by_address.remove(address);
        }
    }
}

/// Drops the buckets that rested long enough to be full again. It runs with a request, so nothing runs when nobody
/// logs in.
fn sweep(buckets: &mut Buckets, now: Instant) {
    let crowded = buckets.by_address.len() >= MAX_BUCKETS;
    if !crowded && millis(now.saturating_duration_since(buckets.swept)) < BUCKET_TTL_MILLIS {
        return;
    }
    buckets.swept = now;
    buckets.by_address.retain(|_, bucket| millis(now.saturating_duration_since(bucket.seen)) <= BUCKET_TTL_MILLIS);
    if buckets.by_address.len() >= MAX_BUCKETS {
        buckets.by_address.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_tries_then_one_every_twenty_seconds() {
        let limiter = LoginLimiter::new();
        let start = Instant::now();
        for _ in 0..5 {
            assert!(limiter.take_at("1.2.3.4", start).is_ok());
        }
        let wait = limiter.take_at("1.2.3.4", start).unwrap_err();
        assert_eq!(wait, Duration::from_secs(20));
        assert!(limiter.take_at("5.6.7.8", start).is_ok());
        // A refused try costs nothing, and what has come back by then is kept.
        assert!(limiter.take_at("1.2.3.4", start + Duration::from_secs(19)).is_err());
        assert!(limiter.take_at("1.2.3.4", start + Duration::from_secs(20)).is_ok());
        assert!(limiter.take_at("1.2.3.4", start + Duration::from_secs(20)).is_err());
        // Never more than five, however long it rests.
        let later = start + Duration::from_secs(3600);
        for _ in 0..5 {
            assert!(limiter.take_at("1.2.3.4", later).is_ok());
        }
        assert!(limiter.take_at("1.2.3.4", later).is_err());
    }

    #[test]
    fn a_success_gives_the_tries_back() {
        let limiter = LoginLimiter::new();
        let start = Instant::now();
        for _ in 0..5 {
            assert!(limiter.take_at("1.2.3.4", start).is_ok());
        }
        limiter.reset("1.2.3.4");
        assert!(limiter.take_at("1.2.3.4", start).is_ok());
    }

    #[test]
    fn idle_buckets_are_swept() {
        let limiter = LoginLimiter::new();
        let start = Instant::now();
        assert!(limiter.take_at("1.2.3.4", start).is_ok());
        assert!(limiter.take_at("5.6.7.8", start + Duration::from_secs(31 * 60)).is_ok());
        assert_eq!(limiter.buckets.lock().unwrap().by_address.len(), 1);
    }
}
