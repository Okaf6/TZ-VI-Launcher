//! The frame rate of a play session, read the same way for every build PortWatch lists.
//!
//! Two sources, both from the build itself:
//! - **Its log.** Every build descends from VIctory and logs a report every few seconds:
//!   "15.4 fps, 64.9 ms/frame (…), 4773 draws/frame" (larp, LarpCity, Darner, NVIctory,
//!   longroad, victory-rx580, victory-bogdy and their forks) or "15.4 fps | 64.9ms (…) |
//!   focused=true | draws=4773" (ReVIctory's line). Most also log frame-time percentiles
//!   ("times between presents over 80 frames: … median 64.4, 95th percentile 72.4, 99th 74.9"
//!   or "frame pacing: … p50=… p95=72.4ms p99=74.9ms"). The median and the lows come from
//!   those frame times, weighted by how many frames that report covered. The average is
//!   the frames those reports actually presented, divided by the time they took.
//! - **Its window title**, read once a second while it runs: every family puts the rate
//!   there ("LarpCity v1.3.0 15 fps 64.9 ms/frame 4773 draws/frame", "NVIctory 30 fps …"),
//!   including the forks that log no rate (VIctory-xmem). It also says whether the game was
//!   in front, so time spent in another window is left out.
//!
//! Left out of the figures: loading screens, menus and movies (under 500 draws a frame where
//! the build says how many it drew), time with the game not in front, and lines from other
//! runs in the same log. Settings lines ("desired_fps=60") are never read as a rate.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::sessions::FpsStats;

/// One report of the frame rate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Seconds since 1970 (with the fraction): tracing's UTC time on a log line, the clock for
    /// a window title.
    pub at: Option<f64>,
    pub fps: f64,
    /// Draws a frame, where the build says.
    pub draws: Option<f64>,
    /// The game was in front (false for "focused=false", or a title read with another window
    /// in front or the game minimized).
    pub focused: bool,
    /// Frame-time percentiles for this report, where the build logs them.
    pub tail: Option<Tail>,
}

/// One report's frame times. `frames` is how many presents that report covered, so a long
/// stretch counts for more than a short one. Times are milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tail {
    pub frames: f64,
    pub median_ms: Option<f64>,
    pub p95: f64,
    pub p99: f64,
}

/// Fewer draws a frame than this is a loading screen, a menu or a movie, not the city. LarpCity
/// draws 1 to 11 a frame there (at its 60 fps cap) and 3,000 to 9,000 in the street; Darner's
/// own frame-log tool counts the world from 1,000.
pub const PLAYING_DRAWS: f64 = 500.0;

/// The number that ends `text` (digits and a point), if any.
pub fn number_before(text: &str) -> Option<f64> {
    let text = text.trim_end();
    let digits: String = text.chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    // "12.5" but not the "2" of "x2" or of "frame_rate2".
    let before = text[..text.len() - digits.len()].chars().last();
    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    digits.parse::<f64>().ok()
}

/// The number just after `key` in `text`.
fn number_after(text: &str, key: &str) -> Option<f64> {
    let at = text.find(key)? + key.len();
    let digits: String = text[at..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    digits.parse().ok()
}

/// "2026-12-09T02:16:50.212497Z" at the start of a tracing line, as seconds since 1970.
pub fn stamp(line: &str) -> Option<f64> {
    let first = line.split_whitespace().next()?;
    if first.len() < 20 || !first.ends_with('Z') || first.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let whole = crate::update::epoch_of(first)? as f64;
    let frac = first.split_once('.').and_then(|(_, f)| format!("0.{}", f.trim_end_matches('Z')).parse::<f64>().ok()).unwrap_or(0.0);
    Some(whole + frac)
}

/// The rate on a line and, when the line gives them, its draws a frame. Only a measured rate
/// counts: "44.2 fps, 22.6 ms/frame", "15.4 fps | 64.9ms", "29.4 fps", "fps: 31". A setting
/// ("desired_fps=60", "frame_rate=60") is not one, nor a low ("1%low=12.3fps").
pub fn frame_on_line(line: &str) -> Option<(f64, Option<f64>)> {
    let lower = line.to_ascii_lowercase();
    let mut fps = None;
    for (at, _) in lower.match_indices("fps") {
        let prev = lower[..at].chars().last();
        let next = lower[at + 3..].chars().next();
        // A word of its own: not "desired_fps", not "fps_cap", not "fps=60", not "12fps".
        if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') || next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '=') {
            continue;
        }
        if prev == Some(' ') {
            if let Some(v) = number_before(&lower[..at]) {
                fps = Some(v);
                break;
            }
        }
        if let Some(after) = lower[at + 3..].strip_prefix(':').map(str::trim_start) {
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            if let Ok(v) = digits.parse::<f64>() {
                fps = Some(v);
                break;
            }
        }
    }
    let fps = fps.filter(|v| *v > 0.0 && *v < 1000.0)?;
    let draws = lower
        .find(" draws")
        .and_then(|at| number_before(&lower[..at]))
        .or_else(|| number_after(&lower, "draws=").filter(|_| !lower.contains("draws=?")));
    Some((fps, draws))
}

/// The frame time the build wrote on the same line ("64.9 ms/frame"), when it wrote one.
#[allow(dead_code)]
pub fn reported_frame_ms(line: &str) -> Option<f64> {
    let lower = line.to_ascii_lowercase();
    let at = lower.find("ms/frame").or_else(|| lower.find("ms |"))?;
    let v = number_before(&lower[..at])?;
    (v > 0.0 && v < 2000.0).then_some(v)
}

/// One frame-rate report on a log line.
pub fn sample_of(line: &str) -> Option<Sample> {
    let (fps, draws) = frame_on_line(line)?;
    let focused = !line.to_ascii_lowercase().contains("focused=false");
    Some(Sample { at: stamp(line), fps, draws, focused, tail: None })
}

/// Frame-time percentiles on a line: "times between presents over 80 frames: … median 64.4,
/// 95th percentile 72.4, 99th 74.9" (larp, Darner) or "frame pacing: n=… p50=… p95=72.4ms
/// p99=74.9ms" (ReVIctory).
pub fn tail_of(line: &str) -> Option<Tail> {
    let l = line.to_ascii_lowercase();
    let (frames, median_ms, p95, p99) = if let Some(at) = l.find("times between presents over ") {
        let rest = &l[at..];
        (number_after(rest, "over ").unwrap_or(0.0), number_after(rest, "median"), number_after(rest, "95th percentile")?, number_after(rest, "99th")?)
    } else if l.contains("frame pacing") && l.contains("p99=") {
        (number_after(&l, "n=").unwrap_or(0.0), number_after(&l, "p50="), number_after(&l, "p95=")?, number_after(&l, "p99=")?)
    } else {
        return None;
    };
    (p95 > 0.0 && p99 > 0.0).then_some(Tail { frames: frames.max(0.0), median_ms: median_ms.filter(|v| *v > 0.0), p95, p99 })
}

/// Every report in a log's text, each with the percentiles logged with it. A build logs them
/// in the same instant as its rate line (LarpCity just before it, ReVIctory just after); lines
/// without a time take the percentiles logged just before them.
pub fn samples_in(text: &str) -> Vec<Sample> {
    let mut samples: Vec<Sample> = Vec::new();
    let mut tails: Vec<(Option<f64>, Tail, usize)> = Vec::new();
    for raw in text.lines() {
        let line = crate::sessions::plain_log(raw);
        if let Some(t) = tail_of(&line) {
            tails.push((stamp(&line), t, samples.len()));
        } else if let Some(s) = sample_of(&line) {
            samples.push(s);
        }
    }
    for (at, tail, next) in tails {
        let index = match at {
            Some(t) => samples
                .iter()
                .enumerate()
                .filter(|(_, s)| s.tail.is_none())
                .filter_map(|(i, s)| Some((i, (s.at? - t).abs())))
                .filter(|(_, d)| *d <= 1.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i),
            None => (next < samples.len() && samples[next].tail.is_none()).then_some(next),
        };
        if let Some(i) = index {
            samples[i].tail = Some(tail);
        }
    }
    samples
}

fn percentile(sorted: &[f64], p: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted.get(i).copied()
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// The samples taken while playing: with the game in front, and past loading where the build
/// says how many draws it made. If that leaves nothing (a session that never got past
/// loading), the samples in front all count.
pub fn playing(samples: &[Sample]) -> Vec<Sample> {
    let front: Vec<Sample> = samples.iter().copied().filter(|s| s.focused).collect();
    let world: Vec<Sample> = front.iter().copied().filter(|s| s.draws.is_none_or(|d| d >= PLAYING_DRAWS)).collect();
    if world.is_empty() { front } else { world }
}

/// A frame time averaged across reports, each weighted by how many frames it covered.
fn weighted_ms(samples: &[Sample], pick: impl Fn(&Tail) -> Option<f64>) -> Option<f64> {
    let mut weight = 0.0;
    let mut sum = 0.0;
    for s in samples {
        let Some(tail) = s.tail else { continue };
        let Some(ms) = pick(&tail) else { continue };
        let n = if tail.frames > 0.0 { tail.frames } else { 1.0 };
        weight += n;
        sum += ms * n;
    }
    (weight > 0.0).then_some(sum / weight)
}

/// Frames presented divided by the time those reports took. A report of `n` frames at `fps`
/// took `n / fps` seconds, so a long stretch is not one vote against a short one.
fn throughput(samples: &[Sample]) -> Option<f64> {
    let mut frames = 0.0;
    let mut seconds = 0.0;
    let mut covered = 0usize;
    for s in samples {
        let Some(tail) = s.tail else { continue };
        if tail.frames > 0.0 && s.fps > 0.0 {
            frames += tail.frames;
            seconds += tail.frames / s.fps;
            covered += 1;
        }
    }
    (covered * 2 >= samples.len() && seconds > 0.0).then_some(frames / seconds)
}

/// Average, median and lows of samples taken while playing. Where the build logs frame times
/// for most reports, the median is the rate of the median frame and the lows are the rates at
/// the 99th and 95th percentile frame times, each weighted by the frames in that report. A
/// few seconds' average on its own hides the stutter those lows are for. Without those lines
/// the figures fall back to the reports' own rates.
pub fn stats(samples: &[Sample], from: &str) -> FpsStats {
    if samples.is_empty() {
        return FpsStats::default();
    }
    let mut sorted: Vec<f64> = samples.iter().map(|s| s.fps).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let tails = samples.iter().filter(|s| s.tail.is_some()).count();
    let logged = tails * 2 >= samples.len();
    let rate = |ms: Option<f64>| ms.filter(|v| *v > 0.0).map(|v| round(1000.0 / v));
    let (low1, low5) = if logged {
        (rate(weighted_ms(samples, |t| Some(t.p99))), rate(weighted_ms(samples, |t| Some(t.p95))))
    } else {
        (percentile(&sorted, 0.01).map(round), percentile(&sorted, 0.05).map(round))
    };
    let median = if logged { rate(weighted_ms(samples, |t| t.median_ms)) } else { None };
    let draws: Vec<f64> = samples.iter().filter_map(|s| s.draws).collect();
    FpsStats {
        min: sorted.first().copied().map(round),
        under30: Some(round_to(sorted.iter().filter(|f| **f < 30.0).count() as f64 / sorted.len() as f64, 3)),
        draws: (!draws.is_empty()).then(|| (draws.iter().sum::<f64>() / draws.len() as f64).round()),
        p99_ms: logged.then(|| weighted_ms(samples, |t| Some(t.p99)).map(round)).flatten(),
        timeline: timeline(samples, 240),
        samples: samples.len(),
        avg: Some(round(throughput(samples).unwrap_or_else(|| sorted.iter().sum::<f64>() / sorted.len() as f64))),
        median: median.or_else(|| percentile(&sorted, 0.5).map(round)),
        low1,
        low5,
        max: sorted.last().copied().map(round),
        from: from.to_owned(),
    }
}

fn round_to(v: f64, places: i32) -> f64 {
    let p = 10f64.powi(places);
    (v * p).round() / p
}

/// The readings that carry a time, in order, as at most `points` averages over equal stretches.
fn timeline(samples: &[Sample], points: usize) -> Vec<[f64; 2]> {
    let mut timed: Vec<(f64, f64)> = samples.iter().filter_map(|s| s.at.map(|t| (t, s.fps))).collect();
    timed.sort_by(|a, b| a.0.total_cmp(&b.0));
    if timed.len() <= points {
        return timed.into_iter().map(|(t, f)| [t.round(), round(f)]).collect();
    }
    let (first, last) = (timed[0].0, timed[timed.len() - 1].0);
    let width = ((last - first) / points as f64).max(1e-6);
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(points);
    let mut bucket = (0usize, 0.0f64, 0.0f64);
    let mut current = 0usize;
    for (t, f) in timed {
        let b = (((t - first) / width) as usize).min(points - 1);
        if b != current && bucket.0 > 0 {
            out.push([(bucket.1 / bucket.0 as f64).round(), round(bucket.2 / bucket.0 as f64)]);
            bucket = (0, 0.0, 0.0);
        }
        current = b;
        bucket = (bucket.0 + 1, bucket.1 + t, bucket.2 + f);
    }
    if bucket.0 > 0 {
        out.push([(bucket.1 / bucket.0 as f64).round(), round(bucket.2 / bucket.0 as f64)]);
    }
    out
}

/// A session's figures from its logs and the window watch. Log reports count from the run's
/// own time only (a build that keeps one log over several runs), and not while the window
/// watch saw the game behind another window. The logs win when they have a few reports
/// while playing; else the window titles count.
pub fn session_stats(logs: &[PathBuf], started: u64, ended: u64, window: &[Sample]) -> FpsStats {
    let (from, to) = (started as f64 - 2.0, ended as f64 + 2.0);
    let away: Vec<f64> = window.iter().filter(|s| !s.focused).filter_map(|s| s.at).collect();
    let mut seen = std::collections::HashSet::new();
    let mut logged = Vec::new();
    for path in logs {
        let Ok(bytes) = std::fs::read(path) else { continue };
        for s in samples_in(&String::from_utf8_lossy(&bytes)) {
            if let Some(t) = s.at {
                if t < from || t > to {
                    continue;
                }
                // The same report in two logs (a program's own log and its captured output).
                if !seen.insert(((t * 10.0) as i64, (s.fps * 10.0) as i64)) {
                    continue;
                }
                // A report covers the seconds before it: away for any of them, it is left out.
                if away.iter().any(|a| *a <= t + 0.5 && *a > t - 5.5) {
                    continue;
                }
            }
            logged.push(s);
        }
    }
    let from_log = playing(&logged);
    if from_log.len() >= 3 {
        return stats(&from_log, "log");
    }
    let from_window = playing(window);
    if !from_window.is_empty() {
        return stats(&from_window, "window");
    }
    stats(&from_log, "log")
}

// ---------------------------------------------------------------- the window watch

static LIVE: Mutex<Option<(f64, f64)>> = Mutex::new(None);

fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// The rate in the game's window title, read in the last few seconds.
pub fn live() -> Option<f64> {
    let live = *LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.filter(|(at, _)| now() - at < 4.0).map(|(_, fps)| fps)
}

/// Reads the game's window title once a second while a build runs.
pub struct Watch {
    stop: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<Sample>>>,
}

impl Watch {
    /// Watches the windows of programs inside `root` (the build's folder).
    pub fn start(root: PathBuf) -> Watch {
        let stop = Arc::new(AtomicBool::new(false));
        let samples = Arc::new(Mutex::new(Vec::new()));
        let (s, out) = (stop.clone(), samples.clone());
        std::thread::spawn(move || {
            crate::background_thread();
            let root = root.to_string_lossy().to_lowercase();
            let mut ours: HashMap<u32, bool> = HashMap::new();
            // The game window, once found. Reading its title is one call; walking every window
            // on the desktop every second is what costs time while the game is running.
            let mut held: Option<isize> = None;
            while !s.load(Ordering::Relaxed) {
                if let Some((title, focused)) = game_title(&root, &mut ours, &mut held) {
                    if let Some((fps, draws)) = frame_on_line(&title) {
                        let at = now();
                        out.lock().unwrap_or_else(|e| e.into_inner()).push(Sample { at: Some(at), fps, draws, focused, tail: None });
                        *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some((at, fps));
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
        Watch { stop, samples }
    }

    /// What it has read so far. The watch keeps going.
    pub fn peek(&self) -> Vec<Sample> {
        self.samples.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Stops the watch and gives what it read.
    pub fn finish(self) -> Vec<Sample> {
        self.stop.store(true, Ordering::Relaxed);
        *LIVE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        std::mem::take(&mut *self.samples.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

#[cfg(windows)]
fn game_title(root: &str, ours: &mut HashMap<u32, bool>, held: &mut Option<isize>) -> Option<(String, bool)> {
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible};

    fn title_of(hwnd: HWND) -> Option<String> {
        let mut buf = vec![0u16; 512];
        // SAFETY: a buffer of 512 u16s.
        let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        (n > 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
    fn focused_of(hwnd: HWND) -> bool {
        // SAFETY: window handles.
        hwnd == unsafe { GetForegroundWindow() } && unsafe { IsIconic(hwnd) } == 0
    }
    // The window from last time, if it is still the game. This is the path taken for the
    // whole session after the first find.
    if let Some(raw) = *held {
        let hwnd = raw as HWND;
        // SAFETY: a handle we stored from EnumWindows. IsWindow is safe on a stale one.
        if unsafe { IsWindow(hwnd) } != 0 {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            let mine = pid != 0 && *ours.entry(pid).or_insert_with(|| image_under(pid, root));
            if mine {
                if let Some(title) = title_of(hwnd) {
                    if frame_on_line(&title).is_some() {
                        return Some((title, focused_of(hwnd)));
                    }
                }
            }
        }
        *held = None;
    }

    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> i32 {
        // SAFETY: `list` is the Vec passed below, alive for the call.
        let list = unsafe { &mut *(list as *mut Vec<HWND>) };
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            list.push(hwnd);
        }
        1
    }
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes into `windows`.
    unsafe { EnumWindows(Some(each), &mut windows as *mut Vec<HWND> as LPARAM) };
    for hwnd in windows {
        let mut pid = 0u32;
        // SAFETY: a window handle from EnumWindows and a u32 to fill.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        let mine = *ours.entry(pid).or_insert_with(|| {
            // SAFETY: a process id; the handle is closed below.
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if h.is_null() {
                return false;
            }
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            // SAFETY: a buffer of `len` u16s.
            let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } != 0;
            // SAFETY: the handle opened above.
            unsafe { CloseHandle(h) };
            ok && String::from_utf16_lossy(&buf[..len as usize]).to_lowercase().starts_with(root)
        });
        if !mine {
            continue;
        }
        let Some(title) = title_of(hwnd) else { continue };
        if frame_on_line(&title).is_none() {
            continue;
        }
        *held = Some(hwnd as isize);
        return Some((title, focused_of(hwnd)));
    }
    None
}

/// A window that belongs to the running build, in screen pixels.
#[cfg(windows)]
#[allow(dead_code)]
pub struct GameBox {
    pub title: String,
    pub pid: u32,
    pub hwnd: isize,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The game's window. `root_pid` is the process the launcher started (and its children: a
/// start script is PowerShell, and the game is the program that script starts). A window of
/// this launcher is never returned. A title that carries a frame rate wins; otherwise the
/// largest visible window.
#[cfg(windows)]
#[allow(dead_code)]
pub fn game_box(root: &std::path::Path, root_pid: u32) -> Option<GameBox> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible};

    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> i32 {
        let list = unsafe { &mut *(list as *mut Vec<HWND>) };
        if unsafe { IsWindowVisible(hwnd) } != 0 {
            list.push(hwnd);
        }
        1
    }
    let root = norm_path(&root.to_string_lossy());
    let family = process_family(root_pid);
    let self_pid = unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessId() };
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the callback only pushes into `windows`.
    unsafe { EnumWindows(Some(each), &mut windows as *mut Vec<HWND> as LPARAM) };
    let mut ours: HashMap<u32, bool> = HashMap::new();
    let mut fallback: Option<(GameBox, i64)> = None;
    for hwnd in windows {
        let mut pid = 0u32;
        // SAFETY: a window handle from EnumWindows and a u32 to fill.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 || pid == self_pid {
            continue;
        }
        let mine = family.contains(&pid) || *ours.entry(pid).or_insert_with(|| image_under(pid, &root));
        if !mine || unsafe { IsIconic(hwnd) } != 0 {
            continue;
        }
        let mut buf = vec![0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        let title = if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() };
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            continue;
        }
        let area = (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64;
        if area < 64 * 64 {
            continue;
        }
        let found = GameBox { title, pid, hwnd: hwnd as isize, left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        if frame_on_line(&found.title).is_some() {
            return Some(found);
        }
        if fallback.as_ref().is_none_or(|f| area > f.1) {
            fallback = Some((found, area));
        }
    }
    fallback.map(|f| f.0)
}

#[cfg(windows)]
#[allow(dead_code)]
fn norm_path(path: &str) -> String {
    let lower = path.replace('/', "\\").to_lowercase();
    lower.strip_prefix(r"\\?\").unwrap_or(&lower).to_string()
}

/// The process the launcher started, plus every process it went on to start.
#[cfg(windows)]
#[allow(dead_code)]
fn process_family(root_pid: u32) -> std::collections::HashSet<u32> {
    use std::collections::HashSet;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut set = HashSet::new();
    if root_pid == 0 {
        return set;
    }
    set.insert(root_pid);
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return set;
    }
    let mut edges = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..PROCESSENTRY32W::default() };
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            edges.push((entry.th32ProcessID, entry.th32ParentProcessID));
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(snap) };
    loop {
        let before = set.len();
        for (pid, parent) in &edges {
            if set.contains(parent) {
                set.insert(*pid);
            }
        }
        if set.len() == before {
            break;
        }
    }
    set
}

/// The game is the window in front.
#[cfg(windows)]
#[allow(dead_code)]
pub fn game_in_front(root_pid: u32, game_pid: u32) -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let front = unsafe { GetForegroundWindow() };
    if front.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(front, &mut pid) };
    let self_pid = unsafe { GetCurrentProcessId() };
    if pid == 0 || pid == self_pid {
        return false;
    }
    pid == game_pid || process_family(root_pid).contains(&pid)
}

#[cfg(windows)]
#[allow(dead_code)]
fn image_under(pid: u32, root: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    if root.is_empty() {
        return false;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return false;
    }
    let mut buf = vec![0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } != 0;
    unsafe { CloseHandle(h) };
    if !ok {
        return false;
    }
    let image = norm_path(&String::from_utf16_lossy(&buf[..len as usize]));
    image == root || image.starts_with(&format!("{root}\\"))
}

#[cfg(not(windows))]
fn game_title(_: &str, _: &mut HashMap<u32, bool>, _: &mut Option<isize>) -> Option<(String, bool)> {
    None
}

/// The logs a session may have written: what the launcher captured, the file beside it
/// (LarpCity's start script sends the game's report lines to `play.log.err`), and the `.log`
/// files written during the run in the build's folders and in the homes the families keep
/// under %LOCALAPPDATA% (`victory`, `darner`, `larp`, `longroad`, …, or the program's name).
pub fn session_logs(app_dir: &Path, captured: &[&Path], exe: &str, id: &str, started: u64, ended: u64) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        if p.is_file() && !out.iter().any(|q| q == &p) {
            out.push(p);
        }
    };
    for log in captured {
        add(log.to_path_buf());
        add(crate::sessions::detail_log(log));
    }
    let written = |p: &Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .is_some_and(|t| t.as_secs() + 5 >= started && t.as_secs() <= ended + 120)
    };
    let mut dirs = vec![app_dir.to_path_buf(), app_dir.join("logs"), app_dir.join("bin"), app_dir.join("bin").join("logs")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let stem = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut homes = vec!["victory", "darner", "larp", "larpcity", "longroad", "tzvi", "nvictory", "revictory", "vx", "victoryx"]
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        homes.extend([stem, id.to_lowercase()].into_iter().filter(|s| !s.is_empty()));
        for h in homes {
            dirs.push(local.join(&h).join("logs"));
            dirs.push(local.join(&h));
        }
    }
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("log") || x.eq_ignore_ascii_case("err")) && written(&p) {
                add(p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_line() {
        // larp, LarpCity, Darner, NVIctory, longroad, victory-rx580, victory-bogdy.
        let larp = "2026-12-09T02:16:50.212497Z  INFO larp_gpu::host: 15.4 fps, 64.9 ms/frame (4.2 ms preparing: copies 0.0 ms 0.2 MB; 7.4 ms on the GPU; 0.0 ms copying back 0.0 MB), 4773 draws/frame; dropped per frame: 0 without a host pipeline (0 being made)";
        let s = sample_of(larp).unwrap();
        assert_eq!((s.fps, s.draws, s.focused), (15.4, Some(4773.0), true));
        assert!((s.at.unwrap() - 1_796_782_610.212).abs() < 0.01);
        // ReVIctory.
        let rev = "2026-12-09T02:16:50Z  INFO victory_gpu::host::present: 22.1 fps | 45.2ms (prep 3.1ms, gpu 40.0ms, present 0.4ms, idle 0.0ms, thin 0.0ms, readback 0.0ms) | focused=false | draws=3810";
        let s = sample_of(rev).unwrap();
        assert_eq!((s.fps, s.draws, s.focused), (22.1, Some(3810.0), false));
        // Window titles.
        assert_eq!(frame_on_line("Game | LarpCity v1.3.0 15 fps 64.9 ms/frame 4773 draws/frame"), Some((15.0, Some(4773.0))));
        assert_eq!(frame_on_line("x | NVIctory 30 fps (frame gen 60 fps) 33.3 ms/frame 5000 draws/frame"), Some((30.0, Some(5000.0))));
        assert_eq!(frame_on_line("DexNom RayTime | 31 fps 32.1 ms/frame | gpu 97% busy"), Some((31.0, None)));
        // Not rates.
        assert_eq!(frame_on_line("settings 19 of 104 options set: frame_rate=60, desired_fps=60"), None);
        assert_eq!(frame_on_line("ours put in: desired_fps 60 (the title's 30)"), None);
        assert_eq!(frame_on_line("frame pacing: n=150 p50=40.1ms p95=55.0ms p99=80.2ms max=120.0ms 1%low=12.5fps"), None);
    }

    #[test]
    fn percentiles_pair_with_their_report() {
        let larp = "\
2026-12-09T02:16:45.022127Z  INFO larp_gpu::host: times between presents over 111 frames: shortest 12.7 ms, median 67.4, 95th percentile 72.8, 99th 105.3, longest 203.9; change from one to the next: median 0.9 ms, 95th percentile 7.3, largest 200.0
2026-12-09T02:16:45.022349Z  INFO larp_gpu::host: 21.4 fps, 46.8 ms/frame (3.4 ms preparing), 4720 draws/frame
2026-12-09T02:16:50.212300Z  INFO larp_gpu::host: times between presents over 80 frames: shortest 58.4 ms, median 64.4, 95th percentile 72.4, 99th 74.9, longest 75.0
2026-12-09T02:16:50.212497Z  INFO larp_gpu::host: 15.4 fps, 64.9 ms/frame (4.2 ms preparing), 4773 draws/frame";
        let s = samples_in(larp);
        assert_eq!(s[0].tail.map(|t| (t.frames, t.median_ms, t.p95, t.p99)), Some((111.0, Some(67.4), 72.8, 105.3)));
        assert_eq!(s[1].tail.map(|t| (t.frames, t.median_ms, t.p95, t.p99)), Some((80.0, Some(64.4), 72.4, 74.9)));
        let rev = "\
2026-12-09T02:16:45Z  INFO p: 22.1 fps | 45.2ms (prep 3.1ms) | focused=true | draws=3810
2026-12-09T02:16:45Z  INFO p: frame pacing: n=110 p50=44.0ms p95=60.0ms p99=90.0ms max=120.0ms 1%low=11.1fps
2026-12-09T02:16:50Z  INFO p: 25.0 fps | 40.0ms (prep 3.1ms) | focused=true | draws=3900
2026-12-09T02:16:50Z  INFO p: frame pacing: n=125 p50=40.0ms p95=50.0ms p99=80.0ms max=99.0ms 1%low=12.5fps";
        let s = samples_in(rev);
        assert_eq!(s[0].tail.map(|t| (t.frames, t.median_ms, t.p95, t.p99)), Some((110.0, Some(44.0), 60.0, 90.0)));
        assert_eq!(s[1].tail.map(|t| (t.frames, t.median_ms, t.p95, t.p99)), Some((125.0, Some(40.0), 50.0, 80.0)));
        let st = stats(&s, "log");
        // Throughput, the median frame, and the 99th-percentile frame, each weighted by the
        // frames in that report. Equal votes would leave the median next to the average.
        assert_eq!(st.avg, Some(23.6));
        assert_eq!(st.median, Some(23.9));
        assert_eq!(st.low1, Some(11.8));
        assert_eq!(st.low5, Some(18.3));
    }

    #[test]
    fn loading_and_away_are_left_out() {
        let at = |t: f64, fps: f64, draws: f64, focused: bool| Sample { at: Some(t), fps, draws: Some(draws), focused, tail: None };
        let s = [at(0.0, 60.0, 9.0, true), at(5.0, 15.0, 4000.0, true), at(10.0, 60.0, 4000.0, false), at(15.0, 20.0, 4100.0, true)];
        assert_eq!(playing(&s).iter().map(|s| s.fps).collect::<Vec<_>>(), vec![15.0, 20.0]);
        // Never got past loading: what was in front counts.
        assert_eq!(playing(&s[..1]).iter().map(|s| s.fps).collect::<Vec<_>>(), vec![60.0]);
    }
}
