//! Parsing of the CSV that PresentMon writes to standard output.
//!
//! Columns are located by name from the header row (case-insensitively), so the parser works with
//! both the 1.x and 2.x metric sets and with columns in any order. A header row may appear again
//! at any time (for example after PresentMon restarts); it replaces the schema.

use serde::{Deserialize, Serialize};

/// Which interval is used as the frame time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FrameMetric {
    /// Time between the application's `Present()` calls: the rate the game produces frames.
    /// This is what most FPS counters show.
    #[default]
    Presents,
    /// Time between frames reaching the screen: the rate frames are actually displayed.
    Displayed,
}

/// One frame of one swap chain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSample {
    pub pid: u32,
    pub swapchain: u64,
    /// Frame time in milliseconds for the requested [`FrameMetric`].
    pub frame_ms: f64,
}

/// Column positions found in a header row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvSchema {
    columns: usize,
    app: Option<usize>,
    pid: usize,
    swapchain: Option<usize>,
    presents: Option<usize>,
    displayed: Option<usize>,
}

const PRESENT_COLUMNS: &[&str] = &["msbetweenpresents", "msbetweenappstart", "frametime"];
const DISPLAY_COLUMNS: &[&str] = &["msbetweendisplaychange", "displayedtime"];

impl CsvSchema {
    /// Reads a header row. Returns `None` if the line is not a PresentMon header (it must have a
    /// `ProcessID` column and at least one frame-time column).
    pub fn from_header(line: &str) -> Option<CsvSchema> {
        let names: Vec<String> = line
            .trim_end_matches(['\r', '\n'])
            .split(',')
            .map(|name| name.trim().to_ascii_lowercase())
            .collect();
        let find = |wanted: &str| names.iter().position(|name| name == wanted);
        let find_any = |list: &[&str]| list.iter().find_map(|wanted| find(wanted));
        let schema = CsvSchema {
            columns: names.len(),
            app: find("application"),
            pid: find("processid")?,
            swapchain: find("swapchainaddress"),
            presents: find_any(PRESENT_COLUMNS),
            displayed: find_any(DISPLAY_COLUMNS),
        };
        (schema.presents.is_some() || schema.displayed.is_some()).then_some(schema)
    }

    /// Whether `line` looks like a header row (rather than data).
    pub fn is_header(line: &str) -> bool {
        let lower = line.to_ascii_lowercase();
        lower.contains("processid") && lower.contains("application")
    }

    /// Parses one data row. Returns `None` for rows that cannot be used: malformed, or whose frame
    /// time is `NA`, zero or negative (a dropped frame in the displayed metric).
    pub fn parse(&self, line: &str, metric: FrameMetric) -> Option<FrameSample> {
        let line = line.trim_end_matches(['\r', '\n']);
        // Split without allocating: at most 64 columns are needed.
        let mut fields: [&str; 64] = [""; 64];
        let mut count = 0;
        for field in line.split(',') {
            if count == fields.len() {
                return None;
            }
            fields[count] = field;
            count += 1;
        }
        // An application name containing commas adds fields; it is the first column, so shift
        // every later column by the extra count.
        let extra = count.checked_sub(self.columns)?;
        if extra > 0 && self.app != Some(0) {
            return None;
        }
        let at = |index: usize| -> &str {
            let index = if self.app == Some(0) && index > 0 {
                index + extra
            } else {
                index
            };
            fields[index].trim()
        };

        let column = match metric {
            FrameMetric::Presents => self.presents.or(self.displayed)?,
            FrameMetric::Displayed => self.displayed.or(self.presents)?,
        };
        let frame_ms: f64 = at(column).parse().ok()?;
        if !(frame_ms.is_finite() && frame_ms > 0.0) {
            return None;
        }
        let pid: u32 = at(self.pid).parse().ok()?;
        let swapchain = self.swapchain.map_or(0, |index| parse_address(at(index)));
        Some(FrameSample {
            pid,
            swapchain,
            frame_ms,
        })
    }
}

/// Parses a swap chain address such as `0x000001F2A3B4C5D0`; anything unreadable maps to 0.
fn parse_address(text: &str) -> u64 {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    u64::from_str_radix(hex, 16).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1_HEADER: &str = "Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,Dropped,TimeInSeconds,MsInPresentAPI,MsBetweenPresents,MsBetweenDisplayChange,MsUntilRenderComplete,MsUntilDisplayed";

    #[test]
    fn reads_v1_rows() {
        let schema = CsvSchema::from_header(V1_HEADER).unwrap();
        let row = "game.exe,1234,0x000001F2A3B4C5D0,DXGI,0,0,1,Hardware: Independent Flip,0,12.5,0.1,16.667,16.5,1.0,20.0";
        let sample = schema.parse(row, FrameMetric::Presents).unwrap();
        assert_eq!(sample.pid, 1234);
        assert_eq!(sample.swapchain, 0x1F2A3B4C5D0);
        assert!((sample.frame_ms - 16.667).abs() < 1e-9);
        let shown = schema.parse(row, FrameMetric::Displayed).unwrap();
        assert!((shown.frame_ms - 16.5).abs() < 1e-9);
    }

    #[test]
    fn columns_in_any_order_and_case() {
        let schema = CsvSchema::from_header("msbetweenpresents,PROCESSID,application\r\n").unwrap();
        let sample = schema
            .parse("8.0,42,x.exe\r\n", FrameMetric::Presents)
            .unwrap();
        assert_eq!((sample.pid, sample.swapchain), (42, 0));
        assert_eq!(sample.frame_ms, 8.0);
    }

    #[test]
    fn v2_names_are_found() {
        let header = "Application,ProcessID,SwapChainAddress,PresentRuntime,MsBetweenAppStart,MsBetweenDisplayChange";
        let schema = CsvSchema::from_header(header).unwrap();
        let sample = schema
            .parse("a.exe,7,0x10,DXGI,10.0,NA", FrameMetric::Presents)
            .unwrap();
        assert_eq!(sample.frame_ms, 10.0);
    }

    #[test]
    fn na_zero_and_garbage_are_skipped() {
        let schema = CsvSchema::from_header(V1_HEADER).unwrap();
        let base = "game.exe,1,0x1,DXGI,0,0,1,Composed: Flip,0,1.0,0.1";
        assert!(
            schema
                .parse(&format!("{base},NA,NA,1,1"), FrameMetric::Presents)
                .is_none()
        );
        assert!(
            schema
                .parse(&format!("{base},16.6,0,1,1"), FrameMetric::Displayed)
                .is_none()
        );
        assert!(schema.parse("not,a,row", FrameMetric::Presents).is_none());
        assert!(schema.parse("", FrameMetric::Presents).is_none());
    }

    #[test]
    fn displayed_falls_back_to_presents() {
        let schema = CsvSchema::from_header("Application,ProcessID,MsBetweenPresents").unwrap();
        let sample = schema.parse("a.exe,3,5.0", FrameMetric::Displayed).unwrap();
        assert_eq!(sample.frame_ms, 5.0);
    }

    #[test]
    fn application_names_with_commas() {
        let schema =
            CsvSchema::from_header("Application,ProcessID,SwapChainAddress,MsBetweenPresents")
                .unwrap();
        let sample = schema
            .parse("odd,name,game.exe,99,0x2,4.0", FrameMetric::Presents)
            .unwrap();
        assert_eq!(
            (sample.pid, sample.swapchain, sample.frame_ms),
            (99, 2, 4.0)
        );
    }

    #[test]
    fn rejects_non_headers() {
        assert!(CsvSchema::from_header("hello world").is_none());
        assert!(CsvSchema::from_header("Application,ProcessID").is_none());
        assert!(CsvSchema::is_header(V1_HEADER));
        assert!(!CsvSchema::is_header("game.exe,1,0x1"));
    }
}
