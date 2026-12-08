//! Frame times from PresentMon, run as a hidden child process that writes CSV to a pipe.
//!
//! PresentMon (Intel, MIT) reads the graphics stack's Event Tracing for Windows events: nothing is
//! injected into the game, so anti-cheat software has nothing to object to. It records every
//! process; the statistics are kept per process and the app picks the target's.

use std::io::{BufRead, BufReader, Read};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fps_core::{CsvSchema, FrameMetric, StatsHub};
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, ControlTraceW, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_PROPERTIES,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::core::{HSTRING, PCWSTR};

use crate::app::now_ms;
use crate::platform::CaptureStatus;

pub const PRESENTMON_FILE: &str = "PresentMon-2.6.1-x64.exe";
/// SHA-256 of the official PresentMon 2.6.1 release; anything else is not run with our rights.
const PRESENTMON_SHA256: &str = "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
const SESSION: &str = "FpsOverlay";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The preferred arguments: 1.x column names, no input or GPU tracking (less overhead).
const FULL_ARGS: &[&str] = &[
    "--output_stdout",
    "--no_console_stats",
    "--v1_metrics",
    "--stop_existing_session",
    "--session_name",
    SESSION,
    "--exclude",
    "dwm.exe",
    "--no_track_input",
    "--no_track_gpu",
];
/// Only the essentials, in case a future PresentMon rejects one of the optional switches.
const MINIMAL_ARGS: &[&str] = &[
    "--output_stdout",
    "--stop_existing_session",
    "--session_name",
    SESSION,
];

struct Shared {
    status: Mutex<CaptureStatus>,
    child: Mutex<Option<Child>>,
    stop: AtomicBool,
    metric: AtomicU8,
}

pub struct Capture {
    shared: Arc<Shared>,
}

fn metric_code(metric: FrameMetric) -> u8 {
    match metric {
        FrameMetric::Presents => 0,
        FrameMetric::Displayed => 1,
    }
}

impl Capture {
    pub fn start(stats: Arc<Mutex<StatsHub>>, metric: FrameMetric) -> Capture {
        let shared = Arc::new(Shared {
            status: Mutex::new(CaptureStatus::Starting),
            child: Mutex::new(None),
            stop: AtomicBool::new(false),
            metric: AtomicU8::new(metric_code(metric)),
        });
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("presentmon".into())
            .spawn(move || supervise(&worker, &stats))
            .ok();
        Capture { shared }
    }

    pub fn status(&self) -> CaptureStatus {
        self.shared
            .status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(CaptureStatus::Starting)
    }

    pub fn set_metric(&self, metric: FrameMetric) {
        self.shared
            .metric
            .store(metric_code(metric), Ordering::Relaxed);
    }

    /// Ends PresentMon and its tracing session.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Ok(mut child) = self.shared.child.lock()
            && let Some(mut child) = child.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        stop_trace_session(SESSION);
    }
}

fn set_status(shared: &Shared, status: CaptureStatus) {
    if let Ok(mut current) = shared.status.lock() {
        *current = status;
    }
}

fn presentmon_path() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [PRESENTMON_FILE, "PresentMon.exe"]
        .iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file())
}

fn verify(path: &PathBuf) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("无法读取 PresentMon：{e}"))?;
    let digest = Sha256::digest(&bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    if hex == PRESENTMON_SHA256 {
        Ok(())
    } else {
        Err(format!(
            "{} 与官方 PresentMon 2.6.1 不一致，为安全起见不会以管理员权限运行它。请重新下载本程序。",
            path.display()
        ))
    }
}

/// A job that ends PresentMon when this program ends, even by a crash.
fn kill_on_close_job() -> Option<HANDLE> {
    // SAFETY: plain Win32 calls with valid, correctly sized arguments; the handle is kept open for
    // the life of the process on purpose.
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .ok()?;
        Some(job)
    }
}

fn explain(code: Option<i32>, stderr: &str, produced: bool) -> CaptureStatus {
    let lower = stderr.to_ascii_lowercase();
    let denied = lower.contains("access denied")
        || lower.contains("access is denied")
        || stderr.contains("拒绝访问");
    if denied || (!produced && !super::elevation::can_trace()) {
        return CaptureStatus::NeedsAdmin;
    }
    let code = code.map_or("未知".into(), |c| c.to_string());
    let detail = stderr.trim();
    CaptureStatus::Failed(if detail.is_empty() {
        format!("PresentMon 已退出（代码 {code}），稍后自动重试。")
    } else {
        format!("PresentMon 已退出（代码 {code}）：{detail}")
    })
}

fn supervise(shared: &Shared, stats: &Mutex<StatsHub>) {
    let job = kill_on_close_job();
    let mut backoff = Duration::from_secs(2);
    let mut args = FULL_ARGS;
    while !shared.stop.load(Ordering::Relaxed) {
        let Some(exe) = presentmon_path() else {
            set_status(
                shared,
                CaptureStatus::Failed(format!(
                    "找不到 {PRESENTMON_FILE}，请把它放在 FpsOverlay.exe 同一文件夹。"
                )),
            );
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        if let Err(why) = verify(&exe) {
            set_status(shared, CaptureStatus::Failed(why));
            std::thread::sleep(Duration::from_secs(10));
            continue;
        }
        set_status(shared, CaptureStatus::Starting);
        let started = Instant::now();
        let (code, stderr, produced) = match run_once(shared, stats, &exe, args, job) {
            Ok(result) => result,
            Err(why) => (None, why, false),
        };
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        let status = explain(code, &stderr, produced);
        let refused = status == CaptureStatus::NeedsAdmin;
        set_status(shared, status);
        if refused {
            // Retrying cannot help until the program restarts with more rights.
            std::thread::sleep(Duration::from_secs(30));
            continue;
        }
        if started.elapsed() > Duration::from_secs(60) {
            backoff = Duration::from_secs(2);
        }
        if !produced {
            // Nothing came out: try the other argument set next time.
            args = if std::ptr::eq(args, FULL_ARGS) {
                MINIMAL_ARGS
            } else {
                FULL_ARGS
            };
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(Duration::from_secs(30));
    }
}

/// Runs PresentMon until it exits; returns its exit code, the end of its error output and
/// whether it produced a CSV header.
fn run_once(
    shared: &Shared,
    stats: &Mutex<StatsHub>,
    exe: &PathBuf,
    args: &[&str],
    job: Option<HANDLE>,
) -> Result<(Option<i32>, String, bool), String> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("无法启动 PresentMon：{e}"))?;
    if let Some(job) = job {
        // SAFETY: both handles are valid; the child's handle lives as long as `child`.
        unsafe {
            let _ = AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()));
        }
    }
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    if let Ok(mut slot) = shared.child.lock() {
        *slot = Some(child);
    }

    // The error output, read on its own thread so neither pipe can fill up.
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut stderr) = stderr {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(4)..].join(" ")
    });

    let mut produced = false;
    if let Some(stdout) = stdout {
        let mut reader = BufReader::with_capacity(64 * 1024, stdout);
        let mut line = Vec::with_capacity(512);
        let mut schema: Option<CsvSchema> = None;
        loop {
            line.clear();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let text = String::from_utf8_lossy(&line);
            if CsvSchema::is_header(&text) {
                schema = CsvSchema::from_header(&text);
                produced |= schema.is_some();
                set_status(shared, CaptureStatus::Running);
                continue;
            }
            let Some(schema) = &schema else { continue };
            let metric = match shared.metric.load(Ordering::Relaxed) {
                1 => FrameMetric::Displayed,
                _ => FrameMetric::Presents,
            };
            if let Some(sample) = schema.parse(&text, metric)
                && let Ok(mut stats) = stats.lock()
            {
                stats.push(sample, now_ms());
            }
        }
    }

    let code = shared
        .child
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
        .and_then(|mut child| child.wait().ok())
        .and_then(|status| status.code());
    let stderr = errors.join().unwrap_or_default();
    Ok((code, stderr, produced))
}

/// Stops an ETW session left behind (PresentMon's, after it was ended without a chance to clean up).
fn stop_trace_session(name: &str) {
    const NAME_BYTES: usize = 1024 * 2;
    let header = size_of::<EVENT_TRACE_PROPERTIES>();
    let total = header + 2 * NAME_BYTES;
    // u64 storage keeps the structure aligned.
    let mut buffer = vec![0u64; total.div_ceil(8)];
    let properties = buffer.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
    // SAFETY: the buffer is zeroed, aligned and large enough for the structure and both names.
    unsafe {
        (*properties).Wnode.BufferSize = total as u32;
        (*properties).LoggerNameOffset = header as u32;
        (*properties).LogFileNameOffset = (header + NAME_BYTES) as u32;
        let _ = ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            &HSTRING::from(name),
            properties,
            EVENT_TRACE_CONTROL_STOP,
        );
    }
}
