//! The run's numbers on the picture, in every build (`DONNIE_PANEL=1`; off
//! by default; F3 or the settings menu shows and hides it while our window
//! has the focus; the time spent recording is counted in diagnostics builds
//! only): since 1.1.5 in the F1 menu's style (`ui.rs`: the system's fonts on
//! a see-through box, in the menu's language, with coloured graphs) in the
//! upper left corner of what is shown, so that a screenshot carries them,
//! with what it costs itself on the submitting thread. The start's notice and
//! the F2 explainer still use the dot font. Made again twice a second from the counters of
//! the frame-rate line, memory and textures; a frame itself only copies the
//! box out of a buffer in the card's memory. Copied onto the swap chain's
//! buffer, behind the title's picture: saved frames and the frame recorder
//! see the title's own.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F3, VK_F7, VK_F8};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::font::{colours, glyph};
use super::ui::{Align, Canvas, Face, Overlay, Rgba, Style};
use super::{Host, HostList, transition};

/// How often the numbers change.
const EVERY: Duration = Duration::from_millis(500);

/// A character's dots, and with the space beside and below it.
const GLYPH: (u32, u32) = (5, 7);
const CELL: (u32, u32) = (6, 9);
/// Characters in a line, lines, and the box's rim in dots.
const COLUMNS: u32 = 40;
#[cfg(test)]
const LINES: u32 = 13;
const RIM: u32 = 3;

/// Graphs under the text (FPS, the game's CPU, its memory, the card's
/// memory): each [`GRAPH`] dots high with [`GRAPH_GAP`] below, one sample a
/// dot across the box, the newest on the right (two minutes at [`EVERY`]).
const GRAPHS: u32 = 4;
const GRAPH: u32 = 16;
const GRAPH_GAP: u32 = 3;
const HISTORY: usize = (COLUMNS * CELL.0) as usize;

/// The texts are put into one of these in turn: the card reads the others,
/// at most half a second old.
const UPLOADS: usize = 4;

fn asked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("DONNIE_PANEL"))
}

/// Whether it is shown now.
pub(super) fn shown() -> &'static AtomicBool {
    static SHOWN: OnceLock<AtomicBool> = OnceLock::new();
    SHOWN.get_or_init(|| AtomicBool::new(asked()))
}

/// Whether the panel shows MORE (F3 a second time): the average and the 1 % low, the mode,
/// the card and the processor by name, the shaders being made and what is wrong with the
/// memory, as sixmoon 1.2.5's panel has them. F3 a third time hides it.
pub(super) fn more() -> &'static AtomicBool {
    static MORE: AtomicBool = AtomicBool::new(false);
    &MORE
}

/// F3 was pressed since the last call, with one of our windows in front.
fn pressed() -> bool {
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain query.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_F3)) } < 0;
    if DOWN.swap(down, Ordering::Relaxed) || !down {
        return false;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    process == std::process::id()
}

/// F8 or F7 was pressed since the last call, with one of our windows in
/// front: the flush it asks for (`crate::resource::ask_flush`).
fn flush_pressed() -> Option<u8> {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let mut asked = None;
    let keys = [
        (VK_F8, crate::resource::FLUSH_SOFT),
        (VK_F7, crate::resource::FLUSH_HARD),
    ];
    for (was, (key, kind)) in DOWN.iter().zip(keys) {
        // SAFETY: a plain query.
        let down = unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        if !was.swap(down, Ordering::Relaxed) && down {
            asked = Some(kind);
        }
    }
    let kind = asked?;
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    (process == std::process::id()).then_some(kind)
}

/// A box's characters in a line, and lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Shape {
    columns: u32,
    lines: u32,
    /// Graphs under the lines ([`GRAPHS`]).
    graphs: u32,
}

/// The numbers panel's box in dots (before 1.1.5; its painting is still tested).
#[cfg(test)]
const PANEL: Shape = Shape { columns: COLUMNS, lines: LINES, graphs: GRAPHS };

/// The box's size in pixels, a dot being `scale` of them each way.
const fn size(shape: Shape, scale: u32) -> (u32, u32) {
    (
        (shape.columns * CELL.0 + 2 * RIM) * scale,
        (shape.lines * CELL.1 + shape.graphs * (GRAPH + GRAPH_GAP) + 2 * RIM) * scale,
    )
}

/// Pixels to a dot for a picture that high: a 720-line screenshot of it
/// shows one and a third.
fn scale(height: u32) -> u32 {
    (height / 540).max(1)
}

/// Whether a dot of the picture of `lines` and `graphs` is white.
fn lit(lines: &[String], graphs: &[Vec<f32>], shape: Shape, x: u32, y: u32) -> bool {
    let (Some(x), Some(y)) = (x.checked_sub(RIM), y.checked_sub(RIM)) else {
        return false;
    };
    if let Some(below) = y.checked_sub(shape.lines * CELL.1) {
        return graph_lit(graphs, shape, x, below);
    }
    if x % CELL.0 >= GLYPH.0 || y % CELL.1 >= GLYPH.1 || x / CELL.0 >= shape.columns {
        return false;
    }
    let Some(&c) = lines.get((y / CELL.1) as usize).and_then(|l| l.as_bytes().get((x / CELL.0) as usize)) else {
        return false;
    };
    (glyph(c.to_ascii_uppercase())[(y % CELL.1) as usize] >> (GLYPH.0 - 1 - x % CELL.0)) & 1 != 0
}

/// Whether a dot `below` the lines, `x` across, is white: a bar as high as
/// the sample in its column (0 to 1 of the graph's scale), and a dotted line
/// at the bottom of each graph.
fn graph_lit(graphs: &[Vec<f32>], shape: Shape, x: u32, below: u32) -> bool {
    let (i, within) = ((below / (GRAPH + GRAPH_GAP)) as usize, below % (GRAPH + GRAPH_GAP));
    let width = shape.columns * CELL.0;
    if i >= shape.graphs as usize || within >= GRAPH || x >= width {
        return false;
    }
    if within == GRAPH - 1 {
        return x.is_multiple_of(2);
    }
    let Some(samples) = graphs.get(i) else {
        return false;
    };
    // The newest on the right.
    let back = (width - 1 - x) as usize;
    let Some(&value) = samples.len().checked_sub(1 + back).and_then(|k| samples.get(k)) else {
        return false;
    };
    let high = (value.clamp(0.0, 1.0) * (GRAPH - 1) as f32).round() as u32;
    within + high >= GRAPH - 1
}

/// The box as rows of `pitch` bytes.
fn painted(lines: &[String], graphs: &[Vec<f32>], shape: Shape, scale: u32, colours: [&[u8]; 2], pitch: usize) -> Vec<u8> {
    let (width, height) = size(shape, scale);
    let bytes = colours[0].len();
    let mut out = vec![0; pitch * height as usize];
    for y in 0..height / scale {
        let top = pitch * (y * scale) as usize;
        for x in 0..width / scale {
            let colour = colours[usize::from(lit(lines, graphs, shape, x, y))];
            for i in 0..scale {
                let at = top + (x * scale + i) as usize * bytes;
                out[at..at + bytes].copy_from_slice(colour);
            }
        }
        for i in 1..scale as usize {
            out.copy_within(top..top + pitch, top + i * pitch);
        }
    }
    out
}

/// The counters read for it. They grow, and go back to 0 with the frame-rate
/// line (right behind a look of ours).
#[derive(Clone, Copy, Default)]
struct Counters([u64; COUNTERS]);

const COUNTERS: usize = 11;

impl Counters {
    fn now() -> Counters {
        use super::{CARD_CLOCK_US, COPY_BACK, PREPARING};
        #[cfg(feature = "diagnostics")]
        let recording = crate::copystat::peek(crate::copystat::C::RecordNs);
        #[cfg(not(feature = "diagnostics"))]
        let recording = 0;
        let get = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        Counters([
            super::worked(),
            get(&CARD_CLOCK_US[0]),
            get(&CARD_CLOCK_US[1]),
            get(&CARD_CLOCK_US[2]),
            get(&PREPARING[3]),
            get(&COPY_BACK[0]),
            get(&COPY_BACK[1]),
            get(&crate::shadow::CARD_STATS[0]),
            crate::draw::dropped_now(),
            recording,
            crate::draw::drawn(),
        ])
    }

    /// What came since `before`, per frame.
    fn since(self, before: Counters, frames: f64) -> [f64; COUNTERS] {
        let mut out = [0.0; COUNTERS];
        for (i, out) in out.iter_mut().enumerate() {
            let (was, is) = (before.0[i], self.0[i]);
            *out = if is >= was { is - was } else { is } as f64 / frames;
        }
        out
    }
}

/// The process's memory in bytes: in physical memory, and committed
/// (private bytes).
pub(super) fn process_memory() -> (u64, u64) {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c = PROCESS_MEMORY_COUNTERS {
        cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: our own process and a sized structure.
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (c.WorkingSetSize as u64, c.PagefileUsage as u64)
}

/// The PC's memory in bytes: physical free and in all, and what is left to
/// commit before the system's limit.
fn pc_memory() -> (u64, u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    unsafe { GlobalMemoryStatusEx(&mut m) };
    (m.ullAvailPhys, m.ullTotalPhys, m.ullAvailPageFile)
}

/// CPU time in 100 ns units: this process's (kernel and user), and the
/// whole PC's idle and busy-or-idle (kernel, which holds idle, and user).
fn cpu_times() -> (u64, u64, u64) {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
    let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (z(), z(), z(), z());
    // SAFETY: our own process; room for the answers.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    let (mut idle, mut sys_kernel, mut sys_user) = (z(), z(), z());
    // SAFETY: room for the answers.
    unsafe { GetSystemTimes(&mut idle, &mut sys_kernel, &mut sys_user) };
    (t(kernel) + t(user), t(idle), t(sys_kernel) + t(sys_user))
}

/// The game's and the PC's CPU use in percent between two [`cpu_times`]
/// `seconds` apart on `cores` logical processors.
fn cpu_percent(before: (u64, u64, u64), now: (u64, u64, u64), seconds: f64, cores: f64) -> (f64, f64) {
    let ours = now.0.saturating_sub(before.0) as f64 / 1e7;
    let game = 100.0 * ours / (seconds * cores).max(1e-9);
    let (idle, all) = (now.1.saturating_sub(before.1) as f64, now.2.saturating_sub(before.2) as f64);
    let pc = if all > 0.0 { 100.0 * (all - idle) / all } else { 0.0 };
    (game.clamp(0.0, 100.0), pc.clamp(0.0, 100.0))
}

/// What the panel says of the PC beside the run's counters.
#[derive(Clone, Copy, Default)]
struct Pc {
    cpu_game: f64,
    cpu_pc: f64,
    free: u64,
    total: u64,
    commit_left: u64,
}

/// The lines of [`Pc`] (the dot panel's; tested).
#[cfg(test)]
fn pc_lines(pc: Pc) -> [String; 2] {
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    [
        format!("CPU GAME {:.0}%  PC {:.0}%", pc.cpu_game, pc.cpu_pc),
        format!("FREE RAM {:.1}/{:.0} GB  COMMIT LEFT {:.1}", gb(pc.free), gb(pc.total), gb(pc.commit_left)),
    ]
}

/// The line that names the graphs, top to bottom (the dot panel's; tested).
#[cfg(test)]
const LEGEND: &str = "GRAPHS 2 MIN: FPS/60 CPU RAM/PC VRAM";

/// Show the applied mode and, when the backend reports it, the last present count.
#[cfg(test)]
fn generated(fps: f64, reading: crate::streamline::FramegenReading) -> String {
    use crate::streamline::FramegenReading;
    match reading {
        FramegenReading::Off => "FRAME GEN OFF".to_owned(),
        FramegenReading::Dlss(None) => "FRAME GEN ON  WAITING FOR PRESENT".to_owned(),
        FramegenReading::Dlss(Some(per)) => {
            format!("FRAME GEN ON {per}X  SHOWN {:.1} FPS", fps * f64::from(per))
        }
        FramegenReading::Fsr => "FSR 3 FRAME GEN ON  TARGET 2X".to_owned(),
    }
}

/// The upscaling line: DLSS's mode and preset, or that the title's own
/// upscaling runs.
#[cfg(test)]
fn upscaler(dlss: Option<(&str, Option<char>)>) -> String {
    match dlss {
        Some((mode, Some(preset))) => format!("DLSS {mode}  PRESET {preset}").to_uppercase(),
        Some((mode, None)) => format!("DLSS {mode}").to_uppercase(),
        None => "DLSS OFF  THE TITLE UPSCALES".to_owned(),
    }
}

/// What the panel shows, read twice a second.
#[derive(Clone, Debug, Default)]
struct Readout {
    fps: f64,
    ms: f64,
    worst: f64,
    series_s: bool,
    /// The scene's size when DLSS upscales it, and the picture's.
    scene: Option<[u32; 2]>,
    output: [u32; 2],
    /// DLSS's mode and model letter; `None`: the title's own upscaling.
    dlss: Option<(String, Option<char>)>,
    /// Frames shown for each rendered (0 off, 1 waiting for the first present); FSR 3 is 2.
    framegen: u32,
    fsr: bool,
    rays: bool,
    gpu_busy: f64,
    gpu_wait: f64,
    draws: f64,
    dropped: f64,
    ram: f64,
    vram: f64,
    vram_budget: f64,
    cpu_game: f64,
    cpu_pc: f64,
    free: f64,
    total: f64,
    commit_left: f64,
    cost: f64,
    /// For MORE ([`more`]): the mode and the frame rate cap the game started with, as the F1
    /// menu names them; the card's and the processor's names; the PC's memory the card holds
    /// things in (GB); the average frame rate and the 1 % low of the last two minutes (0
    /// before there are frames); the pipelines being made now.
    mode: String,
    fps_cap: String,
    card: String,
    cpu: String,
    shared: f64,
    avg: f64,
    low: f64,
    making: u64,
}

/// The numbers of a look. `c`: [`Counters`] per frame, `ms` a frame's time, `worst` the
/// longest frame's, `cost` what this takes of a frame in microseconds, `output` the picture's
/// size.
fn readout(c: &[f64; COUNTERS], ms: f64, worst: f64, cost: f64, pc: Pc, output: (u32, u32), host: &Host) -> Readout {
    use crate::streamline::FramegenReading;
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    let (_, private) = process_memory();
    let [budget, used, _, shared] = host.video_memory().unwrap_or_default();
    let idle = (c[1] / 1e3).min(ms);
    let dlss = crate::streamline::upscaled_lately();
    let (framegen, fsr) = match crate::streamline::framegen_reading() {
        FramegenReading::Off => (0, false),
        FramegenReading::Dlss(None) => (1, false),
        FramegenReading::Dlss(Some(per)) => (per.max(1), false),
        FramegenReading::Fsr => (2, true),
    };
    Readout {
        fps: 1e3 / ms.max(0.001),
        ms,
        worst,
        series_s: matches!(crate::console::current(), crate::console::Console::SeriesS),
        scene: dlss.map(|(_, scene, _, _)| scene),
        output: dlss.map_or([output.0, output.1], |(_, _, out, _)| out),
        dlss: dlss.map(|(mode, _, _, preset)| (mode.to_owned(), preset)),
        framegen,
        fsr,
        rays: std::env::var_os("DONNIE_BVH_BUILDER").is_some_and(|v| v == "1"),
        gpu_busy: ms - idle,
        gpu_wait: c[3] / 1e3,
        draws: c[10],
        dropped: c[8],
        ram: gb(private),
        vram: gb(used),
        vram_budget: gb(budget),
        cpu_game: pc.cpu_game,
        cpu_pc: pc.cpu_pc,
        free: gb(pc.free),
        total: gb(pc.total),
        commit_left: gb(pc.commit_left),
        cost,
        mode: super::menu::started_as("DONNIE_PRESET").unwrap_or_default(),
        fps_cap: super::menu::started_as("DONNIE_MENU_FPS").unwrap_or_default(),
        card: card_name(),
        cpu: cpu_name(),
        shared: gb(shared),
        // (From the panel's frame times: `Panel::frame`.)
        avg: 0.0,
        low: 0.0,
        making: crate::pipeline::making(),
    }
}

/// The frame times of the last [`TIMES_SPAN_MS`], for the average and the 1 % low.
/// (sixmoon 1.2.5, srmooon/sixmoon, GPL-3.0.)
#[derive(Default)]
struct Times {
    ms: std::collections::VecDeque<f32>,
    sum: f64,
}

/// Two minutes, as the graphs.
const TIMES_SPAN_MS: f64 = 120_000.0;

impl Times {
    fn push(&mut self, ms: f32) {
        self.ms.push_back(ms);
        self.sum += f64::from(ms);
        while self.sum > TIMES_SPAN_MS && self.ms.len() > 1 {
            self.sum -= f64::from(self.ms.pop_front().unwrap_or(0.0));
        }
    }

    /// The average frame rate and the 1 % low (the 99th percentile frame time's rate).
    fn rates(&self) -> (f64, f64) {
        if self.ms.is_empty() || self.sum <= 0.0 {
            return (0.0, 0.0);
        }
        let avg = self.ms.len() as f64 * 1e3 / self.sum;
        let mut sorted: Vec<f32> = self.ms.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let at = ((sorted.len() as f64 * 0.99) as usize).min(sorted.len() - 1);
        (avg, 1e3 / f64::from(sorted[at]).max(0.001))
    }
}

/// The processor's name, short (read once): "AMD Ryzen 7 9800X3D 8-Core Processor" is
/// "Ryzen 7 9800X3D", "Intel(R) Core(TM) i7-14700K" is "Core i7-14700K".
fn cpu_name() -> String {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| short_cpu(&super::menu::cpu_name().unwrap_or_default())).clone()
}

fn short_cpu(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for word in name.split_whitespace() {
        let w = word.replace("(R)", "").replace("(TM)", "").replace("(tm)", "");
        let lower = w.to_ascii_lowercase();
        // What follows is the graphics or the clock ("with Radeon Graphics", "@ 2.90GHz").
        if lower == "with" || lower.starts_with('@') {
            break;
        }
        if w.is_empty() || ["amd", "intel", "processor", "cpu"].contains(&lower.as_str()) || lower.ends_with("-core") {
            continue;
        }
        words.push(w);
    }
    words.join(" ")
}

/// The card's name and all its memory (read once): "RTX 3080 · 10 GB".
fn card_name() -> String {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let (name, vram) = donnie_shader::emit::host::hardware_adapter().map(|(_, name, vram)| (name, vram)).unwrap_or_default();
        short_card(&name, vram)
    })
    .clone()
}

fn short_card(name: &str, vram: u64) -> String {
    let name = name.trim();
    let name = name.strip_prefix("NVIDIA ").unwrap_or(name);
    let name = name.strip_prefix("GeForce ").unwrap_or(name);
    let gb = (vram as f64 / (1u64 << 30) as f64).round();
    if name.is_empty() || gb < 1.0 { name.to_owned() } else { format!("{name} · {gb:.0} GB") }
}

/// The brand's banner (docs/marca/donnie-header.jpg, the README's head) as the repository
/// keeps it: a JPEG, decoded once by Windows (WIC) and cut to the panel's head.
const BANNER_JPG: &[u8] = include_bytes!("../../../../docs/marca/donnie-header.jpg");
/// The cut: [`BANNER_SIZE`] pixels, cover and centred, so the art keeps its proportions.
const BANNER_SIZE: (u32, u32) = (600, 122);

/// The banner's pixels, 8-bit BGRA rows of [`BANNER_SIZE`]; empty when Windows could not
/// decode it (the panel then simply goes without).
fn banner() -> &'static [u8] {
    static PIXELS: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    PIXELS.get_or_init(|| decode_banner(BANNER_JPG, BANNER_SIZE).unwrap_or_default())
}

/// `jpg` scaled to cover `(w, h)` and cut in the middle, as BGRA rows.
fn decode_banner(jpg: &[u8], (w, h): (u32, u32)) -> windows::core::Result<Vec<u8>> {
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, IWICPalette,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand, WICRect,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    // SAFETY: COM calls on this thread; `jpg` is 'static, so the stream's memory outlives it.
    unsafe {
        // Already initialised another way is fine too.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(jpg)?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0);
        frame.GetSize(&mut iw, &mut ih)?;
        if iw == 0 || ih == 0 {
            return Ok(Vec::new());
        }
        let scale = (w as f64 / iw as f64).max(h as f64 / ih as f64);
        let (sw, sh) = (((iw as f64 * scale).round() as u32).max(w), ((ih as f64 * scale).round() as u32).max(h));
        let scaler = factory.CreateBitmapScaler()?;
        scaler.Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant)?;
        let bgra = factory.CreateFormatConverter()?;
        bgra.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None::<&IWICPalette>,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let cut = WICRect { X: ((sw - w) / 2) as i32, Y: ((sh - h) / 2) as i32, Width: w as i32, Height: h as i32 };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        bgra.CopyPixels(&cut, w * 4, &mut pixels)?;
        Ok(pixels)
    }
}

/// The banner over the box `(x, y, w, h)`, faint: `left` of opacity on the left edge up to
/// `right` on the right one (out of 255), so the frame rate on the left stays clear.
fn paint_banner(c: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32), left: u32, right: u32) {
    let (bw, bh) = BANNER_SIZE;
    let banner = banner();
    if w <= 0 || h <= 0 || banner.len() < (bw * bh * 4) as usize {
        return;
    }
    for yy in 0..h {
        let sy = (yy as f32 + 0.5) * bh as f32 / h as f32 - 0.5;
        let (y0, fy) = (sy.floor().clamp(0.0, (bh - 1) as f32) as u32, sy - sy.floor());
        let y1 = (y0 + 1).min(bh - 1);
        for xx in 0..w {
            let sx = (xx as f32 + 0.5) * bw as f32 / w as f32 - 0.5;
            let (x0, fx) = (sx.floor().clamp(0.0, (bw - 1) as f32) as u32, sx - sx.floor());
            let x1 = (x0 + 1).min(bw - 1);
            let at = |px: u32, py: u32, k: usize| f32::from(banner[((py * bw + px) * 4) as usize + k]);
            let ch = |k: usize| {
                let top = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
                let bottom = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
                (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8
            };
            let cov = left + (right - left) * xx as u32 / w.max(1) as u32;
            c.blend(x + xx, y + yy, Rgba(ch(2), ch(1), ch(0), 255), cov);
        }
    }
}

/// The panel's words in the menu's language.
fn tr(pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
    super::menu::L3(pt, en, es).get(super::menu::ui_lang())
}

/// The panel painted for a picture `height` lines high, in the F1 menu's style: the system's
/// fonts on a see-through dark box with a pink edge, the numbers in two columns and the
/// last two minutes as coloured graphs (`history`: FPS/60, the game's CPU, its memory of the
/// PC's, the card's memory of its budget).
fn paint(r: &Readout, history: &[Vec<f32>], height: u32, more: bool) -> Canvas {
    let k = height.max(720) as f32 / 1080.0;
    let s = |v: f32| (v * k).round() as i32;
    let (w, h) = (s(600.0), s(if more { 584.0 } else { 400.0 }));
    let mut c = Canvas::new(w as u32, h as u32);
    // The Donnie's colours (the brand's pink, orange and teal on its night blue).
    const BACK: Rgba = Rgba(14, 11, 42, 226);
    const BAND: Rgba = Rgba(24, 18, 64, 236);
    const PINK: Rgba = Rgba(255, 47, 147, 255);
    const WHITE: Rgba = Rgba(247, 243, 232, 255);
    const DIM: Rgba = Rgba(178, 170, 214, 255);
    const CYAN: Rgba = Rgba(36, 214, 197, 255);
    const ORANGE: Rgba = Rgba(255, 138, 42, 255);
    const RED: Rgba = Rgba(255, 70, 110, 255);
    const VIOLET: Rgba = Rgba(150, 130, 255, 255);
    const LINE: Rgba = Rgba(255, 255, 255, 30);
    let style = |face: Face, size: f32, colour: Rgba, align: Align| Style { face, size: s(size).max(9) as u32, colour, align, upper: false };
    c.rect(0, 0, w, h, BACK);
    // The head on a lighter band, and the brand's stripe down the left: pink, then orange.
    c.rect(0, 0, w, s(122.0), BAND);
    let edge = s(6.0).max(3);
    // The brand's banner, faint behind the head: lighter under the frame rate.
    paint_banner(&mut c, (edge, 0, w - edge, s(122.0)), 26, 64);
    c.rect(edge, 0, w - edge, s(122.0), Rgba(14, 11, 42, 70));
    c.rect(0, 0, edge, h / 2, PINK);
    c.rect(0, h / 2, edge, h - h / 2, ORANGE);
    c.rect(edge, s(122.0), w - edge, s(2.0).max(1), PINK);
    let (left, right) = (s(24.0), w - s(18.0));
    // The head: the name, and the frame rate big in the colour of how it runs.
    let (nw, _) = c.text("DONNIE", left, s(14.0), Style { upper: true, ..style(Face::Heading, 20.0, PINK, Align::Left) });
    c.text(tr("Painel", "Panel", "Panel"), left + nw + s(8.0), s(14.0), Style { upper: true, ..style(Face::Heading, 20.0, ORANGE, Align::Left) });
    let next = if more { tr("F3 fecha", "F3 closes", "F3 cierra") } else { tr("F3: mais informações", "F3: more", "F3: más información") };
    c.text(next, right, s(16.0), style(Face::Light, 14.0, DIM, Align::Right));
    let rate = match r.fps {
        f if f >= 55.0 => CYAN,
        f if f >= 28.0 => WHITE,
        f if f >= 18.0 => ORANGE,
        _ => PINK,
    };
    let (fw, _) = c.text(&format!("{:.1}", r.fps), left, s(40.0), style(Face::Heading, 52.0, rate, Align::Left));
    c.text(tr("FPS de verdade", "FPS rendered", "FPS reales"), left + fw + s(10.0), s(56.0), style(Face::Heading, 18.0, DIM, Align::Left));
    c.text(&format!("{:.1} ms {}", r.ms, tr("por quadro", "a frame", "por cuadro")), right, s(46.0), style(Face::Body, 15.0, WHITE, Align::Right));
    let worst = if r.worst > 100.0 { ORANGE } else { DIM };
    c.text(&format!("{} {:.0} ms", tr("pior", "worst", "peor"), r.worst), right, s(68.0), style(Face::Light, 14.0, worst, Align::Right));
    let fg = match (r.framegen, r.fsr) {
        (0, _) => (tr("Geração de quadros desligada", "Frame generation off", "Generación de cuadros desactivada").to_owned(), DIM),
        (1, _) => (tr("Geração de quadros: esperando", "Frame generation: waiting", "Generación de cuadros: esperando").to_owned(), DIM),
        (n, fsr) => (
            format!("{} {n}x  ·  {:.0} {}", if fsr { "FSR 3" } else { tr("Geração DLSS", "DLSS frame gen", "Generación DLSS") }, r.fps * f64::from(n), tr("na tela", "shown", "en pantalla")),
            CYAN,
        ),
    };
    c.text(&fg.0, left, s(98.0), style(Face::Body, 16.0, fg.1, Align::Left));
    // Two columns of sections: a heading, then a label and its value a row.
    let col = (right - left - s(24.0)) / 2;
    let row = s(21.0);
    let section = |c: &mut Canvas, x: i32, y: &mut i32, title: &str, rows: &[(&str, String, Rgba)]| {
        c.rect(x, *y + s(4.0), s(3.0).max(2), s(12.0), ORANGE);
        c.text(title, x + s(9.0), *y, Style { upper: true, ..style(Face::Heading, 14.0, PINK, Align::Left) });
        *y += s(20.0);
        for (label, value, colour) in rows {
            c.text(label, x, *y, style(Face::Light, 14.0, DIM, Align::Left));
            c.text(value, x + col, *y, style(Face::Body, 14.0, *colour, Align::Right));
            *y += row;
        }
        *y += s(8.0);
    };
    let size = |[a, b]: [u32; 2]| format!("{a}x{b}");
    let picture = match r.scene {
        Some(scene) => format!("{} → {}", size(scene), size(r.output)),
        None => size(r.output),
    };
    let upscale = match &r.dlss {
        Some((mode, Some(model))) => format!("DLSS {mode} · {model}"),
        Some((mode, None)) => format!("DLSS {mode}"),
        None => tr("o do jogo", "the game's", "el del juego").to_owned(),
    };
    let on_off = |on: bool| if on { tr("ligado", "on", "activado") } else { tr("desligado", "off", "desactivado") }.to_owned();
    let (mut y1, mut y2) = (s(138.0), s(138.0));
    let x2 = left + col + s(24.0);
    section(&mut c, left, &mut y1, tr("Imagem", "Picture", "Imagen"), &[
        (tr("Console", "Console", "Consola"), if r.series_s { "Series S" } else { "Series X" }.to_owned(), WHITE),
        (tr("Cena", "Scene", "Escena"), picture, WHITE),
        ("Upscaler", upscale, WHITE),
        (tr("Ray tracing completo", "Full ray tracing", "Ray tracing completo"), on_off(r.rays), if r.rays { ORANGE } else { WHITE }),
    ]);
    let vram_full = r.vram_budget > 0.0 && r.vram / r.vram_budget > 0.92;
    section(&mut c, left, &mut y1, tr("Placa de vídeo", "Graphics card", "Tarjeta gráfica"), &[
        (tr("Ocupada", "Busy", "Ocupada"), format!("{:.1} ms", r.gpu_busy), WHITE),
        (tr("Esperando a placa", "Waiting for it", "Esperando la tarjeta"), format!("{:.1} ms", r.gpu_wait), WHITE),
        (tr("Desenhos", "Draws", "Dibujos"), format!("{:.0} ({:.0} {})", r.draws, r.dropped, tr("fora", "out", "fuera")), WHITE),
        (tr("Memória", "Memory", "Memoria"), format!("{:.1} / {:.1} GB", r.vram, r.vram_budget), if vram_full { RED } else { WHITE }),
    ]);
    section(&mut c, x2, &mut y2, tr("Processador e RAM", "Processor and RAM", "Procesador y RAM"), &[
        ("CPU", format!("{} {:.0}% · PC {:.0}%", tr("jogo", "game", "juego"), r.cpu_game, r.cpu_pc), WHITE),
        (tr("RAM do jogo", "Game's RAM", "RAM del juego"), format!("{:.1} GB", r.ram), WHITE),
        (tr("RAM livre", "Free RAM", "RAM libre"), format!("{:.1} / {:.0} GB", r.free, r.total), if r.free < 2.0 { RED } else { WHITE }),
        (tr("Ainda dá para usar", "Commit left", "Aún disponible"), format!("{:.1} GB", r.commit_left), if r.commit_left < 4.0 { ORANGE } else { WHITE }),
    ]);
    // The last two minutes, newest on the right.
    c.rect(x2, y2 + s(4.0), s(3.0).max(2), s(12.0), ORANGE);
    c.text(tr("Últimos 2 minutos", "Last 2 minutes", "Últimos 2 minutos"), x2 + s(9.0), y2, Style { upper: true, ..style(Face::Heading, 14.0, PINK, Align::Left) });
    y2 += s(20.0);
    let graphs: [(&str, Rgba); 4] = [("FPS", CYAN), ("CPU", PINK), ("RAM", ORANGE), ("VRAM", VIOLET)];
    let (gx, gw, gh) = (x2 + s(44.0), col - s(44.0), s(16.0));
    for (i, (name, colour)) in graphs.iter().enumerate() {
        let top = y2 + i as i32 * (gh + s(7.0));
        c.text(name, x2, top + gh / 2 - s(8.0), style(Face::Heading, 13.0, *colour, Align::Left));
        c.rect(gx, top, gw, gh, Rgba(255, 255, 255, 12));
        if let Some(samples) = history.get(i) {
            for x in 0..gw {
                let back = (gw - 1 - x) as usize * samples.len().max(1) / gw.max(1) as usize;
                let Some(&value) = samples.len().checked_sub(1 + back).and_then(|at| samples.get(at)) else { continue };
                let tall = (value.clamp(0.0, 1.0) * gh as f32).round() as i32;
                c.rect(gx + x, top + gh - tall, 1, tall, *colour);
            }
        }
    }
    if more {
        let graphs_end = y2 + 4 * (s(16.0) + s(7.0));
        let mut y = y1.max(graphs_end) + s(8.0);
        c.hline(left, y - s(6.0), right - left, LINE);
        c.text(tr("Mais informações", "More", "Más información"), left, y, Style { upper: true, ..style(Face::Heading, 16.0, ORANGE, Align::Left) });
        y += s(26.0);
        let (mut ya, mut yb) = (y, y);
        let or_dash = |v: &str| if v.is_empty() { "-".to_owned() } else { v.to_owned() };
        let (avg, low) = if r.avg > 0.0 {
            (format!("{:.1}", r.avg), format!("{:.1}", r.low))
        } else {
            ("-".to_owned(), "-".to_owned())
        };
        section(&mut c, left, &mut ya, tr("Desempenho (2 min)", "Performance (2 min)", "Rendimiento (2 min)"), &[
            (tr("FPS médio", "Average FPS", "FPS medio"), avg, WHITE),
            (tr("1% mais lentos", "1% low", "1% más lentos"), low, if r.avg > 0.0 && r.low < 20.0 { ORANGE } else { WHITE }),
            (tr("Modo", "Mode", "Modo"), or_dash(&r.mode), CYAN),
            (tr("Limite de fps", "Frame rate cap", "Límite de fps"), or_dash(&r.fps_cap), WHITE),
        ]);
        // The card's memory past what Windows lets it have: the rest went to the PC's RAM.
        let over = if r.vram_budget > 0.0 && r.vram > r.vram_budget + 0.05 { r.vram - r.vram_budget } else { 0.0 };
        section(&mut c, x2, &mut yb, tr("Este PC", "This PC", "Este PC"), &[
            (tr("Placa", "Card", "Tarjeta"), or_dash(&r.card), WHITE),
            (tr("Processador", "Processor", "Procesador"), or_dash(&r.cpu), WHITE),
            (tr("Placa na RAM do PC", "Card in the PC's RAM", "Tarjeta en la RAM"), format!("{:.1} GB", r.shared), if over > 0.0 { RED } else { WHITE }),
            (tr("Shaders sendo feitos", "Shaders being made", "Shaders en preparación"), format!("{}", r.making), if r.making > 0 { ORANGE } else { WHITE }),
        ]);
        // What is wrong, in red: a player's screenshot says it.
        let mut warn_y = ya.max(yb);
        let mut warn = |c: &mut Canvas, text: String| {
            c.text(&text, left, warn_y, style(Face::Body, 14.0, RED, Align::Left));
            warn_y += s(19.0);
        };
        if over > 0.0 {
            warn(&mut c, format!("{} {:.1} GB {}", tr("Placa cheia:", "Card full:", "Tarjeta llena:"), over, tr("foram para a RAM", "went to the RAM", "fueron a la RAM")));
        }
        if r.total > 0.0 && (r.free < 1.5 || r.commit_left < 2.0) {
            warn(&mut c, tr("RAM quase cheia: o Windows usa o disco", "RAM almost full: Windows uses the disk", "RAM casi llena: Windows usa el disco").to_owned());
        }
        if r.cpu_pc >= 95.0 && r.cpu_pc - r.cpu_game >= 15.0 {
            warn(&mut c, format!("{} {:.0}% {}", tr("Outros programas:", "Other programs:", "Otros programas:"), r.cpu_pc - r.cpu_game, tr("do processador", "of the processor", "del procesador")));
        }
        if r.making > 0 {
            warn(&mut c, tr("Engasgos: o jogo ainda está montando shaders (passa sozinho)", "Stutter: the game is still making shaders (it clears by itself)", "Tirones: el juego aún prepara shaders (pasa solo)").to_owned());
        }
    }
    let foot = h - s(24.0);
    c.hline(left, foot - s(6.0), right - left, LINE);
    c.text(
        &format!("{} {:.0} µs  ·  {}", tr("este painel", "this panel", "este panel"), r.cost, env!("DONNIE_BUILD")),
        left,
        foot,
        style(Face::Light, 12.0, DIM, Align::Left),
    );
    c
}


/// The buffers of a box that size and format.
struct Buffers {
    shape: Shape,
    format: DXGI_FORMAT,
    scale: u32,
    pitch: u32,
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    card: ID3D12Resource,
    /// The upload written last.
    turn: usize,
    /// It is not in the card's buffer yet.
    fresh: bool,
}

// SAFETY: free-threaded resources, and memory only written under the presenter's lock.
unsafe impl Send for Buffers {}

impl Buffers {
    fn new(host: &Host, shape: Shape, format: DXGI_FORMAT, scale: u32) -> Option<Buffers> {
        let (width, height) = size(shape, scale);
        let pitch = (width * colours(format)?[0].len() as u32).next_multiple_of(256);
        let bytes = u64::from(pitch) * u64::from(height);
        let uploads = (0..UPLOADS).map(|_| host.upload_buffer(bytes)).collect::<Option<Vec<_>>>()?;
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut card: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a buffer.
        unsafe {
            host.device
                .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut card)
                .ok()?;
        }
        Some(Buffers { shape, format, scale, pitch, uploads, card: card?, turn: 0, fresh: false })
    }

    fn write(&mut self, lines: &[String], graphs: &[Vec<f32>]) {
        let Some(colours) = colours(self.format) else { return };
        let picture = painted(lines, graphs, self.shape, self.scale, colours, self.pitch as usize);
        self.turn = (self.turn + 1) % UPLOADS;
        // SAFETY: a mapped upload buffer of the picture's size, which the card read a second or more ago.
        unsafe { std::ptr::copy_nonoverlapping(picture.as_ptr(), self.uploads[self.turn].1, picture.len()) };
        self.fresh = true;
    }

    /// Records the copy of the box onto `back` (of `width` x `height`, in the
    /// state to be copied into), its upper left corner at `at`.
    fn copy(&mut self, list: &ID3D12GraphicsCommandList, back: &ID3D12Resource, at: (u32, u32), (width, height): (u32, u32)) {
        let (w, h) = size(self.shape, self.scale);
        if at.0 >= width || at.1 >= height {
            return;
        }
        // SAFETY: an open list and live resources; the box lies within both.
        unsafe {
            if std::mem::take(&mut self.fresh) {
                list.CopyResource(&self.card, &self.uploads[self.turn].0);
                crate::barstat::rb(list, &[transition(&self.card, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            }
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&self.card),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0,
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: self.format,
                            Width: w,
                            Height: h,
                            Depth: 1,
                            RowPitch: self.pitch,
                        },
                    },
                },
            };
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(back),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let part = D3D12_BOX { left: 0, top: 0, front: 0, right: w.min(width - at.0), bottom: h.min(height - at.1), back: 1 };
            list.CopyTextureRegion(&to, at.0, at.1, 0, &from, Some(&part));
        }
    }
}

/// The panel of a presenter.
pub(super) struct Panel {
    since: Instant,
    frames: u32,
    last: Instant,
    worst: f64,
    /// What this took since the last text.
    cost: Duration,
    before: Counters,
    readout: Option<Readout>,
    changed: bool,
    /// Its picture on the card, the size of the box.
    overlay: Option<Overlay>,
    failed: bool,
    /// The picture's size, as the last draw had it.
    output: (u32, u32),
    /// The graphs' samples, 0 to 1 of their scales ([`GRAPHS`]).
    history: Vec<Vec<f32>>,
    /// [`cpu_times`] at the last text, and when.
    cpu: Option<((u64, u64, u64), Instant)>,
    /// The frame times of the last two minutes, for MORE's average and 1 % low.
    times: Times,
    /// Whether the picture on the card is MORE's (the box's size changes with it).
    painted_more: bool,
}

impl Panel {
    pub(super) fn new() -> Panel {
        let now = Instant::now();
        Panel {
            since: now,
            frames: 0,
            last: now,
            worst: 0.0,
            cost: Duration::ZERO,
            before: Counters::default(),
            readout: None,
            changed: false,
            overlay: None,
            failed: false,
            output: (0, 0),
            history: vec![Vec::new(); GRAPHS as usize],
            cpu: None,
            times: Times::default(),
            painted_more: false,
        }
    }

    /// The PC's numbers now, and a sample for each graph.
    fn sample(&mut self, fps: f64, host: &Host) -> Pc {
        let now = (cpu_times(), Instant::now());
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let (cpu_game, cpu_pc) = match self.cpu.replace(now) {
            Some((before, at)) => cpu_percent(before, now.0, (now.1 - at).as_secs_f64(), cores),
            None => (0.0, 0.0),
        };
        let (free, total, commit_left) = pc_memory();
        let (_, private) = process_memory();
        let [budget, used, ..] = host.video_memory().unwrap_or_default();
        let ratio = |a: u64, b: u64| if b == 0 { 0.0 } else { a as f32 / b as f32 };
        let samples = [(fps / 60.0) as f32, (cpu_game / 100.0) as f32, ratio(private, total), ratio(used, budget)];
        for (graph, sample) in self.history.iter_mut().zip(samples) {
            if graph.len() == HISTORY {
                graph.remove(0);
            }
            graph.push(sample);
        }
        Pc { cpu_game, cpu_pc, free, total, commit_left }
    }

    /// F3: shown, then MORE, then hidden.
    fn f3(&mut self) {
        if !shown().load(Ordering::Relaxed) {
            more().store(false, Ordering::Relaxed);
            shown().store(true, Ordering::Relaxed);
        } else if !more().swap(true, Ordering::Relaxed) {
            self.changed = true;
        } else {
            more().store(false, Ordering::Relaxed);
            shown().store(false, Ordering::Relaxed);
        }
    }

    /// A frame was presented; `line`: the counters go back to 0 right behind
    /// this call. (Not shown it asks for the key's state and no more.)
    pub(super) fn frame(&mut self, line: bool) {
        super::playtest::frame();
        if let Some(kind) = flush_pressed() {
            crate::resource::ask_flush(kind);
        }
        if pressed() {
            self.f3();
        }
        if !shown().load(Ordering::Relaxed) {
            self.frames = 0;
            return;
        }
        let now = Instant::now();
        if self.frames == 0 && now - self.last > 2 * EVERY {
            // (Shown from here on.)
            (self.since, self.last, self.worst, self.before) = (now, now, 0.0, Counters::now());
            self.frames = 0;
            self.times = Times::default();
        }
        if self.frames > 0 || now != self.last {
            self.times.push(((now - self.last).as_secs_f64() * 1e3) as f32);
        }
        self.frames += 1;
        self.worst = self.worst.max((now - self.last).as_secs_f64() * 1e3);
        self.last = now;
        let elapsed = now - self.since;
        if elapsed < EVERY && !(line && elapsed * 2 >= EVERY) {
            return;
        }
        let Some(host) = super::host() else { return };
        let frames = f64::from(self.frames);
        let counters = Counters::now();
        let c = counters.since(self.before, frames);
        self.before = counters;
        let cost = self.cost.as_secs_f64() * 1e6 / frames;
        let ms = elapsed.as_secs_f64() * 1e3 / frames;
        let pc = self.sample(1e3 / ms.max(0.001), host);
        let mut r = readout(&c, ms, self.worst, cost, pc, self.output, host);
        (r.avg, r.low) = self.times.rates();
        self.readout = Some(r);
        self.changed = true;
        (self.since, self.frames, self.worst) = (now, 0, 0.0);
        self.cost = now.elapsed();
    }

    /// Records the copy of the box onto `back`, a buffer of the swap chain of
    /// that size and format in the state to be copied into.
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
    ) {
        if !shown().load(Ordering::Relaxed) || self.failed {
            return;
        }
        let Some(readout) = &self.readout else { return };
        let began = Instant::now();
        self.output = (width, height);
        // Not the title's: the frame recorder leaves it out.
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let more = more().load(Ordering::Relaxed);
        let changed = std::mem::take(&mut self.changed) || more != self.painted_more;
        self.painted_more = more;
        let canvas = changed.then(|| paint(readout, &self.history, height, more));
        if let Some(canvas) = &canvas
            && self.overlay.as_ref().is_none_or(|o| !o.fits(format, canvas.w, canvas.h))
        {
            // (What the card may still read stays: a picture's size changes once or twice in a run.)
            std::mem::forget(self.overlay.take());
            match Overlay::new(host, format, canvas.w, canvas.h) {
                Ok(overlay) => self.overlay = Some(overlay),
                Err(e) => {
                    tracing::warn!(error = %e, "stats panel: no overlay");
                    self.failed = true;
                    return;
                }
            }
        }
        let Some(overlay) = &mut self.overlay else { return };
        if let Some(canvas) = &canvas {
            overlay.upload(list, canvas);
        }
        overlay.draw(host, list, back);
        self.cost += began.elapsed();
    }
}

/// How long the start's notice stays.
const NOTICE_FOR: Duration = Duration::from_secs(30);
/// The longest notice line, in characters.
const NOTICE_COLUMNS: u32 = 52;

/// What this card does for frame generation, said at the top of the picture
/// for the first [`NOTICE_FOR`] of a run (`crate::streamline::notice`); in
/// every build, nothing without a notice.
pub(super) struct Notice {
    lines: Vec<String>,
    shape: Shape,
    since: Option<Instant>,
    buffers: Option<Buffers>,
    written: bool,
    done: bool,
}

impl Notice {
    pub(super) fn new() -> Notice {
        // The first start of a new donnie.exe says first that it restarts by itself (menu.rs).
        let warmup = super::menu::warmup_seconds().map(super::menu::warmup_notice).unwrap_or_default();
        // What the start itself has to say comes before both, with an empty line after it.
        let mut start = crate::start_notice::lines();
        if !start.is_empty() {
            start.push(String::new());
        }
        // The menu's overlay shows the notice now, in its style and language (`menu::start_notice`);
        // this one, in dots, only with `DONNIE_NOTICE=dots` (what the start itself says, always).
        let wanted = std::env::var_os("DONNIE_NOTICE").is_some_and(|v| v == "dots");
        let lines: Vec<String> = if wanted {
            start.into_iter().chain(warmup).chain(crate::streamline::notice()).map(|l| l.to_ascii_uppercase()).collect()
        } else {
            start.into_iter().map(|l| l.to_ascii_uppercase()).collect()
        };
        let columns = lines.iter().map(|l| l.len() as u32).max().unwrap_or(0).min(NOTICE_COLUMNS);
        let shape = Shape { columns, lines: lines.len() as u32, graphs: 0 };
        Notice { done: lines.is_empty(), lines, shape, since: None, buffers: None, written: false }
    }

    /// Records the copy of the notice onto `back` (as [`Panel::draw`]), at
    /// the top in the middle, while it is due.
    pub(super) fn draw(&mut self, host: &Host, list: &HostList, back: &ID3D12Resource, (width, height): (u32, u32), format: DXGI_FORMAT) {
        if self.done {
            return;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        if since.elapsed() > NOTICE_FOR {
            // (Its buffers stay: the card may still read them.)
            std::mem::forget(self.buffers.take());
            self.done = true;
            return;
        }
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = scale(height);
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, self.shape, format, scale);
            self.written = false;
            if self.buffers.is_none() {
                self.done = true;
                return;
            }
        }
        let Some(buffers) = &mut self.buffers else { return };
        if !std::mem::replace(&mut self.written, true) {
            buffers.write(&self.lines, &[]);
        }
        let (w, _) = size(self.shape, scale);
        let at = (width.saturating_sub(w) / 2, 24 * scale);
        buffers.copy(&list.list, back, at, (width, height));
    }
}

/// Whether the performance explainer is shown (`DONNIE_ADVISOR=1`; the settings menu's
/// "WHAT LIMITS FPS" changes it).
pub(super) fn advisor_shown() -> &'static AtomicBool {
    static SHOWN: OnceLock<AtomicBool> = OnceLock::new();
    SHOWN.get_or_init(|| AtomicBool::new(crate::switch::on("DONNIE_ADVISOR")))
}

/// The explainer's box: what holds the frame rate back now, and what helps.
const ADVISOR: Shape = Shape { columns: 68, lines: 9, graphs: 0 };
/// The lines [`advice`] may fill; the last two are the first start's ([`FIRST_START`]).
const ADVICE_LINES: usize = 7;

/// F2 was pressed since the last call, with one of our windows in front: the explainer is
/// shown or hidden.
fn f2_pressed() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F2;
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: a plain query.
    let down = unsafe { GetAsyncKeyState(i32::from(VK_F2)) } < 0;
    if DOWN.swap(down, Ordering::Relaxed) || !down {
        return false;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut process) };
    process == std::process::id()
}

/// How long the explainer is shown on the first start of a build, whether it is asked for.
const FIRST_START_FOR: Duration = Duration::from_secs(60);
/// What it says then, below the advice.
const FIRST_START: [&str; 2] = [
    "SHOWN FOR 1 MINUTE ON THE FIRST START OF A NEW BUILD, TO SAY WHAT",
    "THE GAME IS DOING. KEEP IT ON: F2, OR F1 > WHAT LIMITS FPS (F2)",
];

/// Whether this is the first start of this build here: its mark
/// (`%LOCALAPPDATA%\donnie\advisor-shown\<build>`) is written now, so the next start is not.
/// Only with `DONNIE_ADVISOR_FIRST=1`: donnie's own notices are the menu's (in its style and
/// language), and this box, in English, came up over the game's first screens by itself.
/// F2 and F1's WHAT LIMITS FPS still show it.
fn first_start_of_build() -> bool {
    if std::env::var_os("DONNIE_ADVISOR_FIRST").is_none_or(|v| v != "1") {
        return false;
    }
    let Some(home) = std::env::var_os("LOCALAPPDATA") else { return false };
    let build: String = env!("DONNIE_BUILD").chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let mark = std::path::Path::new(&home).join("donnie").join("advisor-shown").join(build);
    if mark.exists() {
        return false;
    }
    let _ = std::fs::create_dir_all(mark.parent().unwrap_or(&mark));
    // (Unwritten, it is shown again at the next start: no harm.)
    let _ = std::fs::write(&mark, "the performance explainer was shown on this build's first start\r\n");
    true
}

/// What a half second of play said, for [`advice`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sample {
    fps: f64,
    /// A frame's time, the card's busy part of it and the submitting thread's wait for the card.
    ms: f64,
    gpu_ms: f64,
    wait_ms: f64,
    /// Pipelines being made, and draws a frame skipped for want of one.
    making: u64,
    dropped: f64,
    /// Video memory in use and the budget, in GB.
    vram: f64,
    budget: f64,
    /// The frame rate cap (0: none), ray tracing, the upscaler's mode, frame generation's factor.
    cap: f64,
    rays: bool,
    dlss: Option<&'static str>,
    framegen: u32,
}

/// The explainer's lines for `s`: a headline, then each cause with what helps.
fn advice(s: &Sample) -> Vec<String> {
    let mut out = vec![format!("{:.0} FPS  ({:.1} MS PER FRAME)", s.fps, s.ms)];
    let mut add = |what: String, help: &str| {
        if out.len() + 2 <= ADVICE_LINES {
            out.push(what);
            out.push(format!("  TRY: {help}"));
        }
    };
    let capped = s.cap > 0.0 && s.fps >= s.cap * 0.95;
    let gpu = s.gpu_ms >= s.ms * 0.85 || s.wait_ms >= s.ms * 0.25;
    let gpu_help = if s.rays {
        "TURN OFF RAY TRACING IN F1, OR PICK A LOWER DLSS MODE"
    } else if matches!(s.dlss, Some("quality" | "dlaa") | None) {
        "SET DLSS TO BALANCED OR PERFORMANCE IN F1"
    } else if s.framegen < 2 {
        "TURN ON FRAME GENERATION IN F1"
    } else {
        "PICK A LOWER DLSS MODE OR A SMALLER RESOLUTION"
    };
    let gpu_line = |lead: &str| format!("{lead}: YOUR GPU IS FULLY BUSY ({:.0} OF EVERY {:.0} MS)", s.gpu_ms, s.ms);
    if s.making > 0 {
        // The processor is making them: what it says of the CPU then is the compiling.
        add(
            format!("LIMIT: {} SHADERS STILL COMPILING (STUTTER, MISSING OBJECTS)", s.making),
            "WAIT, IT CLEARS BY ITSELF. RUN THE PRELOAD BEFORE PLAYING",
        );
        if gpu {
            add(gpu_line("ALSO"), gpu_help);
        }
    } else if capped {
        add(format!("LIMIT: THE FRAME RATE CAP ({:.0} FPS)", s.cap), "RAISE FRAME RATE CAP IN F1");
    } else if gpu {
        add(gpu_line("LIMIT"), gpu_help);
    } else {
        let help = if s.framegen < 2 {
            "TURN ON FRAME GENERATION IN F1. LOWER GRAPHICS WILL NOT HELP"
        } else {
            "CLOSE BACKGROUND APPS. LOWER GRAPHICS WILL NOT HELP"
        };
        let idle = (s.ms - s.gpu_ms).max(0.0);
        add(format!("LIMIT: YOUR CPU (THE GPU WAITS {idle:.0} OF EVERY {:.0} MS)", s.ms), help);
    }
    if s.budget > 0.0 && s.vram >= s.budget * 0.97 {
        add(
            format!("ALSO: VIDEO MEMORY IS FULL ({:.1} OF {:.1} GB)", s.vram, s.budget),
            "A LOWER DLSS MODE, OR CLOSE APPS THAT USE THE GPU",
        );
    }
    if s.making == 0 && s.dropped >= 1.0 {
        add(
            format!("NOTE: {:.0} DRAWS SKIPPED, THEIR SHADERS CANNOT BE CONVERTED YET", s.dropped),
            "NOTHING ON YOUR SIDE. A LATER BUILD FIXES THESE",
        );
    }
    out
}

/// The explainer at the top in the middle (`DONNIE_ADVISOR=1`, or F1): what limits the frame
/// rate now (shaders being made, video memory, the card, the processor or the cap) and what
/// helps, made again twice a second from the stats panel's counters.
pub(super) struct Advisor {
    since: Instant,
    frames: u32,
    before: Counters,
    lines: Vec<String>,
    changed: bool,
    buffers: Option<Buffers>,
    failed: bool,
    /// The first start of this build ([`first_start_of_build`]): shown for [`FIRST_START_FOR`]
    /// from when it is first drawn, whether it is asked for.
    first: bool,
    first_since: Option<Instant>,
}

impl Advisor {
    /// Whether it is shown now: asked for, or the first start's minute.
    fn on(&self) -> bool {
        advisor_shown().load(Ordering::Relaxed) || self.first
    }

    pub(super) fn new() -> Advisor {
        Advisor {
            since: Instant::now(),
            frames: 0,
            before: Counters::default(),
            lines: Vec::new(),
            changed: false,
            buffers: None,
            failed: false,
            first: first_start_of_build(),
            first_since: None,
        }
    }

    /// A frame was presented.
    pub(super) fn frame(&mut self) {
        if f2_pressed() {
            // On during the first start's minute: kept on. Off: off, that minute too.
            let on = !self.on();
            advisor_shown().store(on, Ordering::Relaxed);
            self.first = false;
            self.changed = true;
        }
        if self.first_since.is_some_and(|at| at.elapsed() >= FIRST_START_FOR) {
            self.first = false;
            self.changed = true;
        }
        if !self.on() {
            self.frames = 0;
            return;
        }
        let now = Instant::now();
        if self.frames == 0 {
            (self.since, self.before) = (now, Counters::now());
        }
        self.frames += 1;
        let elapsed = now - self.since;
        if elapsed < EVERY || self.frames < 2 {
            return;
        }
        let Some(host) = super::host() else { return };
        let frames = f64::from(self.frames - 1);
        let counters = Counters::now();
        let c = counters.since(self.before, frames);
        self.before = counters;
        let ms = elapsed.as_secs_f64() * 1e3 / frames;
        let [budget, used, _, _] = host.video_memory().unwrap_or_default();
        let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
        let dlss = crate::streamline::upscaled_lately().map(|(mode, ..)| mode);
        let dlss = dlss.and_then(|m| {
            ["quality", "balanced", "performance", "ultraperformance", "dlaa"].into_iter().find(|k| m.eq_ignore_ascii_case(k))
        });
        let cap = std::env::var("DONNIE_MENU_FPS").ok().and_then(|v| v.parse::<f64>().ok()).filter(|&c| c < 1000.0);
        let sample = Sample {
            fps: 1e3 / ms.max(0.001),
            ms,
            gpu_ms: ms - (c[1] / 1e3).min(ms),
            wait_ms: c[3] / 1e3,
            making: crate::pipeline::making(),
            dropped: c[8],
            vram: gb(used),
            budget: gb(budget),
            cap: cap.unwrap_or(0.0),
            rays: std::env::var_os("DONNIE_BVH_BUILDER").is_some_and(|v| v == "1"),
            dlss,
            framegen: crate::streamline::shown_per_frame(),
        };
        self.lines = advice(&sample);
        self.changed = true;
        (self.since, self.frames) = (now, 1);
    }

    /// Records the copy of the box onto `back` (as [`Panel::draw`]), at the top in the middle;
    /// not while the start's notice has that place.
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
        notice: bool,
    ) {
        if notice || !self.on() || self.lines.is_empty() || self.failed {
            return;
        }
        if self.first && self.first_since.is_none() {
            self.first_since = Some(Instant::now());
        }
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = scale(height);
        if self.buffers.as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
            std::mem::forget(self.buffers.take());
            self.buffers = Buffers::new(host, ADVISOR, format, scale);
            self.failed = self.buffers.is_none();
            self.changed = true;
        }
        let Some(buffers) = &mut self.buffers else { return };
        if std::mem::take(&mut self.changed) {
            let mut lines = self.lines.clone();
            lines.resize(ADVICE_LINES, String::new());
            if self.first && !advisor_shown().load(Ordering::Relaxed) {
                lines.extend(FIRST_START.map(str::to_owned));
            }
            lines.resize(ADVISOR.lines as usize, String::new());
            buffers.write(&lines, &[]);
        }
        let (w, _) = size(ADVISOR, scale);
        buffers.copy(&list.list, back, (width.saturating_sub(w) / 2, 0), (width, height));
    }
}

impl Notice {
    /// Whether the start's notice is still due.
    pub(super) fn showing(&self) -> bool {
        !self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of the F3 panel as the game paints it, with numbers of an example run (an RTX
    /// card with DLSS and 2x frame generation) and made-up two-minute graphs, over a plain dark
    /// ground: `DONNIE_PRINTS=<folder> cargo test -p donnie-gpu --lib -- --ignored panel_print`.
    #[test]
    fn f3_shows_then_more_then_hides() {
        // (The key itself is the window's; what each press does is this.)
        let mut panel = Panel::new();
        shown().store(false, Ordering::Relaxed);
        more().store(false, Ordering::Relaxed);
        panel.f3();
        assert!(shown().load(Ordering::Relaxed) && !more().load(Ordering::Relaxed));
        panel.f3();
        assert!(shown().load(Ordering::Relaxed) && more().load(Ordering::Relaxed));
        panel.f3();
        assert!(!shown().load(Ordering::Relaxed) && !more().load(Ordering::Relaxed));
    }

    #[test]
    fn the_average_and_the_1_percent_low_are_of_the_last_two_minutes() {
        let mut t = Times::default();
        assert_eq!(t.rates(), (0.0, 0.0));
        // 99 frames of 20 ms and one of 100 ms: 2 s for 100 frames, the slowest 1 % at 10 fps.
        for _ in 0..99 {
            t.push(20.0);
        }
        t.push(100.0);
        let (avg, low) = t.rates();
        assert!((avg - 1e3 * 100.0 / 2080.0).abs() < 1e-6, "{avg}");
        assert!((low - 10.0).abs() < 1e-6, "{low}");
        for _ in 0..4000 {
            t.push(40.0);
        }
        assert_eq!(t.rates(), (25.0, 25.0));
    }

    #[test]
    fn the_brand_banner_decodes_to_the_head_s_size() {
        let (w, h) = BANNER_SIZE;
        let pixels = banner();
        assert_eq!(pixels.len(), (w * h * 4) as usize, "WIC decodes docs/marca/donnie-header.jpg");
        // A real picture, not a blank: the art has colour in it.
        assert!(pixels.chunks(4).any(|p| p[0] != p[1] || p[1] != p[2]));
    }

    #[test]
    fn a_card_and_a_processor_are_named_short() {
        assert_eq!(short_card("NVIDIA GeForce RTX 3080", 10240 << 20), "RTX 3080 · 10 GB");
        assert_eq!(short_card("", 0), "");
        assert_eq!(short_cpu("AMD Ryzen 7 9800X3D 8-Core Processor"), "Ryzen 7 9800X3D");
        assert_eq!(short_cpu("Intel(R) Core(TM) i5-9400F CPU @ 2.90GHz"), "Core i5-9400F");
    }

    #[test]
    #[ignore = "writes a picture; run by hand"]
    fn panel_print() {
        let Some(dir) = std::env::var_os("DONNIE_PRINTS").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let r = Readout {
            fps: 41.6, ms: 24.0, worst: 61.0, series_s: false, scene: Some([1708, 960]), output: [2560, 1440],
            dlss: Some(("Quality".to_owned(), Some('K'))), framegen: 2, fsr: false, rays: false,
            gpu_busy: 19.2, gpu_wait: 3.1, draws: 4120.0, dropped: 0.0, ram: 16.8, vram: 9.4, vram_budget: 11.2,
            cpu_game: 38.0, cpu_pc: 46.0, free: 9.6, total: 32.0, commit_left: 21.3, cost: 180.0,
            mode: "Personalizado".to_owned(), fps_cap: "Sem limite".to_owned(),
            card: short_card("NVIDIA GeForce RTX 4070", 12282 << 20), cpu: short_cpu("AMD Ryzen 7 5800X3D 8-Core Processor"),
            shared: 0.4, avg: 40.8, low: 27.3, making: 0,
        };
        let wave = |base: f32, swing: f32, k: f32| (0..240).map(|i| base + swing * (i as f32 * k).sin()).collect::<Vec<f32>>();
        let history = [wave(0.68, 0.08, 0.11), wave(0.40, 0.06, 0.07), wave(0.52, 0.01, 0.02), wave(0.84, 0.02, 0.05)];
        for (locale, tag) in [("pt-BR", "pt"), ("en-US", "en")] {
            // SAFETY: this test runs by itself (ignored, run by hand).
            unsafe { std::env::set_var(super::super::menu::UI_LANG_VAR, locale) };
            for (more, name) in [(false, "f3"), (true, "f3-mais")] {
            let c = paint(&r, &history, 1080, more);
            let (w, h) = (c.w, c.h);
            let mut raw = Vec::with_capacity((w as usize * 3 + 1) * h as usize);
            for row in c.pixels().chunks_exact(w as usize * 4) {
                raw.push(0);
                for px in row.chunks_exact(4) {
                    let inv = 255 - u32::from(px[3]);
                    raw.extend([40u32, 44, 60].iter().enumerate().map(|(k, g)| (u32::from(px[k]) + g * inv / 255).min(255) as u8));
                }
            }
            std::fs::write(dir.join(format!("donnie-{name}-{tag}.png")), crate::screenshot::encode_png(w, h, &raw)).unwrap();
            }
        }
        // SAFETY: as above.
        unsafe { std::env::remove_var(super::super::menu::UI_LANG_VAR) };
    }

    /// Every character the lines use has its own picture, and no two look
    /// alike.
    #[test]
    fn characters_differ() {
        let used: Vec<u8> = (b'0'..=b'9').chain(b'A'..=b'Z').chain(*b"./- %:").collect();
        for (i, a) in used.iter().enumerate() {
            assert_ne!(glyph(*a), glyph(b'#'), "{} has a picture", *a as char);
            assert!(glyph(*a).iter().all(|row| row >> GLYPH.0 == 0));
            for b in &used[i + 1..] {
                assert_ne!(glyph(*a), glyph(*b), "{} {}", *a as char, *b as char);
            }
        }
    }

    /// The frame generation line fits the box and says what is shown.
    #[test]
    fn generated_frames_are_told() {
        use crate::streamline::FramegenReading::*;
        assert_eq!(generated(27.5, Off), "FRAME GEN OFF");
        assert_eq!(generated(27.5, Dlss(None)), "FRAME GEN ON  WAITING FOR PRESENT");
        assert_eq!(generated(27.5, Dlss(Some(0))), "FRAME GEN ON 0X  SHOWN 0.0 FPS");
        assert_eq!(generated(27.5, Dlss(Some(1))), "FRAME GEN ON 1X  SHOWN 27.5 FPS");
        assert_eq!(generated(27.5, Dlss(Some(2))), "FRAME GEN ON 2X  SHOWN 55.0 FPS");
        assert_eq!(generated(27.5, Fsr), "FSR 3 FRAME GEN ON  TARGET 2X");
        assert!(generated(999.9, Dlss(Some(6))).len() <= COLUMNS as usize);
    }

    /// The upscaling line names DLSS's mode and preset, and fits the box.
    #[test]
    fn the_upscaler_is_told() {
        assert_eq!(upscaler(Some(("quality", Some('K')))), "DLSS QUALITY  PRESET K");
        assert_eq!(upscaler(Some(("ultra performance", None))), "DLSS ULTRA PERFORMANCE");
        assert_eq!(upscaler(None), "DLSS OFF  THE TITLE UPSCALES");
        assert!(upscaler(Some(("ultra performance", Some('M')))).len() <= COLUMNS as usize);
    }

    #[test]
    fn a_box_is_painted() {
        let lines = vec!["I".to_owned(), " i".to_owned()];
        for scale in [1, 2, 4] {
            let (width, height) = size(PANEL, scale);
            let pitch = (width * 4).next_multiple_of(256) as usize;
            let colours = colours(DXGI_FORMAT_R10G10B10A2_UNORM).unwrap();
            let picture = painted(&lines, &[], PANEL, scale, colours, pitch);
            assert_eq!(picture.len(), pitch * height as usize);
            let at = |x: u32, y: u32| &picture[y as usize * pitch + x as usize * 4..][..4];
            // The rim is black, the first letter's top row lit in its middle.
            assert_eq!(at(0, 0), colours[0]);
            assert_eq!(at((RIM + 2) * scale, RIM * scale), colours[1]);
            assert_eq!(at((RIM + 2) * scale + scale - 1, RIM * scale + scale - 1), colours[1]);
            assert_eq!(at(RIM * scale, RIM * scale), colours[0]);
            // Small letters are shown as capitals, a line and a cell on.
            assert_eq!(at((RIM + CELL.0 + 2) * scale, (RIM + CELL.1) * scale), colours[1]);
            // Nothing past a line's end.
            assert_eq!(at((RIM + CELL.0 * 2 + 2) * scale, (RIM + CELL.1) * scale), colours[0]);
        }
    }

    /// A graph's newest sample is its rightmost column, as high as its value;
    /// a column with no sample yet is dark but for the dotted bottom line.
    #[test]
    fn graphs_are_bars_of_their_samples() {
        let lines: Vec<String> = Vec::new();
        let graphs = vec![vec![0.0, 1.0], vec![0.5]];
        let top = RIM + LINES * CELL.1;
        let right = RIM + COLUMNS * CELL.0 - 1;
        let at = |x: u32, y: u32| lit(&lines, &graphs, PANEL, x, y);
        // First graph, newest sample 1.0: lit from its top down.
        assert!(at(right, top));
        assert!(at(right, top + GRAPH - 2));
        // The one before it, 0.0: dark above the bottom line.
        assert!(!at(right - 1, top));
        assert!(!at(right - 1, top + GRAPH - 2));
        // No sample further left: dark.
        assert!(!at(right - 5, top + GRAPH - 2));
        // The bottom line is dotted.
        assert_ne!(at(RIM, top + GRAPH - 1), at(RIM + 1, top + GRAPH - 1));
        // Second graph, 0.5: dark at its top, lit near its bottom.
        let second = top + GRAPH + GRAPH_GAP;
        assert!(!at(right, second));
        assert!(at(right, second + GRAPH - 3));
        // The gap between graphs is dark.
        assert!(!at(right, top + GRAPH));
        // The box holds the graphs.
        let (_, height) = size(PANEL, 1);
        assert_eq!(height, top + GRAPHS * (GRAPH + GRAPH_GAP) + RIM);
    }

    /// CPU use in percent: the game's of all processors, the PC's of its
    /// busy time.
    #[test]
    fn cpu_use_is_told_in_percent() {
        // One second on 4 processors; the game used 2 s of CPU; the PC was
        // idle 1 s of 4.
        let (game, pc) = cpu_percent((0, 0, 0), (20_000_000, 10_000_000, 40_000_000), 1.0, 4.0);
        assert!((game - 50.0).abs() < 1e-6);
        assert!((pc - 75.0).abs() < 1e-6);
        assert_eq!(cpu_percent((5, 5, 5), (5, 5, 5), 1.0, 4.0), (0.0, 0.0));
    }

    /// The PC's lines and the legend fit the box.
    #[test]
    fn the_pc_lines_fit() {
        let pc = Pc { cpu_game: 100.0, cpu_pc: 100.0, free: 127 << 30, total: 128 << 30, commit_left: 199 << 30 };
        for line in pc_lines(pc).iter().map(String::as_str).chain([LEGEND]) {
            assert!(line.len() <= COLUMNS as usize, "{line}");
        }
    }

    #[test]
    fn counters_that_went_back_to_nothing_count_from_there() {
        let (mut a, mut b) = (Counters::default(), Counters::default());
        (a.0[0], b.0[0]) = (10, 30);
        (a.0[1], b.0[1]) = (50, 20);
        let c = b.since(a, 10.0);
        assert_eq!((c[0], c[1]), (2.0, 2.0));
    }

    #[test]
    fn the_advisor_names_what_limits_the_frame_rate() {
        let base = Sample {
            fps: 20.0,
            ms: 50.0,
            gpu_ms: 46.0,
            wait_ms: 1.0,
            budget: 10.0,
            vram: 6.0,
            rays: true,
            dlss: Some("quality"),
            ..Sample::default()
        };
        let lines = advice(&base);
        assert!(lines[1].starts_with("LIMIT: YOUR GPU"), "{lines:?}");
        assert!(lines[2].contains("TURN OFF RAY TRACING"), "{lines:?}");
        let cpu = advice(&Sample { gpu_ms: 20.0, ..base });
        assert!(cpu[1].starts_with("LIMIT: YOUR CPU") && cpu[1].contains("WAITS 30"), "{cpu:?}");
        let busy = advice(&Sample { making: 40, dropped: 12.0, vram: 10.0, ..base });
        assert!(busy[1].starts_with("LIMIT: 40 SHADERS") && busy[3].starts_with("ALSO: YOUR GPU") && busy[5].starts_with("ALSO: VIDEO MEMORY"), "{busy:?}");
        assert_eq!(busy.len(), ADVICE_LINES);
        let skipped = advice(&Sample { dropped: 47.0, ..base });
        assert!(skipped[3].starts_with("NOTE: 47 DRAWS SKIPPED"), "{skipped:?}");
        let capped = advice(&Sample { fps: 60.0, ms: 16.7, cap: 60.0, ..base });
        assert!(capped[1].contains("CAP"), "{capped:?}");
        let compiling = advice(&Sample { making: 247, gpu_ms: 39.0, ..base });
        assert!(compiling[1].starts_with("LIMIT: 247 SHADERS") && !compiling.iter().any(|l| l.contains("CPU")), "{compiling:?}");
        let first = FIRST_START.map(str::to_owned);
        for line in lines.iter().chain(&cpu).chain(&busy).chain(&skipped).chain(&capped).chain(&compiling).chain(&first) {
            assert!(line.len() <= ADVISOR.columns as usize, "{line}");
            assert!(line.bytes().all(|b| b == b' ' || glyph(b) != glyph(b'~')), "{line}");
        }
    }

    #[test]
    fn the_panel_is_painted_in_the_menus_style() {
        let r = Readout {
            fps: 26.4, ms: 37.9, worst: 82.0, series_s: false, scene: Some([1706, 960]), output: [2560, 1440],
            dlss: Some(("quality".to_owned(), Some('K'))), framegen: 4, fsr: false, rays: false, gpu_busy: 4.1,
            gpu_wait: 0.6, draws: 6749.0, dropped: 201.0, ram: 28.6, vram: 15.4, vram_budget: 30.2, cpu_game: 48.0,
            cpu_pc: 51.0, free: 30.1, total: 63.6, commit_left: 41.2, cost: 52.0, ..Readout::default()
        };
        let history: Vec<Vec<f32>> = (0..GRAPHS)
            .map(|g| (0..HISTORY).map(|i| (0.3 + 0.25 * ((i as f32 / 17.0 + g as f32).sin() + 1.0) / 2.0).min(1.0)).collect())
            .collect();
        let canvas = paint(&r, &history, 1440, false);
        assert!(canvas.w > 600 && canvas.h > 400, "{}x{}", canvas.w, canvas.h);
        // MORE is taller, with the same width.
        let more = paint(&r, &history, 1440, true);
        assert_eq!(more.w, canvas.w);
        assert!(more.h > canvas.h, "{} over {}", more.h, canvas.h);
        assert!(canvas.pixels().chunks(4).filter(|p| p[3] != 0).count() > (canvas.w * canvas.h / 2) as usize);
        if let Some(path) = std::env::var_os("DONNIE_PANEL_PICTURE") {
            std::fs::write(&path, canvas.pixels()).expect("written");
            std::fs::write(format!("{}.size", path.to_string_lossy()), format!("{} {}", canvas.w, canvas.h)).expect("written");
        }
    }

}
