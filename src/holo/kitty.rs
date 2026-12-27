//! Kitty Graphics Protocol GPU presenter for ShadowTerm, Ghostty 1.4+, Kitty, WezTerm, Konsole.
//! Transmits native HiDPI RGBA32 framebuffers via zero-copy POSIX SHM (`t=s`) locally
//! or chunked base64 (`t=d`) over SSH/WezTerm, placed at `z=-1` (above panel bg, below text).
use super::fb::{PixelFb, fit_fb_size, fit_fb_size_max};
use ratatui::layout::Rect;
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::{self, Write},
    time::{Duration, Instant},
};

#[path = "simd_b64.rs"]
mod simd_b64;

const MAX_SLOTS: usize = 32;
const ID_BASE: u32 = 4200;
// A terminal can initialize its renderer or pause image processing for
// several frames. Bound outstanding work, never expire an unread image.
const SHM_BACKLOG: Duration = Duration::from_secs(2);
const SHM_BUDGET: usize = 64 * 1024 * 1024;
const SHM_HARD_CAP: usize = MAX_SLOTS * 8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GpuMode {
    #[default]
    Disabled,
    KittyShm,
    KittyDirect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GpuCaps {
    pub mode: GpuMode,
    pub cell_w: u16,
    pub cell_h: u16,
}

impl Default for GpuCaps {
    fn default() -> Self {
        Self {
            mode: GpuMode::Disabled,
            cell_w: 10,
            cell_h: 20,
        }
    }
}

impl GpuCaps {
    pub fn detect(cols: u16, rows: u16) -> Self {
        let mode = detect_mode();
        #[cfg(all(unix, not(target_os = "macos")))]
        if mode == GpuMode::KittyShm {
            shm_ring::sweep_once();
        }
        if mode == GpuMode::Disabled {
            return Self::default();
        }
        let (cell_w, cell_h) = detect_cell_pixels(cols, rows);
        Self {
            mode,
            cell_w,
            cell_h,
        }
    }

    pub fn update_size(&mut self, cols: u16, rows: u16) {
        if self.mode != GpuMode::Disabled {
            let (cw, ch) = detect_cell_pixels(cols, rows);
            self.cell_w = cw;
            self.cell_h = ch;
        }
    }

    pub fn enabled(self) -> bool {
        self.mode != GpuMode::Disabled
    }
}

fn gpu_blocked_by(
    gpu_env: Option<&str>,
    has_tmux: bool,
    has_sty: bool,
    has_no_color: bool,
) -> bool {
    let disabled = gpu_env.is_some_and(|v| v == "0" || v.eq_ignore_ascii_case("off"));
    disabled || has_tmux || has_sty || has_no_color
}

fn gpu_blocked_by_env() -> bool {
    gpu_blocked_by(
        std::env::var("CYBERCENTER_GPU").ok().as_deref(),
        std::env::var_os("TMUX").is_some(),
        std::env::var_os("STY").is_some(),
        std::env::var_os("NO_COLOR").is_some(),
    )
}

fn is_shadowterm_env(term_program: &str) -> bool {
    term_program.eq_ignore_ascii_case("shadowterm")
}

fn is_shm_family(term: &str, prog: &str, has_ghostty_dir: bool, has_kitty_win: bool) -> bool {
    is_shadowterm_env(prog)
        || prog.eq_ignore_ascii_case("ghostty")
        || has_ghostty_dir
        || has_kitty_win
        || term.contains("shadowterm")
        || term.contains("ghostty")
        || term.contains("kitty")
}

fn detect_kitty_family_from(
    term: &str,
    prog: &str,
    has_ghostty_dir: bool,
    has_kitty_win: bool,
    has_konsole_ver: bool,
) -> (bool, bool) {
    if term == "dumb" {
        return (false, false);
    }
    let shm_ok = is_shm_family(term, prog, has_ghostty_dir, has_kitty_win);
    let direct_only = prog.eq_ignore_ascii_case("wezterm") || has_konsole_ver;
    (shm_ok, shm_ok || direct_only)
}

fn detect_kitty_family() -> (bool, bool) {
    let term = std::env::var("TERM").unwrap_or_default();
    if term == "dumb" {
        return (false, false);
    }
    let prog = std::env::var("TERM_PROGRAM").unwrap_or_default();
    detect_kitty_family_from(
        &term,
        &prog,
        std::env::var_os("GHOSTTY_RESOURCES_DIR").is_some(),
        std::env::var_os("KITTY_WINDOW_ID").is_some(),
        std::env::var_os("KONSOLE_VERSION").is_some(),
    )
}

fn suppress_default_scanlines_for(term_program: &str, scanlines_env: Option<&str>) -> bool {
    let forced_on = scanlines_env.is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on"));
    is_shadowterm_env(term_program) && !forced_on
}

fn default_scanlines_suppressed() -> bool {
    let prog = std::env::var("TERM_PROGRAM").unwrap_or_default();
    let override_env = std::env::var("CYBERCENTER_SCANLINES").ok();
    suppress_default_scanlines_for(&prog, override_env.as_deref())
}

fn resolve_gpu_mode(
    blocked: bool,
    shm_cap: bool,
    any_cap: bool,
    remote: bool,
    has_shm: bool,
) -> GpuMode {
    if blocked || !any_cap {
        GpuMode::Disabled
    } else if shm_cap && !remote && has_shm {
        GpuMode::KittyShm
    } else {
        GpuMode::KittyDirect
    }
}

fn detect_mode() -> GpuMode {
    if gpu_blocked_by_env() {
        return GpuMode::Disabled;
    }
    let (shm_cap, any_cap) = detect_kitty_family();
    if !any_cap {
        return GpuMode::Disabled;
    }
    let remote =
        std::env::var_os("SSH_TTY").is_some() || std::env::var_os("SSH_CONNECTION").is_some();
    resolve_gpu_mode(false, shm_cap, any_cap, remote, shm_supported())
}

fn shm_supported() -> bool {
    if cfg!(target_os = "windows") {
        return false;
    }
    if cfg!(target_os = "macos") {
        return true;
    }
    std::path::Path::new("/dev/shm").is_dir()
}

fn detect_cell_pixels(cols: u16, rows: u16) -> (u16, u16) {
    if let Ok(ws) = crossterm::terminal::window_size()
        && ws.width > 0
        && ws.height > 0
    {
        let c = if ws.columns > 0 {
            ws.columns
        } else {
            cols.max(1)
        };
        let r = if ws.rows > 0 { ws.rows } else { rows.max(1) };
        let cw = (ws.width / c).clamp(6, 32);
        let ch = (ws.height / r).clamp(12, 64);
        return (cw, ch);
    }
    (10, 20)
}

#[derive(Default)]
struct SlotState {
    owner: u64,
    area: Rect,
    w: usize,
    h: usize,
    sig: u64,
    scanlines: Option<(bool, [u8; 3])>,
    dirty: bool,
    moved: bool,
    idle_frames: u16,
    fb: PixelFb,
    prev_rgba: Vec<u8>,
    prev_bg: [u8; 3],
}

impl SlotState {
    fn claim(&mut self, owner: u64, was_active: bool) {
        self.idle_frames = 0;
        if !was_active || self.owner != owner {
            self.owner = owner;
            self.sig = 0;
            self.prev_rgba.clear();
        }
    }

    fn bytes_len(&self) -> usize {
        self.w * self.h * 4
    }

    /// Split only at row boundaries inside this transport chunk. Both formats
    /// consume and produce four bytes per pixel, so offsets are identical.
    fn fill<const DIRECT: bool>(&self, offset: usize, dst: &mut [u8]) {
        if dst.is_empty() || self.w == 0 {
            return;
        }
        let src = &self.fb.rgba[offset..offset + dst.len()];
        let Some((strong, [r, g, b])) = self.scanlines else {
            return simd_b64::transform::<DIRECT>(src, dst, None);
        };
        let (step, mul) = if strong { (2, 204) } else { (3, 232) };
        let filter = simd_b64::Scanline {
            bg: [r, g, b, 255],
            mul,
        };
        let stride = self.w * 4;
        let mut row = offset / stride;
        let mut remaining = stride - offset % stride;
        let mut pos = 0;
        while pos < dst.len() {
            let end = (pos + remaining).min(dst.len());
            let line = (row % step == 1).then_some(filter);
            simd_b64::transform::<DIRECT>(&src[pos..end], &mut dst[pos..end], line);
            pos = end;
            row += 1;
            remaining = stride;
        }
    }
}

struct ShmImage {
    name: String,
    bytes: usize,
    created: Instant,
    #[cfg(all(test, target_os = "linux"))]
    frame: u64,
}

struct KittyState {
    caps: GpuCaps,
    owner: u64,
    viewport: Option<Rect>,
    active_for_frame: bool,
    crt_scanlines: bool,
    suppress_default_scanlines: bool,
    postfx: super::postfx::PostFxConfig,
    compress_direct: bool,
    used_mask: u64,
    prev_mask: u64,
    next_slot: usize,
    seq: u64,
    frame_gen: u64,
    pid: u32,
    slots: [SlotState; MAX_SLOTS],
    #[cfg(all(unix, not(target_os = "macos")))]
    ring: shm_ring::Ring,
    shm_files: VecDeque<ShmImage>,
    shm_stalled: bool,
}

impl Default for KittyState {
    fn default() -> Self {
        Self {
            caps: GpuCaps::default(),
            owner: 0,
            viewport: None,
            active_for_frame: false,
            crt_scanlines: false,
            suppress_default_scanlines: default_scanlines_suppressed(),
            postfx: super::postfx::PostFxConfig::default(),
            compress_direct: std::env::var("CYBERCENTER_KITTY_ZLIB").as_deref() == Ok("1"),
            used_mask: 0,
            prev_mask: 0,
            next_slot: 0,
            seq: 0,
            frame_gen: 0,
            pid: std::process::id(),
            slots: std::array::from_fn(|_| SlotState::default()),
            #[cfg(all(unix, not(target_os = "macos")))]
            ring: shm_ring::Ring::default(),
            shm_files: VecDeque::new(),
            shm_stalled: false,
        }
    }
}

thread_local! {
    static KITTY: RefCell<KittyState> = RefCell::new(KittyState::default());
    static RUNTIME_CAPS: std::cell::Cell<GpuCaps> = const { std::cell::Cell::new(GpuCaps { mode: GpuMode::Disabled, cell_w: 10, cell_h: 20 }) };
}

pub fn set_runtime_caps(caps: GpuCaps) {
    RUNTIME_CAPS.with(|c| c.set(caps));
}

pub fn runtime_caps() -> GpuCaps {
    RUNTIME_CAPS.with(std::cell::Cell::get)
}

pub fn update_runtime_size(cols: u16, rows: u16) {
    // Even a resize burst back to the original dimensions may have
    // erased every placement between successive frames.
    KITTY.with_borrow_mut(|st| st.viewport = None);
    RUNTIME_CAPS.with(|c| {
        let mut caps = c.get();
        caps.update_size(cols, rows);
        c.set(caps);
    });
}

/// A cleared terminal may lose an image whose grid cell happens to be
/// unchanged after layout rounding. Refresh its placement on acquisition,
/// retaining the cached framebuffer. Unused slots follow normal deletion.
pub(crate) fn set_viewport(area: Rect) {
    KITTY.with_borrow_mut(|st| {
        if st.viewport.replace(area) != Some(area) {
            for (i, slot) in st.slots.iter_mut().enumerate() {
                slot.moved |= st.prev_mask & (1 << i) != 0;
            }
        }
    });
}

pub fn set_postfx(cfg: super::postfx::PostFxConfig) {
    KITTY.with(|cell| {
        let mut st = cell.borrow_mut();
        if st.postfx.afterglow && !cfg.afterglow {
            for slot in &mut st.slots {
                slot.prev_rgba.clear();
            }
        }
        st.postfx = cfg;
    });
}

pub fn begin_frame(caps: GpuCaps, ascii: bool, reduced_color: bool, crt_scanlines: bool) {
    KITTY.with(|cell| {
        let mut st = cell.borrow_mut();
        if st.caps != caps {
            st.viewport = None;
        }
        st.caps = caps;
        st.owner = 0;
        st.active_for_frame = caps.enabled() && !ascii && !reduced_color;
        st.crt_scanlines = crt_scanlines;
        st.used_mask = 0;
        st.next_slot = 0;
    });
}

/// Slots follow draw order. A slot can change channel even when its
/// screen rectangle and the channel-local data signature stay the same.
pub(crate) fn begin_instrument(kind: crate::catalog::Kind, widget_id: &str) {
    let mut key = super::Signature::new();
    key.push(kind as u64);
    key.push(super::palette_hash(crate::theme::pal()).into());
    for &b in widget_id.as_bytes() {
        key.push(b.into());
    }
    KITTY.with_borrow_mut(|st| st.owner = key.finish());
}

/// The cell cache is shared across the wall, so a scene-local key also
/// needs its owner. Like the native slots, zero means always redraw.
pub(super) fn cell_key(key: u64) -> u64 {
    if key == 0 {
        return 0;
    }
    KITTY.with_borrow(|st| super::sig_hash(&[st.owner, key]))
}

/// Suppresses all pixel layers for this frame (e.g. when a modal dialog covers the desk).
pub fn suppress_frame() {
    KITTY.with(|cell| {
        let mut st = cell.borrow_mut();
        st.active_for_frame = false;
        st.used_mask = 0;
        st.next_slot = 0;
    });
}

pub fn is_active() -> bool {
    KITTY.with(|cell| cell.borrow().active_for_frame)
}

fn postfx_is_dynamic(st: &KittyState) -> bool {
    (st.postfx.afterglow && st.caps.mode == GpuMode::KittyShm) || st.postfx.loupe
}

fn sync_slot_afterglow(slot: &mut SlotState, area: Rect, pw: usize, ph: usize, bg: [u8; 3]) {
    if slot.area != area || slot.w != pw || slot.h != ph || slot.prev_bg != bg {
        slot.prev_rgba.clear();
        slot.prev_bg = bg;
    }
}

fn slot_matches(
    slot: &SlotState,
    area: Rect,
    pw: usize,
    ph: usize,
    sig: u64,
    scanlines: Option<(bool, [u8; 3])>,
) -> bool {
    sig != 0
        && slot.area == area
        && slot.w == pw
        && slot.h == ph
        && slot.sig == sig
        && slot.scanlines == scanlines
}

/// Renders a native-DPI pixel panel into the next slot if GPU mode is active.
/// Returns `true` if handled on GPU (caller skips Unicode fallback).
#[inline]
pub fn render_panel(area: Rect, sig: u64, draw: impl FnOnce(&mut PixelFb)) -> bool {
    let mut draw = Some(draw);
    render_panel_impl(area, sig, true, true, None, &mut |fb| {
        draw.take().expect("panel draw closure consumed")(fb);
    })
}

/// Renders a native-DPI pixel panel without pre-clearing `fb.rgba` (for cached-backdrop scenes).
#[inline]
pub fn render_panel_raw(area: Rect, sig: u64, draw: impl FnOnce(&mut PixelFb)) -> bool {
    let mut draw = Some(draw);
    render_panel_impl(area, sig, true, false, None, &mut |fb| {
        draw.take().expect("panel draw closure consumed")(fb);
    })
}

/// Renders a smooth HD fluid panel (GPU bilinearly scaled up to `640x360`, no default scanlines, no pre-clear).
#[inline]
pub fn render_panel_smooth(area: Rect, sig: u64, draw: impl FnOnce(&mut PixelFb)) -> bool {
    let mut draw = Some(draw);
    render_panel_impl(area, sig, false, false, Some((640, 360)), &mut |fb| {
        draw.take().expect("panel draw closure consumed")(fb);
    })
}

fn resolve_fb_size(area: Rect, caps: GpuCaps, cap: Option<(u32, u32)>) -> (usize, usize) {
    match cap {
        Some((mw, mh)) => {
            fit_fb_size_max(area.width, area.height, caps.cell_w, caps.cell_h, mw, mh)
        }
        None => fit_fb_size(area.width, area.height, caps.cell_w, caps.cell_h),
    }
}

fn resolve_scanlines(
    default_scanlines: bool,
    suppress_default: bool,
    crt: bool,
    bg: [u8; 3],
) -> Option<(bool, [u8; 3])> {
    ((default_scanlines && !suppress_default) || crt).then_some((crt, bg))
}

fn acquire_slot(
    st: &mut KittyState,
    area: Rect,
    sig: u64,
    default_scanlines: bool,
    clear_bg: bool,
    cap: Option<(u32, u32)>,
) -> Option<(usize, Option<PixelFb>)> {
    if !st.active_for_frame || st.next_slot >= MAX_SLOTS {
        return None;
    }
    let slot_idx = st.next_slot;
    st.next_slot += 1;
    st.used_mask |= 1u64 << slot_idx;
    let (pw, ph) = resolve_fb_size(area, st.caps, cap);
    let crt = st.crt_scanlines;
    let bg = super::color_rgb(crate::theme::pal().panel);
    let scanlines = resolve_scanlines(default_scanlines, st.suppress_default_scanlines, crt, bg);
    let was_active = (st.prev_mask & (1u64 << slot_idx)) != 0;
    // The loupe and afterglow modify the cached pixels in place. A clean
    // frame is needed on the first draw after either effect is disabled.
    let sig = if postfx_is_dynamic(st) { 0 } else { sig };
    let slot = &mut st.slots[slot_idx];
    slot.claim(st.owner, was_active);
    if slot_matches(slot, area, pw, ph, sig, scanlines) {
        slot.dirty |= slot.moved;
        return Some((slot_idx, None));
    }
    sync_slot_afterglow(slot, area, pw, ph, bg);
    slot.moved |= was_active && slot.area != area;
    slot.area = area;
    slot.w = pw;
    slot.h = ph;
    slot.sig = sig;
    slot.scanlines = scanlines;
    slot.dirty = true;
    let mut fb = std::mem::take(&mut slot.fb);
    if clear_bg {
        fb.resize_fill_bg(pw, ph, bg);
    } else {
        fb.resize_no_clear(pw, ph);
    }
    Some((slot_idx, Some(fb)))
}

#[inline(never)]
fn render_panel_impl(
    area: Rect,
    sig: u64,
    default_scanlines: bool,
    clear_bg: bool,
    cap: Option<(u32, u32)>,
    draw: &mut dyn FnMut(&mut PixelFb),
) -> bool {
    if area.is_empty() {
        return is_active();
    }
    let taken = KITTY.with(|cell| {
        acquire_slot(
            &mut cell.borrow_mut(),
            area,
            sig,
            default_scanlines,
            clear_bg,
            cap,
        )
    });
    let Some((slot_idx, maybe_fb)) = taken else {
        return false;
    };
    if let Some(mut fb) = maybe_fb {
        // Run user draw closure with KITTY RefCell unborrowed so panic hooks never double-borrow.
        draw(&mut fb);
        if !fb.zbuf_used && fb.zbuf.capacity() > 0 {
            fb.zbuf = Vec::new();
        }
        KITTY.with(|cell| {
            let mut st = cell.borrow_mut();
            let postfx = st.postfx;
            let caps = st.caps;
            let bg = super::color_rgb(crate::theme::pal().panel);
            let slot = &mut st.slots[slot_idx];
            if postfx.afterglow && caps.mode == GpuMode::KittyShm {
                super::postfx::apply_afterglow(
                    &mut fb.rgba,
                    &mut slot.prev_rgba,
                    bg,
                    postfx.decay_q8,
                );
            }
            if postfx.loupe
                && let Some(cell_pos) = postfx.loupe_cell
            {
                super::postfx::apply_loupe(&mut fb, area, caps.cell_w, caps.cell_h, cell_pos);
            }
            slot.fb = fb;
        });
    }
    true
}

fn state_has_work(st: &KittyState) -> bool {
    if st.caps.mode == GpuMode::Disabled && st.prev_mask == 0 {
        return false;
    }
    let stale = st.prev_mask & !st.used_mask;
    stale != 0 || (0..MAX_SLOTS).any(|i| (st.used_mask & (1u64 << i)) != 0 && st.slots[i].dirty)
}

pub fn has_pending_work() -> bool {
    KITTY.with_borrow(|st| {
        state_has_work(st) || (!st.shm_stalled && waiting_for_terminal(st, Instant::now()))
    })
}

fn waiting_for_terminal(st: &KittyState, now: Instant) -> bool {
    st.caps.mode == GpuMode::KittyShm
        && st
            .shm_files
            .front()
            .is_some_and(|img| now.saturating_duration_since(img.created) >= SHM_BACKLOG)
}

// The terminal unlinks each name after opening it. A time-based eviction
// can leave a cached, static image missing for the rest of the session.
fn prune_old_shm(st: &mut KittyState, now: Instant) {
    #[cfg(all(unix, not(target_os = "macos")))]
    st.ring.reclaim(st.frame_gen);
    while st
        .shm_files
        .front()
        .is_some_and(|img| shm_consumed(&img.name))
    {
        st.shm_files.pop_front();
    }
    let stalled = waiting_for_terminal(st, now);
    if stalled && !st.shm_stalled {
        // The terminal may be in another IPC namespace. Retry cached
        // images once over the direct path, without rerunning the scenes.
        for (i, slot) in st.slots.iter_mut().enumerate() {
            slot.dirty |= st.used_mask & (1 << i) != 0;
        }
    }
    st.shm_stalled = stalled;
}

#[cfg(not(target_os = "macos"))]
fn shm_consumed(name: &str) -> bool {
    matches!(std::path::Path::new(name).try_exists(), Ok(false))
}

#[cfg(target_os = "macos")]
fn shm_consumed(name: &str) -> bool {
    let Ok(name) = std::ffi::CString::new(name) else {
        return false;
    };
    // SAFETY: probe our own NUL-terminated name without creating a file.
    let fd = unsafe { libc::shm_open(name.as_ptr(), libc::O_RDONLY, 0 as libc::c_uint) };
    if fd < 0 {
        return io::Error::last_os_error().kind() == io::ErrorKind::NotFound;
    }
    close_fd(fd);
    false
}

/// Flushes Kitty deletions and updated image placements into the synchronized frame writer.
pub fn flush_pending(out: &mut impl Write) -> io::Result<()> {
    KITTY.with(|cell| {
        let mut st = cell.borrow_mut();
        st.frame_gen = st.frame_gen.wrapping_add(1);
        prune_old_shm(&mut st, Instant::now());
        reclaim_idle_slots(&mut st);
        if !state_has_work(&st) {
            st.prev_mask = st.used_mask;
            return Ok(());
        }
        let stale = st.prev_mask & !st.used_mask;
        out.write_all(b"\x1b7")?;
        emit_deletions(out, st.used_mask, st.prev_mask, stale)?;
        for i in 0..MAX_SLOTS {
            if (st.used_mask & (1u64 << i)) != 0 && st.slots[i].dirty {
                emit_slot(out, &mut st, i)?;
            }
        }
        out.write_all(b"\x1b8")?;
        st.prev_mask = st.used_mask;
        Ok(())
    })
}

fn reclaim_idle_slots(st: &mut KittyState) {
    for i in 0..MAX_SLOTS {
        if (st.used_mask & (1u64 << i)) == 0 {
            let slot = &mut st.slots[i];
            slot.idle_frames = slot.idle_frames.saturating_add(1);
            if slot.idle_frames == 15
                && (slot.fb.rgba.capacity() > 0 || slot.fb.zbuf.capacity() > 0)
            {
                slot.fb = PixelFb::default();
                slot.sig = 0;
            }
        }
    }
}

fn emit_deletions(out: &mut impl Write, used: u64, prev: u64, stale: u64) -> io::Result<()> {
    if used == 0 && prev != 0 {
        return out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\");
    }
    for i in 0..MAX_SLOTS {
        if (stale & (1u64 << i)) != 0 {
            write!(out, "\x1b_Ga=d,d=I,i={},q=2\x1b\\", ID_BASE + i as u32)?;
        }
    }
    Ok(())
}

fn emit_slot(out: &mut impl Write, st: &mut KittyState, i: usize) -> io::Result<()> {
    let slot = &st.slots[i];
    if slot.bytes_len() == 0 || st.caps.mode == GpuMode::Disabled {
        return Ok(());
    }
    st.seq = st.seq.wrapping_add(1);
    let id = ID_BASE + i as u32;
    if slot.moved {
        write!(out, "\x1b_Ga=d,d=I,i={id},q=2\x1b\\")?;
    }
    write!(out, "\x1b[{};{}H", slot.area.y + 1, slot.area.x + 1)?;
    emit_slot_payload(out, st, i, id)?;
    st.slots[i].dirty = false;
    st.slots[i].moved = false;
    Ok(())
}

fn emit_slot_payload(
    out: &mut impl Write,
    st: &mut KittyState,
    i: usize,
    id: u32,
) -> io::Result<()> {
    if st.caps.mode == GpuMode::KittyShm && emit_slot_shm(out, st, i, id)? {
        return Ok(());
    }
    let slot = &st.slots[i];
    if st.caps.mode == GpuMode::KittyDirect
        && st.compress_direct
        && try_emit_slot_direct_zlib(out, slot, id)?
    {
        return Ok(());
    }
    emit_slot_direct(out, slot, id)
}

fn emit_slot_shm(out: &mut impl Write, st: &mut KittyState, i: usize, id: u32) -> io::Result<bool> {
    let bytes = st.slots[i].bytes_len();
    if st.shm_stalled
        || st.shm_files.len() >= SHM_HARD_CAP
        || st.shm_files.iter().map(|img| img.bytes).sum::<usize>() + bytes > SHM_BUDGET
    {
        return Ok(false);
    }
    let name = shm_name(st.pid, i, st.seq);
    let record = shm_record(&name);
    if write_shm(st, i, &record).is_err() {
        return Ok(false);
    }
    // Never unlink mid-frame: the terminal reads & shm_unlinks asynchronously after stdout flush.
    st.shm_files.push_back(ShmImage {
        name: record,
        bytes,
        created: Instant::now(),
        #[cfg(all(test, target_os = "linux"))]
        frame: st.frame_gen,
    });
    let name_b64 = encode_shm_name_b64(&name);
    let slot = &st.slots[i];
    let (area, w, h) = (slot.area, slot.w, slot.h);
    write!(
        out,
        "\x1b_Ga=T,t=s,f=32,s={w},v={h},i={id},p=1,c={},r={},z=-1,C=1,q=2;",
        area.width, area.height
    )?;
    out.write_all(&name_b64)?;
    out.write_all(b"\x1b\\")?;
    Ok(true)
}

/// Compress the same scanline-adjusted, opaque RGB pixels used by the
/// uncompressed direct transport. Do not change the default or SHM path.
fn try_emit_slot_direct_zlib(out: &mut impl Write, slot: &SlotState, id: u32) -> io::Result<bool> {
    const CHUNK: usize = 4096;
    let len = slot.bytes_len();
    if len < 4 * CHUNK {
        return Ok(false);
    }
    let compressed = compress_slot_direct_rgb(slot, len)?;
    let wire_len = compressed.len().div_ceil(3) * 4;
    if wire_len >= len {
        return Ok(false);
    }
    emit_slot_direct_zlib_chunks(out, slot, id, &compressed)?;
    Ok(true)
}

fn compress_slot_direct_rgb(slot: &SlotState, len: usize) -> io::Result<Vec<u8>> {
    const CHUNK: usize = 4096;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut rgba = [0u8; CHUNK];
    let mut rgb = [0u8; 3 * CHUNK / 4];
    for offset in (0..len).step_by(CHUNK) {
        let n = CHUNK.min(len - offset);
        slot.fill::<false>(offset, &mut rgba[..n]);
        let used = n / 4 * 3;
        for (src, dst) in rgba[..n]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rgb[..used].as_chunks_mut::<3>().0)
        {
            dst.copy_from_slice(&src[..3]);
        }
        encoder.write_all(&rgb[..used])?;
    }
    encoder.finish()
}

fn emit_slot_direct_zlib_chunks(
    out: &mut impl Write,
    slot: &SlotState,
    id: u32,
    compressed: &[u8],
) -> io::Result<()> {
    const CHUNK: usize = 4096;
    let wire_len = compressed.len().div_ceil(3) * 4;
    let mut encoded = String::with_capacity(wire_len);
    encode_base64(compressed, &mut encoded);
    let (area, w, h) = (slot.area, slot.w, slot.h);
    let chunks = encoded.as_bytes().chunks(CHUNK);
    let count = chunks.len();
    for (idx, chunk) in chunks.enumerate() {
        let more = usize::from(idx + 1 < count);
        if idx == 0 {
            write!(
                out,
                "\x1b_Ga=T,t=d,f=24,o=z,s={w},v={h},i={id},p=1,c={},r={},z=-1,C=1,q=2,m={more};",
                area.width, area.height
            )?;
        } else {
            write!(out, "\x1b_Gm={more};")?;
        }
        out.write_all(chunk)?;
        out.write_all(b"\x1b\\")?;
    }
    Ok(())
}

fn emit_slot_direct(out: &mut impl Write, slot: &SlotState, id: u32) -> io::Result<()> {
    // 1024 RGBA pixels -> 3072 RGB bytes -> 4096 Base64 bytes, never padded.
    const CHUNK: usize = 4096;
    let (area, w, h) = (slot.area, slot.w, slot.h);
    let len = slot.bytes_len();
    let more = usize::from(len > CHUNK);
    write!(
        out,
        "\x1b_Ga=T,t=d,f=24,s={w},v={h},i={id},p=1,c={},r={},z=-1,C=1,q=2,m={more};",
        area.width, area.height
    )?;
    let mut batch = [0u8; 64 * 1024];
    let mut used = 0;
    for offset in (0..len).step_by(CHUNK) {
        let n = CHUNK.min(len - offset);
        if used + 7 + n + 2 > batch.len() {
            out.write_all(&batch[..used])?;
            used = 0;
        }
        if offset != 0 {
            let header = if offset + n < len {
                b"\x1b_Gm=1;"
            } else {
                b"\x1b_Gm=0;"
            };
            batch[used..used + header.len()].copy_from_slice(header);
            used += header.len();
        }
        slot.fill::<true>(offset, &mut batch[used..used + n]);
        used += n;
        batch[used..used + 2].copy_from_slice(b"\x1b\\");
        used += 2;
    }
    out.write_all(&batch[..used])
}

/// Cleans up any leftover `/dev/shm` files and emits clear sequence on terminal exit.
pub fn cleanup_on_exit(out: &mut impl Write) {
    let mut emit_clear = runtime_caps().enabled();
    KITTY.with(|cell| {
        if let Ok(mut st) = cell.try_borrow_mut() {
            if st.caps.mode != GpuMode::Disabled || st.prev_mask != 0 {
                emit_clear = true;
            }
            st.shm_stalled = false;
            for img in st.shm_files.drain(..) {
                release_shm(&img.name);
            }
            #[cfg(all(unix, not(target_os = "macos")))]
            st.ring.clear();
            st.prev_mask = 0;
            st.used_mask = 0;
        }
    });
    if emit_clear {
        let _ = out.write_all(b"\x1b_Ga=d,d=A,q=2\x1b\\");
    }
}

const SHM_NAME_LEN: usize = 30;

fn write_hex_digits(mut value: u64, out: &mut [u8]) {
    for digit in out.iter_mut().rev() {
        *digit = b"0123456789abcdef"[(value & 0xf) as usize];
        value >>= 4;
    }
}

/// POSIX shm name, always 30 bytes. macOS `PSHMNAMLEN` is 31 including the trailing NUL.
fn shm_name(pid: u32, slot: usize, seq: u64) -> [u8; SHM_NAME_LEN] {
    let mut name = [0u8; SHM_NAME_LEN];
    name[0] = b'/';
    name[1] = b'c';
    write_hex_digits(u64::from(pid), &mut name[2..10]);
    write_hex_digits((slot & 0xffff) as u64, &mut name[10..14]);
    write_hex_digits(seq, &mut name[14..30]);
    name
}

fn shm_record(name: &[u8; SHM_NAME_LEN]) -> String {
    let name = std::str::from_utf8(name).expect("ASCII shm name");
    #[cfg(target_os = "macos")]
    {
        name.to_owned()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        format!("/dev/shm{name}")
    }
    #[cfg(target_os = "windows")]
    {
        name.to_owned()
    }
}

fn encode_shm_name_b64(name: &[u8; SHM_NAME_LEN]) -> [u8; 40] {
    let mut encoded = [0u8; 40];
    for (src, dst) in name
        .as_chunks::<3>()
        .0
        .iter()
        .zip(encoded.as_chunks_mut::<4>().0)
    {
        let n = (u32::from(src[0]) << 16) | (u32::from(src[1]) << 8) | u32::from(src[2]);
        *dst = [
            B64_TABLE[((n >> 18) & 63) as usize],
            B64_TABLE[((n >> 12) & 63) as usize],
            B64_TABLE[((n >> 6) & 63) as usize],
            B64_TABLE[(n & 63) as usize],
        ];
    }
    encoded
}

fn write_shm(st: &mut KittyState, i: usize, record: &str) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        write_shm_posix(record, &st.slots[i])
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let slot = &st.slots[i];
        if st.ring.publish(record, slot, st.frame_gen).is_ok() {
            return Ok(());
        }
        write_shm_file(record, slot)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (st, i, record);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "POSIX shared memory is unsupported on Windows",
        ))
    }
}

fn release_shm(record: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = shm_unlink_name(record);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::fs::remove_file(record);
    }
    #[cfg(target_os = "windows")]
    {
        let _ = record;
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod shm_ring {
    use super::SlotState;
    use rustix::mm::{self, MapFlags, ProtFlags};
    use std::{
        fs::{self, File},
        io,
        os::unix::fs::{MetadataExt, OpenOptionsExt},
        path::Path,
        ptr::NonNull,
    };

    pub(super) const COUNT: usize = super::MAX_SLOTS * 2;
    pub(super) const LIMIT: usize = 128 * 1024 * 1024;

    pub(super) fn sweep_once() {
        static SWEEP: std::sync::Once = std::sync::Once::new();
        SWEEP.call_once(|| {
            if !Path::new("/proc/self").is_dir() {
                return;
            }
            let Ok(entries) = fs::read_dir("/dev/shm") else {
                return;
            };
            for entry in entries.flatten() {
                if is_orphan(&entry.file_name().to_string_lossy()) {
                    let _ = fs::remove_file(entry.path());
                }
            }
        });
    }

    pub(super) fn is_orphan(name: &str) -> bool {
        let Some((pid, index)) = name.strip_prefix(".cc_r_").and_then(|s| s.split_once('_')) else {
            return false;
        };
        let Ok(pid) = pid.parse::<u32>() else {
            return false;
        };
        index.parse::<usize>().is_ok_and(|i| i < COUNT)
            && matches!(Path::new(&format!("/proc/{pid}")).try_exists(), Ok(false))
    }

    struct Anchor {
        path: String,
        file: File,
        last_gen: u64,
        mapping: Option<Mapping>,
    }

    impl Anchor {
        fn new(index: usize) -> io::Result<Self> {
            let path = format!("/dev/shm/.cc_r_{}_{index}", std::process::id());
            let file = File::options()
                .create_new(true)
                .read(true)
                .write(true)
                .mode(0o600)
                .open(&path)?;
            Ok(Self {
                path,
                file,
                last_gen: 0,
                mapping: None,
            })
        }

        fn reusable(&self, frame: u64) -> bool {
            frame.saturating_sub(self.last_gen) >= 2
                && self.file.metadata().is_ok_and(|m| m.nlink() == 1)
        }

        fn len(&self) -> usize {
            self.mapping.as_ref().map_or(0, |m| m.len)
        }

        fn populate(&mut self, slot: &SlotState) -> io::Result<()> {
            let len = slot.bytes_len();
            if self.len() != len {
                // Release the previous view before resizing, including on shrink:
                // the published alias must have exactly the current payload length.
                self.mapping = None;
                self.mapping = Some(Mapping::new(&self.file, len)?);
            }
            let mapping = self.mapping.as_mut().unwrap();
            // SAFETY: this is a new or exclusively reclaimed anchor. Its exact
            // length is mapped writable and we publish only after this borrow ends.
            let dst = unsafe { std::slice::from_raw_parts_mut(mapping.addr.as_ptr(), len) };
            slot.fill::<false>(0, dst);
            Ok(())
        }
    }

    impl Drop for Anchor {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    struct Mapping {
        addr: NonNull<u8>,
        len: usize,
    }

    impl Mapping {
        fn new(file: &File, len: usize) -> io::Result<Self> {
            file.set_len(len as u64)?;
            // A sparse tmpfs mapping can SIGBUS on first write if space runs out.
            #[cfg(target_os = "linux")]
            rustix::fs::fallocate(file, rustix::fs::FallocateFlags::empty(), 0, len as u64)?;
            // SAFETY: this private anchor is open read/write and sized to len.
            let ptr = unsafe {
                mm::mmap(
                    std::ptr::null_mut(),
                    len,
                    ProtFlags::READ | ProtFlags::WRITE,
                    MapFlags::SHARED,
                    file,
                    0,
                )?
            };
            let Some(addr) = NonNull::new(ptr.cast()) else {
                // SAFETY: mmap succeeded but returned an address invalid for a Rust slice.
                unsafe { mm::munmap(ptr, len)? };
                return Err(io::Error::other("null SHM mapping"));
            };
            Ok(Self { addr, len })
        }
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            // SAFETY: sole owner of the original mapping, with no outstanding slices.
            let _ = unsafe { mm::munmap(self.addr.as_ptr().cast(), self.len) };
        }
    }

    pub(super) struct Ring {
        anchors: [Option<Anchor>; COUNT],
        hardlink_ok: bool,
    }

    impl Default for Ring {
        fn default() -> Self {
            Self {
                anchors: std::array::from_fn(|_| None),
                hardlink_ok: true,
            }
        }
    }

    impl Ring {
        pub(super) fn clear(&mut self) {
            self.anchors = std::array::from_fn(|_| None);
        }

        pub(super) fn reclaim(&mut self, frame: u64) {
            for entry in &mut self.anchors {
                if entry
                    .as_ref()
                    .is_some_and(|a| frame.saturating_sub(a.last_gen) >= 30)
                {
                    *entry = None;
                }
            }
        }

        fn available(&self, frame: u64, len: usize) -> Option<usize> {
            // Reusing an exact mapping leaves the page budget unchanged.
            if let Some(i) = self.anchors.iter().position(|entry| {
                entry
                    .as_ref()
                    .is_some_and(|a| a.len() == len && a.reusable(frame))
            }) {
                return Some(i);
            }
            let page = rustix::param::page_size();
            let sizes = self
                .anchors
                .each_ref()
                .map(|a| a.as_ref().map_or(0, |a| a.len().next_multiple_of(page)));
            let total = sizes.iter().sum::<usize>();
            let needed = len.next_multiple_of(page);
            let empty = (total + needed <= LIMIT)
                .then(|| self.anchors.iter().position(Option::is_none))
                .flatten();
            empty.or_else(|| {
                (0..COUNT).find(|&i| {
                    total - sizes[i] + needed <= LIMIT
                        && self.anchors[i]
                            .as_ref()
                            .is_some_and(|a| a.len() != len && a.reusable(frame))
                })
            })
        }

        pub(super) fn publish(
            &mut self,
            path: &str,
            slot: &SlotState,
            frame: u64,
        ) -> io::Result<()> {
            let len = slot.bytes_len();
            if !self.hardlink_ok || len == 0 || len > LIMIT {
                return Err(io::ErrorKind::Unsupported.into());
            }
            let i = self
                .available(frame, len)
                .ok_or(io::ErrorKind::WouldBlock)?;
            let mut anchor = match self.anchors[i].take() {
                Some(anchor) => anchor,
                None => Anchor::new(i)?,
            };
            anchor.populate(slot)?;
            if let Err(err) = fs::hard_link(&anchor.path, path) {
                use rustix::io::Errno;
                if matches!(
                    Errno::from_io_error(&err),
                    Some(Errno::PERM | Errno::ACCESS | Errno::XDEV)
                ) {
                    self.hardlink_ok = false;
                    self.clear();
                }
                return Err(err);
            }
            anchor.last_gen = frame;
            self.anchors[i] = Some(anchor);
            Ok(())
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write_shm_file(path: &str, slot: &SlotState) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    if let Err(err) = write_shm_bytes(&mut f, slot) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(err);
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn write_shm_bytes(out: &mut impl Write, slot: &SlotState) -> io::Result<()> {
    let len = slot.bytes_len();
    if slot.scanlines.is_none() {
        return out.write_all(&slot.fb.rgba[..len]);
    }
    let mut batch = [0u8; 64 * 1024];
    for offset in (0..len).step_by(batch.len()) {
        let n = batch.len().min(len - offset);
        slot.fill::<false>(offset, &mut batch[..n]);
        out.write_all(&batch[..n])?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn write_shm_posix(name: &str, slot: &SlotState) -> io::Result<()> {
    let fd = shm_open_exclusive(name)?;
    if let Err(err) = resize_shm(fd, slot.bytes_len()).and_then(|()| map_and_write_shm(fd, slot)) {
        return Err(fail_shm(fd, name, err));
    }
    close_fd(fd);
    Ok(())
}

#[cfg(target_os = "macos")]
fn shm_open_exclusive(name: &str) -> io::Result<libc::c_int> {
    let c_name = std::ffi::CString::new(name)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    // `shm_open` is variadic in libc 0.2; pass mode as `c_uint` so arm64/x86_64 varargs stay defined.
    let fd = unsafe {
        libc::shm_open(
            c_name.as_ptr(),
            libc::O_CREAT | libc::O_EXCL | libc::O_RDWR,
            0o600 as libc::c_uint,
        )
    };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(fd)
    }
}

#[cfg(target_os = "macos")]
fn resize_shm(fd: libc::c_int, len: usize) -> io::Result<()> {
    let Ok(len) = libc::off_t::try_from(len) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "shm length exceeds off_t",
        ));
    };
    if unsafe { libc::ftruncate(fd, len) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn map_and_write_shm(fd: libc::c_int, slot: &SlotState) -> io::Result<()> {
    let len = slot.bytes_len();
    if len == 0 {
        return Ok(());
    }
    // Darwin XNU POSIX shm descriptors reject `write(2)` (ENOTSUP/EINVAL); populate via `mmap`.
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fd` was truncated to `len` and `mmap` succeeded for `len` bytes.
    unsafe {
        slot.fill::<false>(0, std::slice::from_raw_parts_mut(ptr.cast(), len));
        let _ = libc::munmap(ptr, len);
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn shm_unlink_name(name: &str) -> io::Result<()> {
    let c_name = std::ffi::CString::new(name)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidInput, err))?;
    if unsafe { libc::shm_unlink(c_name.as_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn close_fd(fd: libc::c_int) {
    loop {
        if unsafe { libc::close(fd) } == 0 {
            return;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return;
        }
    }
}

#[cfg(target_os = "macos")]
fn fail_shm(fd: libc::c_int, name: &str, err: io::Error) -> io::Error {
    close_fd(fd);
    let _ = shm_unlink_name(name);
    err
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Zero-crate RFC 4648 base64 encoder writing into a reusable String buffer.
pub fn encode_base64(input: &[u8], out: &mut String) {
    out.clear();
    let cap = input.len().div_ceil(3) * 4;
    let mut tmp = Vec::with_capacity(cap);
    let (chunks, rem) = input.as_chunks::<3>();
    for c in chunks {
        let n = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
        tmp.extend_from_slice(&[
            B64_TABLE[((n >> 18) & 63) as usize],
            B64_TABLE[((n >> 12) & 63) as usize],
            B64_TABLE[((n >> 6) & 63) as usize],
            B64_TABLE[(n & 63) as usize],
        ]);
    }
    match rem {
        [a] => {
            let n = u32::from(*a) << 16;
            tmp.extend_from_slice(&[
                B64_TABLE[((n >> 18) & 63) as usize],
                B64_TABLE[((n >> 12) & 63) as usize],
                b'=',
                b'=',
            ]);
        }
        [a, b] => {
            let n = (u32::from(*a) << 16) | (u32::from(*b) << 8);
            tmp.extend_from_slice(&[
                B64_TABLE[((n >> 18) & 63) as usize],
                B64_TABLE[((n >> 12) & 63) as usize],
                B64_TABLE[((n >> 6) & 63) as usize],
                b'=',
            ]);
        }
        _ => {}
    }
    if let Ok(s) = std::str::from_utf8(&tmp) {
        out.push_str(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        let mut out = String::new();
        for (src, exp) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("/cc-holo-1-0-1", "L2NjLWhvbG8tMS0wLTE="),
        ] {
            encode_base64(src.as_bytes(), &mut out);
            assert_eq!(out, exp);
        }
    }

    #[test]
    fn direct_kitty_flush_emits_valid_apc_and_clears_stale_slots() {
        let caps = GpuCaps {
            mode: GpuMode::KittyDirect,
            cell_w: 10,
            cell_h: 20,
        };
        begin_frame(caps, false, false, false);
        assert!(render_panel(Rect::new(2, 3, 4, 2), 99, |fb| {
            fb.set_px(0, 0, 100, 240, 180, 255);
        }));
        let mut buf = Vec::new();
        flush_pending(&mut buf).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert!(s.contains("\x1b[4;3H"));
        assert!(s.contains("a=T,t=d,f=24,s=40,v=40,i=4200,p=1,c=4,r=2,z=-1,C=1,q=2"));

        // Second frame with same signature and CRT state skips transmission!
        begin_frame(caps, false, false, false);
        assert!(render_panel(Rect::new(2, 3, 4, 2), 99, |_| unreachable!()));
        let mut buf2 = Vec::new();
        flush_pending(&mut buf2).unwrap();
        assert!(buf2.is_empty());

        // Toggling CRT scanlines invalidates the slot cache and re-transmits!
        begin_frame(caps, false, false, true);
        assert!(render_panel(Rect::new(2, 3, 4, 2), 99, |fb| {
            fb.set_px(0, 0, 100, 240, 180, 255);
        }));
        let mut buf_crt = Vec::new();
        flush_pending(&mut buf_crt).unwrap();
        assert!(!buf_crt.is_empty());

        // Suppress frame deletes the placement cleanly!
        begin_frame(caps, false, false, false);
        suppress_frame();
        let mut buf3 = Vec::new();
        flush_pending(&mut buf3).unwrap();
        assert!(String::from_utf8(buf3).unwrap().contains("a=d,d=A,q=2"));

        // Cleanup with GPU disabled emits zero Kitty APC bytes!
        set_runtime_caps(GpuCaps::default());
        begin_frame(GpuCaps::default(), false, false, false);
        let mut buf4 = Vec::new();
        cleanup_on_exit(&mut buf4);
        assert!(buf4.is_empty());
    }

    #[test]
    fn disabling_loupe_redraws_static_grid_images_exactly_once() {
        let caps = GpuCaps {
            mode: GpuMode::KittyDirect,
            ..GpuCaps::default()
        };
        let area = Rect::new(0, 0, 32, 9);
        let mut redraws = 0;
        for enabled in [true, false, false] {
            set_postfx(super::super::postfx::PostFxConfig {
                loupe: enabled,
                loupe_cell: Some((11, 4)),
                ..Default::default()
            });
            begin_frame(caps, false, false, false);
            begin_instrument(crate::catalog::Kind::Collision, "a");
            render_panel(area, 17, |_| redraws += 1);
            flush_pending(&mut io::sink()).unwrap();
        }
        cleanup_on_exit(&mut io::sink());
        set_postfx(Default::default());
        assert_eq!(redraws, 2);
    }

    #[test]
    fn afterglow_stays_with_the_instrument_that_generated_it() {
        use crate::catalog::Kind::*;
        let caps = GpuCaps {
            mode: GpuMode::KittyShm,
            ..GpuCaps::default()
        };
        set_postfx(super::super::postfx::PostFxConfig {
            afterglow: true,
            ..Default::default()
        });
        // Simulate the frame boundary without publishing a shared file.
        let frame = |kind, id, color| {
            begin_frame(caps, false, false, false);
            begin_instrument(kind, id);
            render_panel(Rect::new(1, 1, 16, 4), 42, |pix| pix.fill_bg(color));
            KITTY.with_borrow_mut(|st| {
                st.prev_mask = st.used_mask;
                st.slots[0].fb.rgba[0]
            })
        };
        assert_eq!(frame(Collision, "a", [255, 0, 0]), 255);
        assert!(frame(Collision, "a", [0; 3]) > 100);
        assert_eq!(frame(Collision, "b", [0; 3]), 0);
        assert_eq!(frame(Collision, "b", [255, 0, 0]), 255);
        assert_eq!(frame(MigrationRadar, "b", [0; 3]), 0);
        set_postfx(Default::default());
        cleanup_on_exit(&mut io::sink());
    }

    #[test]
    fn resize_replaces_stationary_images_once_without_redrawing_pixels() {
        let caps = GpuCaps {
            mode: GpuMode::KittyDirect,
            ..GpuCaps::default()
        };
        let area = Rect::new(1, 1, 22, 6);
        let paint = |width: u16, initial: bool| {
            begin_frame(caps, false, false, false);
            set_viewport(Rect::new(0, 0, width, 34));
            for x in [1, 24] {
                assert!(render_panel(Rect { x, ..area }, u64::from(x), |_| assert!(
                    initial
                )));
            }
            let mut bytes = Vec::new();
            flush_pending(&mut bytes).unwrap();
            String::from_utf8(bytes).unwrap()
        };
        assert_eq!(paint(132, true).matches("a=T,").count(), 2);
        assert!(paint(132, false).is_empty());
        let wire = paint(133, false);
        assert_eq!(wire.matches("a=d,d=I,").count(), 2);
        assert_eq!(wire.matches("a=T,").count(), 2);
        assert!(paint(133, false).is_empty());
        update_runtime_size(133, 34);
        assert_eq!(paint(133, false).matches("a=T,").count(), 2);
        assert!(paint(133, false).is_empty());
        cleanup_on_exit(&mut io::sink());
    }

    #[test]
    fn failed_direct_write_remains_dirty_across_a_cache_hit() {
        let caps = GpuCaps {
            mode: GpuMode::KittyDirect,
            ..GpuCaps::default()
        };
        let area = Rect::new(0, 0, 4, 2);
        begin_frame(caps, false, false, false);
        render_panel(area, 1, |_| {});
        flush_pending(&mut io::sink()).unwrap();
        begin_frame(caps, false, false, false);
        render_panel(area, 2, |_| {});
        let mut short = [0u8; 128];
        assert!(flush_pending(&mut &mut short[..]).is_err());
        assert!(has_pending_work());
        begin_frame(caps, false, false, false);
        render_panel(area, 2, |_| unreachable!());
        assert!(has_pending_work());
        flush_pending(&mut io::sink()).unwrap();
        assert!(!has_pending_work());
        for _ in 0..15 {
            begin_frame(caps, false, false, false);
            flush_pending(&mut io::sink()).unwrap();
        }
        KITTY.with(|cell| assert_eq!(cell.borrow().slots[0].fb.rgba.capacity(), 0));
    }

    fn scanline_fixture(strong: bool) -> SlotState {
        // Both the 4096-byte APC and 64 KiB batch boundaries land inside rows.
        let mut slot = SlotState {
            w: 1031,
            h: 19,
            area: Rect::new(0, 0, 7, 3),
            scanlines: Some((strong, [33, 44, 55])),
            ..SlotState::default()
        };
        slot.fb.resize_no_clear(slot.w, slot.h);
        for (i, px) in slot.fb.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *px = match i % 13 {
                0 => [33, 44, 55, 255],
                1 => [33, 44, 55, 254],
                _ => [i as u8, (i * 7) as u8, (i * 167) as u8, 255],
            };
        }
        slot
    }

    fn reference_direct(rgba: &[u8]) -> Vec<u8> {
        let rgb: Vec<_> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let mut encoded = String::new();
        encode_base64(&rgb, &mut encoded);
        let mut wire = Vec::new();
        let chunks = encoded.as_bytes().chunks(4096);
        let count = chunks.len();
        for (i, chunk) in chunks.enumerate() {
            if i == 0 {
                wire.extend_from_slice(
                    b"\x1b_Ga=T,t=d,f=24,s=1031,v=19,i=4200,p=1,c=7,r=3,z=-1,C=1,q=2,m=1;",
                );
            } else {
                write!(wire, "\x1b_Gm={};", usize::from(i + 1 < count)).unwrap();
            }
            wire.extend_from_slice(chunk);
            wire.extend_from_slice(b"\x1b\\");
        }
        wire
    }

    #[test]
    fn fused_scanlines_match_framebuffer_pass_in_both_transports() {
        for strong in [false, true] {
            let mut slot = scanline_fixture(strong);
            let mut direct = Vec::new();
            emit_slot_direct(&mut direct, &slot, ID_BASE).unwrap();
            let mut shm = vec![0; slot.bytes_len()];
            slot.fill::<false>(0, &mut shm);
            #[cfg(all(unix, not(target_os = "macos")))]
            {
                let mut one_shot = Vec::new();
                write_shm_bytes(&mut one_shot, &slot).unwrap();
                assert_eq!(one_shot, shm);
            }
            slot.fb.apply_micro_scanlines(strong, [33, 44, 55]);
            assert_eq!(shm, slot.fb.rgba);
            assert_eq!(direct, reference_direct(&slot.fb.rgba));
        }
    }

    #[test]
    fn compressed_direct_preserves_rgb_scanlines_and_kitty_chunking() {
        use std::io::Read;

        for strong in [false, true] {
            let mut slot = scanline_fixture(strong);
            let mut seed = 0x10e1_3749_u32;
            for (i, px) in slot.fb.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if i % 11 < 4 {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    *px = seed.to_le_bytes();
                }
            }
            let mut compressed_wire = Vec::new();
            assert!(try_emit_slot_direct_zlib(&mut compressed_wire, &slot, ID_BASE).unwrap());
            let wire = std::str::from_utf8(&compressed_wire).unwrap();
            let mut packets = wire.split_terminator("\x1b\\").peekable();
            let mut data = Vec::new();
            let mut count = 0;
            while let Some(packet) = packets.next() {
                let (hdr, payload) = packet
                    .strip_prefix("\x1b_G")
                    .unwrap()
                    .split_once(';')
                    .unwrap();
                let more = usize::from(packets.peek().is_some());
                assert!(payload.len() <= 4096);
                assert_eq!(payload.len() % 4, 0);
                if count == 0 {
                    assert_eq!(
                        hdr,
                        format!(
                            "a=T,t=d,f=24,o=z,s=1031,v=19,i=4200,p=1,c=7,r=3,z=-1,C=1,q=2,m={more}"
                        )
                    );
                } else {
                    assert_eq!(hdr, format!("m={more}"));
                }
                for quad in payload.as_bytes().as_chunks::<4>().0 {
                    let num = quad.iter().fold(0u32, |n, b| {
                        (n << 6) | B64_TABLE.iter().position(|v| v == b).unwrap_or(0) as u32
                    });
                    data.extend_from_slice(
                        &num.to_be_bytes()[1..if quad[2] == b'=' {
                            2
                        } else if quad[3] == b'=' {
                            3
                        } else {
                            4
                        }],
                    );
                }
                count += 1;
            }
            assert!(count > 1);
            let mut decoded = Vec::new();
            flate2::read::ZlibDecoder::new(data.as_slice())
                .read_to_end(&mut decoded)
                .unwrap();
            slot.fb.apply_micro_scanlines(strong, [33, 44, 55]);
            let reference: Vec<_> = slot
                .fb
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| [px[0], px[1], px[2]])
                .collect();
            assert_eq!(decoded, reference);
        }
    }

    #[test]
    fn zlib_candidate_leaves_small_or_incompressible_frames_unwritten() {
        let mut slot = scanline_fixture(false);
        slot.scanlines = None;
        let mut seed = 0xb2c5_61db_u32;
        for px in slot.fb.rgba.as_chunks_mut::<4>().0 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *px = seed.to_le_bytes();
        }
        let mut wire = Vec::new();
        assert!(!try_emit_slot_direct_zlib(&mut wire, &slot, ID_BASE).unwrap());
        assert!(!try_emit_slot_direct_zlib(&mut wire, &SlotState::default(), ID_BASE).unwrap());
        assert!(wire.is_empty());
    }

    #[test]
    fn shm_name_stays_within_macos_pshmnamlen_for_large_ids() {
        let name = shm_name(u32::MAX, usize::MAX, u64::MAX);
        assert!(name.len() <= 30, "len {}", name.len());
        assert!(name.is_ascii());
        assert_eq!(name[0], b'/');
        assert!(!name[1..].contains(&b'/'));
        assert!(shm_name(1, 0, 1).len() <= 30);
        assert_eq!(
            &name[..],
            format!("/c{:08x}{:04x}{:016x}", u32::MAX, 0xffff, u64::MAX).as_bytes()
        );
    }

    #[cfg(target_os = "macos")]
    fn read_shm_record(name: &str) -> io::Result<Vec<u8>> {
        let c_name = std::ffi::CString::new(name).unwrap();
        let fd = unsafe { libc::shm_open(c_name.as_ptr(), libc::O_RDONLY, 0 as libc::c_uint) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(fd, &mut st) } != 0 {
            let err = io::Error::last_os_error();
            close_fd(fd);
            return Err(err);
        }
        let len = usize::try_from(st.st_size).unwrap_or(0);
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            let err = io::Error::last_os_error();
            close_fd(fd);
            return Err(err);
        }
        let out = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len).to_vec() };
        unsafe {
            let _ = libc::munmap(ptr, len);
        }
        close_fd(fd);
        Ok(out)
    }

    #[cfg(not(target_os = "macos"))]
    fn read_shm_record(path: &str) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    // Anchor and alias names are process-wide, while KittyState is thread-local.
    static SHM_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(target_os = "linux")]
    fn shm_frame(widths: &[u16], value: u8) -> Vec<String> {
        let caps = GpuCaps {
            mode: GpuMode::KittyShm,
            ..GpuCaps::default()
        };
        begin_frame(caps, false, false, false);
        for &width in widths {
            render_panel(Rect::new(0, 0, width, 2), 0, |fb| {
                fb.set_px(0, 0, value, 240, 180, 255);
            });
        }
        flush_pending(&mut io::sink()).unwrap();
        KITTY.with(|cell| {
            let st = cell.borrow();
            let paths: Vec<_> = st
                .shm_files
                .iter()
                .filter(|img| img.frame == st.frame_gen)
                .map(|img| img.name.clone())
                .collect();
            assert_eq!(paths.len(), widths.len());
            paths
        })
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn delayed_reader_keeps_the_image_and_gets_a_single_direct_retry() {
        let _guard = SHM_TEST.lock().unwrap();
        if !shm_supported() {
            return;
        }
        let name = shm_frame(&[2], 92).pop().unwrap();
        for _ in 0..10 {
            flush_pending(&mut io::sink()).unwrap();
        }
        KITTY.with_borrow_mut(|st| {
            st.shm_files[0].created -= SHM_BACKLOG;
        });
        assert!(has_pending_work());
        let mut wire = Vec::new();
        flush_pending(&mut wire).unwrap();
        assert!(String::from_utf8(wire).unwrap().contains("a=T,t=d,f=24"));
        assert_eq!(std::fs::read(&name).unwrap()[0], 92);
        assert!(!has_pending_work());
        let mut again = Vec::new();
        flush_pending(&mut again).unwrap();
        assert!(again.is_empty());
        std::fs::remove_file(name).unwrap();
        let next = shm_frame(&[2], 67);
        assert_eq!(std::fs::read(&next[0]).unwrap()[0], 67);
        cleanup_on_exit(&mut io::sink());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn backlog_uses_direct_bytes_instead_of_dropping_the_oldest_image() {
        let _guard = SHM_TEST.lock().unwrap();
        if !shm_supported() {
            return;
        }
        let name = shm_frame(&[2], 11).pop().unwrap();
        KITTY.with_borrow_mut(|st| {
            st.shm_files[0].bytes = SHM_BUDGET;
            st.slots[0].dirty = true;
        });
        let mut wire = Vec::new();
        flush_pending(&mut wire).unwrap();
        assert!(String::from_utf8(wire).unwrap().contains("a=T,t=d,f=24"));
        assert_eq!(std::fs::read(&name).unwrap()[0], 11);
        cleanup_on_exit(&mut io::sink());
        assert!(!std::path::Path::new(&name).exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn shm_ring_prefers_an_exact_mapping_over_resizing() {
        use std::os::unix::fs::MetadataExt;
        let _guard = SHM_TEST.lock().unwrap();
        if !shm_supported() {
            return;
        }
        let first = shm_frame(&[2, 3], 11);
        let expected = std::fs::metadata(&first[1]).unwrap().ino();
        for alias in first {
            std::fs::remove_file(alias).unwrap();
        }
        shm_frame(&[], 0);
        let next = shm_frame(&[3], 22);
        let actual = std::fs::metadata(&next[0]).unwrap().ino();
        cleanup_on_exit(&mut io::sink());
        assert_eq!(actual, expected);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn shm_ring_waits_for_unlink_and_two_frames_then_reuses_and_cleans_up() {
        use std::os::unix::fs::MetadataExt;
        let _guard = SHM_TEST.lock().unwrap();
        if !shm_supported() {
            return;
        }
        let anchors: [String; shm_ring::COUNT] =
            std::array::from_fn(|i| format!("/dev/shm/.cc_r_{}_{i}", std::process::id()));
        let metadata = |path: &String| std::fs::metadata(path).unwrap();
        let mut first = shm_frame(&[2; MAX_SLOTS], 11);
        first.extend(shm_frame(&[2; MAX_SLOTS], 11));
        for (alias, anchor) in first.iter().zip(&anchors) {
            assert_eq!(metadata(alias).ino(), metadata(anchor).ino());
            assert_eq!(metadata(anchor).mode() & 0o777, 0o600);
        }
        let target = MAX_SLOTS;
        let inode = metadata(&first[target]).ino();
        std::fs::remove_file(&first[target]).unwrap();
        let early = shm_frame(&[2], 22);
        assert_eq!(metadata(&early[0]).nlink(), 1);
        assert_eq!(std::fs::read(&anchors[target]).unwrap()[0], 11);
        let reused = shm_frame(&[2], 33);
        assert_eq!(metadata(&reused[0]).ino(), inode);
        let busy = shm_frame(&[2], 44);
        assert_eq!(metadata(&busy[0]).nlink(), 1);
        assert_eq!(std::fs::read(&busy[0]).unwrap()[0], 44);
        assert_eq!(std::fs::read(&reused[0]).unwrap()[0], 33);
        assert_eq!(std::fs::read(&first[1]).unwrap()[0], 11);
        cleanup_on_exit(&mut io::sink());
        for path in anchors
            .into_iter()
            .chain(first)
            .chain(early)
            .chain(reused)
            .chain(busy)
        {
            assert!(!std::path::Path::new(&path).exists(), "leaked {path}");
        }
    }

    #[test]
    fn shm_flush_preserves_all_slots_in_frame_and_cleans_up() {
        let _guard = SHM_TEST.lock().unwrap();
        if !shm_supported() {
            return;
        }
        let caps = GpuCaps {
            mode: GpuMode::KittyShm,
            cell_w: 10,
            cell_h: 20,
        };
        begin_frame(caps, false, false, false);
        for slot in 0..24u16 {
            let ok = render_panel(Rect::new(slot * 2, 0, 2, 2), u64::from(slot) + 1, |fb| {
                fb.set_px(0, 0, 120, 240, 180, 255);
            });
            assert!(ok, "slot {slot} must fit within MAX_SLOTS");
        }
        let mut out = Vec::new();
        flush_pending(&mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.matches("a=T,t=s,f=32,").count(), 24);
        let records: Vec<String> = KITTY.with(|cell| {
            cell.borrow()
                .shm_files
                .iter()
                .map(|img| img.name.clone())
                .collect()
        });
        assert_eq!(records.len(), 24);
        for rec in &records {
            let bytes = read_shm_record(rec).unwrap_or_else(|e| panic!("missing {rec}: {e}"));
            let expected = 20 * 40 * 4;
            // Darwin rounds POSIX shm `st_size` up to the VM page size (16 KiB on Apple Silicon).
            #[cfg(target_os = "macos")]
            assert!(bytes.len() >= expected, "got {} < {expected}", bytes.len());
            #[cfg(not(target_os = "macos"))]
            assert_eq!(bytes.len(), expected);
            assert_eq!(&bytes[..4], &[120, 240, 180, 255]);
        }
        let mut exit_buf = Vec::new();
        cleanup_on_exit(&mut exit_buf);
        for rec in &records {
            assert!(read_shm_record(rec).is_err(), "leaked {rec}");
        }
    }

    #[test]
    fn encode_shm_name_b64_matches_general_encoder() {
        let name = shm_name(0x1234_5678, 17, 0xfeed_beef_cafe_0042);
        let fast = encode_shm_name_b64(&name);
        let mut expected = String::new();
        encode_base64(&name, &mut expected);
        assert_eq!(&fast[..], expected.as_bytes());
    }

    #[test]
    fn shadowterm_detection_preserves_existing_terminal_matrix() {
        for (term, prog, ghostty_dir, kitty_win, konsole_ver, expected) in [
            (
                "xterm-256color",
                "ShadowTerm",
                false,
                false,
                false,
                (true, true),
            ),
            (
                "xterm-256color",
                "shadowterm",
                false,
                false,
                false,
                (true, true),
            ),
            (
                "xterm-256color",
                "SHADOWTERM",
                false,
                false,
                false,
                (true, true),
            ),
            ("xterm-shadowterm", "", false, false, false, (true, true)),
            ("dumb", "ShadowTerm", false, false, false, (false, false)),
            (
                "xterm-256color",
                "ghostty",
                false,
                false,
                false,
                (true, true),
            ),
            ("xterm-256color", "", true, false, false, (true, true)),
            ("xterm-256color", "", false, true, false, (true, true)),
            ("xterm-ghostty", "", false, false, false, (true, true)),
            ("xterm-kitty", "", false, false, false, (true, true)),
            (
                "xterm-256color",
                "WezTerm",
                false,
                false,
                false,
                (false, true),
            ),
            ("xterm-256color", "", false, false, true, (false, true)),
            ("xterm-256color", "", false, false, false, (false, false)),
        ] {
            assert_eq!(
                detect_kitty_family_from(term, prog, ghostty_dir, kitty_win, konsole_ver),
                expected,
                "term={term} prog={prog}"
            );
        }
    }

    #[test]
    fn shadowterm_scanlines_suppressed_unless_env_or_crt_enabled() {
        for (prog, env_val, expected) in [
            ("ShadowTerm", None, true),
            ("shadowterm", Some(""), true),
            ("SHADOWTERM", Some("0"), true),
            ("ShadowTerm", Some("off"), true),
            ("ShadowTerm", Some("1"), false),
            ("ShadowTerm", Some("on"), false),
            ("shadowterm", Some("ON"), false),
            ("ghostty", None, false),
            ("ghostty", Some("0"), false),
            ("", None, false),
        ] {
            assert_eq!(
                suppress_default_scanlines_for(prog, env_val),
                expected,
                "prog={prog} env={env_val:?}"
            );
        }
        let caps = GpuCaps {
            mode: GpuMode::KittyDirect,
            ..GpuCaps::default()
        };
        let bg = super::super::color_rgb(crate::theme::pal().panel);
        let prev = KITTY.with_borrow(|st| st.suppress_default_scanlines);
        KITTY.with_borrow_mut(|st| st.suppress_default_scanlines = true);
        begin_frame(caps, false, false, false);
        assert!(render_panel(Rect::new(0, 0, 4, 2), 11, |_| {}));
        assert_eq!(KITTY.with_borrow(|st| st.slots[0].scanlines), None);
        begin_frame(caps, false, false, true);
        assert!(render_panel(Rect::new(0, 0, 4, 2), 11, |_| {}));
        assert_eq!(
            KITTY.with_borrow(|st| st.slots[0].scanlines),
            Some((true, bg))
        );
        KITTY.with_borrow_mut(|st| st.suppress_default_scanlines = false);
        begin_frame(caps, false, false, false);
        assert!(render_panel(Rect::new(0, 0, 4, 2), 11, |_| {}));
        assert_eq!(
            KITTY.with_borrow(|st| st.slots[0].scanlines),
            Some((false, bg))
        );
        KITTY.with_borrow_mut(|st| st.suppress_default_scanlines = prev);
        cleanup_on_exit(&mut io::sink());
    }

    #[test]
    fn gpu_env_gates_and_mode_resolution_preserve_existing_rules() {
        for (gpu_env, tmux, sty, no_color, expected) in [
            (None, false, false, false, false),
            (Some("1"), false, false, false, false),
            (Some("on"), false, false, false, false),
            (Some("0"), false, false, false, true),
            (Some("off"), false, false, false, true),
            (Some("OFF"), false, false, false, true),
            (None, true, false, false, true),
            (None, false, true, false, true),
            (None, false, false, true, true),
        ] {
            assert_eq!(
                gpu_blocked_by(gpu_env, tmux, sty, no_color),
                expected,
                "gpu_env={gpu_env:?} tmux={tmux} sty={sty} no_color={no_color}"
            );
        }
        let (st_shm, st_any) =
            detect_kitty_family_from("xterm-256color", "ShadowTerm", false, false, false);
        assert_eq!(
            resolve_gpu_mode(false, st_shm, st_any, false, true),
            GpuMode::KittyShm
        );
        assert_eq!(
            resolve_gpu_mode(false, st_shm, st_any, true, true),
            GpuMode::KittyDirect
        );
        assert_eq!(
            resolve_gpu_mode(false, st_shm, st_any, false, false),
            GpuMode::KittyDirect
        );
        assert_eq!(
            resolve_gpu_mode(true, st_shm, st_any, false, true),
            GpuMode::Disabled
        );
        let (wz_shm, wz_any) =
            detect_kitty_family_from("xterm-256color", "WezTerm", false, false, false);
        assert_eq!(
            resolve_gpu_mode(false, wz_shm, wz_any, false, true),
            GpuMode::KittyDirect
        );
        let (uk_shm, uk_any) = detect_kitty_family_from("xterm-256color", "", false, false, false);
        assert_eq!(
            resolve_gpu_mode(false, uk_shm, uk_any, false, true),
            GpuMode::Disabled
        );
    }

    #[cfg(target_os = "linux")]
    fn publish_ring_batch(ring: &mut shm_ring::Ring, slot: &SlotState, frame: u64) -> Vec<String> {
        let pid = std::process::id();
        (0..MAX_SLOTS)
            .map(|i| {
                let path = format!("/dev/shm/.cc_test_r64_{pid}_f{frame}_{i}");
                ring.publish(&path, slot, frame)
                    .unwrap_or_else(|err| panic!("frame {frame} slot {i} failed: {err}"));
                path
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn shm_ring_supports_continuous_32_panel_frames_and_orphan_bounds() {
        use std::os::unix::fs::MetadataExt;
        let _guard = SHM_TEST.lock().unwrap();
        assert_eq!(shm_ring::COUNT, 64);
        assert_eq!(shm_ring::LIMIT, 128 * 1024 * 1024);
        assert_eq!(SHM_BUDGET, 64 * 1024 * 1024);
        if std::path::Path::new("/proc/self").is_dir() {
            let dead = u32::MAX;
            assert!(shm_ring::is_orphan(&format!(".cc_r_{dead}_0")));
            assert!(shm_ring::is_orphan(&format!(".cc_r_{dead}_63")));
            assert!(!shm_ring::is_orphan(&format!(".cc_r_{dead}_64")));
            assert!(!shm_ring::is_orphan(&format!(
                ".cc_r_{}_0",
                std::process::id()
            )));
        }
        if !shm_supported() {
            return;
        }
        let ino = |path: &str| std::fs::metadata(path).unwrap().ino();
        let anchor = |i: usize| format!("/dev/shm/.cc_r_{}_{i}", std::process::id());
        let mut ring = shm_ring::Ring::default();
        let mut slot = SlotState {
            w: 20,
            h: 40,
            ..SlotState::default()
        };
        slot.fb.resize_no_clear(slot.w, slot.h);
        let f1 = publish_ring_batch(&mut ring, &slot, 1);
        let f1_inos: Vec<u64> = (0..MAX_SLOTS).map(|i| ino(&anchor(i))).collect();
        for (i, path) in f1.iter().enumerate() {
            assert_eq!(ino(path), f1_inos[i]);
            std::fs::remove_file(path).unwrap();
        }
        let f2 = publish_ring_batch(&mut ring, &slot, 2);
        let f2_inos: Vec<u64> = (MAX_SLOTS..shm_ring::COUNT)
            .map(|i| ino(&anchor(i)))
            .collect();
        for (i, path) in f2.iter().enumerate() {
            assert_eq!(ino(path), f2_inos[i]);
            std::fs::remove_file(path).unwrap();
        }
        let f3 = publish_ring_batch(&mut ring, &slot, 3);
        for (i, path) in f3.iter().enumerate() {
            assert_eq!(ino(path), f1_inos[i]);
            std::fs::remove_file(path).unwrap();
        }
        ring.clear();
        for i in 0..shm_ring::COUNT {
            assert!(!std::path::Path::new(&anchor(i)).exists());
        }
    }
}
