//! Platform-independent core of FPS Overlay: PresentMon CSV parsing, frame statistics
//! (FPS, 1% low) and the persisted settings. Everything here builds and tests on any OS.

pub mod csv;
pub mod settings;
pub mod stats;

pub use csv::{CsvSchema, FrameMetric, FrameSample};
pub use settings::AppSettings;
pub use stats::{LowMethod, Snapshot, StatsHub};
