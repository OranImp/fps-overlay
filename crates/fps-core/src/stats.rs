//! Frame statistics: current FPS and 1% low per process.
//!
//! Each swap chain keeps the frame times of the statistics window (by default the last 10 s of
//! frames, measured on the frames' own timeline rather than on arrival time, so delays in the
//! pipe from PresentMon do not distort the numbers). A process may present through several swap
//! chains, such as a launcher overlay; the busiest one in the last second is reported.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::csv::FrameSample;

/// How the 1% low is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LowMethod {
    /// Average frame time of the slowest 1% of frames, as FPS (CapFrameX "1% low average",
    /// RTSS/MSI Afterburner "1% low").
    #[default]
    AverageWorst,
    /// The 99th percentile frame time, as FPS ("P1").
    Percentile,
}

/// What the overlay shows for one process.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Snapshot {
    /// Frames per second over the last second.
    pub fps: f64,
    /// 1% low over the statistics window; `None` with fewer than two frames.
    pub low1: Option<f64>,
    /// Average frame time over the last second, in milliseconds.
    pub frame_ms: f64,
    /// Frames in the statistics window.
    pub frames: usize,
    pub swapchain: u64,
}

/// The span the current FPS is measured over.
const FPS_SPAN_MS: f64 = 1000.0;
/// Upper bound of frames kept per swap chain (60 s at 2000 FPS).
const MAX_FRAMES: usize = 120_000;

#[derive(Debug, Default)]
struct Chain {
    frames: VecDeque<f32>,
    total_ms: f64,
    /// Arrival time of the last frame, in the caller's clock.
    last_seen_ms: u64,
}

impl Chain {
    fn push(&mut self, frame_ms: f64, window_ms: f64, now_ms: u64) {
        self.frames.push_back(frame_ms as f32);
        self.total_ms += frame_ms;
        self.last_seen_ms = now_ms;
        self.trim(window_ms);
    }

    fn trim(&mut self, window_ms: f64) {
        while self.frames.len() > 1 && (self.total_ms > window_ms || self.frames.len() > MAX_FRAMES)
        {
            if let Some(front) = self.frames.pop_front() {
                self.total_ms -= f64::from(front);
            }
        }
        if self.frames.len() <= 1 {
            // Re-anchor the running sum so rounding never accumulates.
            self.total_ms = self.frames.iter().map(|&ms| f64::from(ms)).sum();
        }
    }

    /// Frames and their summed time over the last [`FPS_SPAN_MS`].
    fn recent(&self) -> (usize, f64) {
        let mut count = 0;
        let mut elapsed = 0.0;
        for &ms in self.frames.iter().rev() {
            count += 1;
            elapsed += f64::from(ms);
            if elapsed >= FPS_SPAN_MS {
                break;
            }
        }
        (count, elapsed)
    }
}

/// Statistics of every process PresentMon reports.
#[derive(Debug)]
pub struct StatsHub {
    procs: HashMap<u32, HashMap<u64, Chain>>,
    window_ms: f64,
    scratch: Vec<f32>,
}

impl StatsHub {
    /// A hub whose 1% low covers the last `window_secs` seconds of frames.
    pub fn new(window_secs: u32) -> StatsHub {
        StatsHub {
            procs: HashMap::new(),
            window_ms: f64::from(window_secs.max(1)) * 1000.0,
            scratch: Vec::new(),
        }
    }

    /// Changes the statistics window; a shorter window drops older frames at once.
    pub fn set_window_secs(&mut self, window_secs: u32) {
        self.window_ms = f64::from(window_secs.max(1)) * 1000.0;
        let window_ms = self.window_ms;
        for chain in self.procs.values_mut().flat_map(HashMap::values_mut) {
            chain.trim(window_ms);
        }
    }

    /// Adds a frame that arrived at `now_ms` (any monotonic clock in milliseconds).
    pub fn push(&mut self, sample: FrameSample, now_ms: u64) {
        let window_ms = self.window_ms;
        self.procs
            .entry(sample.pid)
            .or_default()
            .entry(sample.swapchain)
            .or_default()
            .push(sample.frame_ms, window_ms, now_ms);
    }

    /// Drops every frame of `pid` (so a new measurement starts from scratch).
    pub fn reset(&mut self, pid: u32) {
        self.procs.remove(&pid);
    }

    /// Forgets swap chains that have shown nothing for `idle_ms`, and processes left without any.
    pub fn prune(&mut self, now_ms: u64, idle_ms: u64) {
        self.procs.retain(|_, chains| {
            chains.retain(|_, chain| now_ms.saturating_sub(chain.last_seen_ms) <= idle_ms);
            !chains.is_empty()
        });
    }

    /// Whether `pid` has had a frame within `stale_ms` of `now_ms`.
    pub fn is_active(&self, pid: u32, now_ms: u64, stale_ms: u64) -> bool {
        self.procs.get(&pid).is_some_and(|chains| {
            chains
                .values()
                .any(|chain| now_ms.saturating_sub(chain.last_seen_ms) <= stale_ms)
        })
    }

    /// The statistics of `pid`'s busiest swap chain, or `None` if it has shown no frame within
    /// `stale_ms` of `now_ms`.
    pub fn snapshot(
        &mut self,
        pid: u32,
        now_ms: u64,
        method: LowMethod,
        stale_ms: u64,
    ) -> Option<Snapshot> {
        let chains = self.procs.get(&pid)?;
        let (&swapchain, chain) = chains
            .iter()
            .filter(|(_, chain)| now_ms.saturating_sub(chain.last_seen_ms) <= stale_ms)
            .max_by_key(|(_, chain)| chain.recent().0)?;
        let (count, elapsed) = chain.recent();
        if count == 0 || elapsed <= 0.0 {
            return None;
        }
        self.scratch.clear();
        self.scratch.extend(chain.frames.iter().copied());
        Some(Snapshot {
            fps: count as f64 * 1000.0 / elapsed,
            low1: low_fps(&mut self.scratch, method),
            frame_ms: elapsed / count as f64,
            frames: chain.frames.len(),
            swapchain,
        })
    }
}

/// The 1% low of `frames` (frame times in ms) as FPS. Reorders `frames`.
pub fn low_fps(frames: &mut [f32], method: LowMethod) -> Option<f64> {
    let n = frames.len();
    if n < 2 {
        return None;
    }
    let slow_first = |a: &f32, b: &f32| b.total_cmp(a);
    let worst_ms = match method {
        LowMethod::AverageWorst => {
            let k = n.div_ceil(100).max(1);
            if k < n {
                frames.select_nth_unstable_by(k - 1, slow_first);
            }
            frames[..k].iter().map(|&ms| f64::from(ms)).sum::<f64>() / k as f64
        }
        LowMethod::Percentile => {
            // 1% of frames are at least this slow: the k-th slowest frame.
            let k = n.div_ceil(100).max(1);
            let (_, nth, _) = frames.select_nth_unstable_by(k - 1, slow_first);
            f64::from(*nth)
        }
    };
    (worst_ms > 0.0).then(|| 1000.0 / worst_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(pid: u32, swapchain: u64, frame_ms: f64) -> FrameSample {
        FrameSample {
            pid,
            swapchain,
            frame_ms,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.05
    }

    #[test]
    fn steady_60_fps() {
        let mut hub = StatsHub::new(10);
        for i in 0..600 {
            hub.push(sample(1, 1, 1000.0 / 60.0), i);
        }
        let snap = hub.snapshot(1, 600, LowMethod::AverageWorst, 1000).unwrap();
        assert!(close(snap.fps, 60.0), "{snap:?}");
        assert!(close(snap.low1.unwrap(), 60.0), "{snap:?}");
        assert!(close(snap.frame_ms, 16.667), "{snap:?}");
    }

    #[test]
    fn one_percent_low_average_of_worst() {
        // 1000 frames: 990 at 10 ms and 10 stutters at 50 ms. The slowest 1% (10 frames) average
        // 50 ms, so the 1% low is 20 FPS.
        let mut frames: Vec<f32> = vec![10.0; 990];
        frames.extend([50.0; 10]);
        assert!(close(
            low_fps(&mut frames, LowMethod::AverageWorst).unwrap(),
            20.0
        ));
    }

    #[test]
    fn one_percent_low_mixed_worst() {
        // 200 frames: the slowest 2 are 40 ms and 20 ms, averaging 30 ms (33.3 FPS).
        let mut frames: Vec<f32> = vec![5.0; 198];
        frames.extend([40.0, 20.0]);
        assert!(close(
            low_fps(&mut frames, LowMethod::AverageWorst).unwrap(),
            33.333
        ));
        // Percentile: the 2nd slowest frame, 20 ms (50 FPS).
        assert!(close(
            low_fps(&mut frames, LowMethod::Percentile).unwrap(),
            50.0
        ));
    }

    #[test]
    fn tiny_samples() {
        assert_eq!(low_fps(&mut [], LowMethod::AverageWorst), None);
        assert_eq!(low_fps(&mut [10.0], LowMethod::AverageWorst), None);
        assert!(close(
            low_fps(&mut [10.0, 20.0], LowMethod::AverageWorst).unwrap(),
            50.0
        ));
    }

    #[test]
    fn window_keeps_only_recent_frames() {
        let mut hub = StatsHub::new(1);
        // 3 s at 100 FPS, with a stutter in the first second only.
        hub.push(sample(1, 1, 200.0), 0);
        for i in 0..300 {
            hub.push(sample(1, 1, 10.0), i);
        }
        let snap = hub.snapshot(1, 300, LowMethod::AverageWorst, 1000).unwrap();
        assert!(snap.frames <= 101, "{snap:?}");
        assert!(
            close(snap.low1.unwrap(), 100.0),
            "the stutter left the window: {snap:?}"
        );
        assert!(close(snap.fps, 100.0));
    }

    #[test]
    fn shrinking_the_window_trims() {
        let mut hub = StatsHub::new(10);
        for i in 0..1000 {
            hub.push(sample(1, 1, 10.0), i);
        }
        assert_eq!(
            hub.snapshot(1, 1000, LowMethod::AverageWorst, 1000)
                .unwrap()
                .frames,
            1000
        );
        hub.set_window_secs(5);
        assert!(
            hub.snapshot(1, 1000, LowMethod::AverageWorst, 1000)
                .unwrap()
                .frames
                <= 501
        );
    }

    #[test]
    fn busiest_swapchain_wins() {
        let mut hub = StatsHub::new(10);
        for i in 0..100 {
            hub.push(sample(1, 0xA, 10.0), i); // 100 FPS
        }
        for i in 0..10 {
            hub.push(sample(1, 0xB, 100.0), i); // 10 FPS launcher overlay
        }
        let snap = hub.snapshot(1, 100, LowMethod::AverageWorst, 1000).unwrap();
        assert_eq!(snap.swapchain, 0xA);
        assert!(close(snap.fps, 100.0));
    }

    #[test]
    fn stale_and_unknown_processes() {
        let mut hub = StatsHub::new(10);
        hub.push(sample(7, 1, 16.0), 1_000);
        hub.push(sample(7, 1, 16.0), 1_000);
        assert!(
            hub.snapshot(8, 1_000, LowMethod::AverageWorst, 1000)
                .is_none()
        );
        assert!(
            hub.snapshot(7, 1_500, LowMethod::AverageWorst, 1000)
                .is_some()
        );
        assert!(hub.is_active(7, 1_500, 1000));
        assert!(
            hub.snapshot(7, 3_000, LowMethod::AverageWorst, 1000)
                .is_none()
        );
        assert!(!hub.is_active(7, 3_000, 1000));
        hub.prune(3_000, 1000);
        assert!(hub.procs.is_empty());
    }

    #[test]
    fn reset_forgets_a_process() {
        let mut hub = StatsHub::new(10);
        hub.push(sample(7, 1, 16.0), 0);
        hub.reset(7);
        assert!(hub.snapshot(7, 0, LowMethod::AverageWorst, 1000).is_none());
    }
}
