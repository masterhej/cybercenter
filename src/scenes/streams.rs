//! Character instruments. Preserve real terminal glyphs (including in
//! ASCII mode) and fit complete groups instead of slicing off their ends.
use super::{SceneState, hash};
use crate::theme::{self, AMBER, BAR, EDGE, GRID, MINT, MUTED, TEAL, TEXT, bold, fg, row, write};
use ratatui::{buffer::Buffer, layout::Rect, style::Color};

fn center(buf: &mut Buffer, r: Rect, s: &str, ink: Color) {
    let pad = r.width.saturating_sub(s.chars().count() as u16) / 2;
    theme::ellipsize(
        buf,
        Rect::new(r.x + pad, r.y, r.width - pad, r.height),
        s,
        bold(ink),
    );
}

pub(super) fn header(buf: &mut Buffer, r: Rect, title: &str, tag: &str) {
    let line = row(r, 0);
    theme::fill(buf, line, BAR);
    let label = theme::trailing(buf, line, tag, bold(MINT));
    theme::ellipsize(buf, label, title, bold(TEAL));
}

pub(super) fn code(buf: &mut Buffer, r: Rect, state: &SceneState) {
    let count = if r.width >= 114 {
        3
    } else if r.width >= 59 {
        2
    } else {
        1
    };
    theme::columns(buf, r, count, state.ascii, |buf, col, i| {
        let (file, code) = match i {
            0 => ("trace.rs", TRACE),
            1 => ("signal.rs", SIGNAL),
            _ => ("canvas.rs", CANVAS),
        };
        let offset = u16::from(count > 1 && col.height >= 7);
        let tick = state.tick / (18 + 3 * u64::from(i));
        if offset > 0 {
            header(
                buf,
                col,
                file,
                &format!("L{:02}", 1 + tick as usize % code.len()),
            );
        }
        code_window(buf, super::below(col, offset.into()), code, tick);
    });
}

const TRACE: &[&str] = &[
    "fn trace(src: &Stream) {",
    "  let mut span = 0;",
    "  for ev in src {",
    "    let t = ev.time();",
    "    span += ev.len();",
    "    if ev.is_ready() {",
    "      emit(t, span);",
    "      span = 0;",
    "    }",
    "  }",
    "}",
    "",
    "// read the next frame",
    "trace(&stream);",
];
const SIGNAL: &[&str] = &[
    "fn smooth(xs: &[f32]) {",
    "  let mut lo = 0.0_f32;",
    "  let mut hi = 1.0_f32;",
    "  for &v in xs {",
    "    lo = lo.min(v);",
    "    hi = hi.max(v);",
    "    let d = hi - lo;",
    "    let x = (v - lo) / d;",
    "    emit(x);",
    "  }",
    "}",
    "",
    "// normalize each sample",
    "smooth(&samples);",
];
const CANVAS: &[&str] = &[
    "fn paint(frame: &mut Frame) {",
    "  let area = frame.area();",
    "  let mid = area.height / 2;",
    "  for x in 0..area.width {",
    "    let y = sample(x, mid);",
    "    let p = (x, y);",
    "    if area.contains(p.into()) {",
    "      mark(frame, p);",
    "    }",
    "  }",
    "}",
    "",
    "// present the signal",
    "paint(&mut frame);",
];

fn code_window(buf: &mut Buffer, r: Rect, lines: &[&str], tick: u64) {
    let focus = (r.height / 3).min(4);
    for i in 0..r.height {
        let y = r.y + i;
        let idx = (i as usize + tick as usize) % lines.len();
        let line = lines[idx];
        let ink = if i == focus {
            MINT
        } else if line.starts_with("//") {
            MUTED
        } else {
            TEAL
        };
        if i == focus {
            theme::fill(buf, row(r, i), BAR);
        }
        write(
            buf,
            row(r, i),
            &format!("{:02}", idx + 1),
            fg(if i == focus { AMBER } else { MUTED }),
        );
        if r.width < 6 {
            continue;
        }
        let body = Rect::new(r.x + 4, y, r.width - 4, 1);
        let indent = (line.len() - line.trim_start().len()) as u16;
        let indent = indent.min(body.width.saturating_sub(line.trim_start().len() as u16));
        let code = Rect::new(body.x + indent, y, body.width - indent, 1);
        theme::ellipsize(buf, code, line.trim_start(), fg(ink));
        if let Some(word @ ("let" | "fn" | "for" | "if")) = line.split_whitespace().next() {
            write(buf, code, word, bold(AMBER));
        }
    }
}

pub(super) fn hex(buf: &mut Buffer, r: Rect, state: &SceneState) {
    let cols = r.width.saturating_sub(7) / 4;
    let digits = b" .:-=+*#";
    let marks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let gutter = (r.width.saturating_sub(cols * 4 + 7) / 2).min(3);
    for i in 0..r.height {
        let address = ((state.tick / 4 + u64::from(i)) * u64::from(cols)) & 0xffff;
        let y = r.y + i;
        let x = r.x + gutter;
        write(buf, row(r, i), &format!("{address:04X}"), fg(MUTED));
        for j in 0..cols {
            let byte = (hash(state.seed ^ (address + u64::from(j))) & 255) as u8;
            let index = usize::from(byte >> 5);
            let ink = [EDGE, MUTED, MUTED, TEAL, TEAL, MINT, MINT, AMBER][index];
            write(
                buf,
                Rect::new(x + 5 + j * 3, y, 2, 1),
                &format!("{byte:02X}"),
                fg(ink),
            );
            let mark = if state.ascii {
                char::from(digits[index])
            } else {
                marks[index]
            };
            buf[(x + 6 + 3 * cols + j, y)].set_char(mark).set_fg(ink);
        }
    }
}

pub(super) fn cipher(buf: &mut Buffer, r: Rect, state: &SceneState) {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789!@#$%&*";
    let groups = (r.width.saturating_add(1)) / 5;
    if groups == 0 {
        return;
    }
    let gutter = r.width.saturating_sub(groups * 5 - 1) / 2;
    let phase = state.tick / 3;
    for x in 0..groups {
        let period = u64::from(r.height) + 4;
        let seed = hash(state.seed ^ u64::from(x));
        let head = (seed % period + phase % period) % period;
        for y in 0..r.height {
            let fade = (head + period - u64::from(y)) % period;
            let ink = match fade {
                0 => TEXT,
                1 => MINT,
                2..=3 => TEAL,
                4..=5 => MUTED,
                _ => EDGE,
            };
            let n = hash(seed ^ u64::from(y) ^ (phase / (fade / 2 + 1)));
            for offset in 0..4 {
                let ch = CHARS[((n >> (offset * 8)) as u8 as usize) % CHARS.len()];
                buf[(r.x + gutter + x * 5 + offset, r.y + y)]
                    .set_char(char::from(ch))
                    .set_fg(ink);
            }
        }
    }
}

pub(super) fn randomart(buf: &mut Buffer, r: Rect, state: &SceneState) {
    // A mirrored field keeps the same center line on odd and even widths.
    let t = state.tick as f32 * 0.035;
    let step = hash(state.seed) % 100;
    for y in 0..r.height {
        let v = (2. * f32::from(y) + 1.) / f32::from(r.height) - 1.;
        for x in 0..r.width.div_ceil(2) {
            let u = 1. - (2. * f32::from(x) + 1.) / f32::from(r.width);
            let seed = hash(state.seed ^ (u64::from(y) << 20) ^ u64::from(x));
            let wave = (u * 11. + v * 3. + t).cos() + (v * 8. - t + step as f32).sin();
            let shape = (wave + 0.7 * (u * 17. - v * 5. + t * 0.63).cos()).abs();
            let rank = (shape * 2.7 + ((seed >> 4) % 4) as f32 * 0.54 - u * 2.) as usize;
            let (mark, ink) = [
                (' ', GRID),
                ('.', EDGE),
                ('o', MUTED),
                ('+', TEAL),
                ('=', TEAL),
                ('*', MINT),
                ('X', MINT),
                ('B', AMBER),
                ('@', TEXT),
            ][rank.min(8)];
            for column in [r.x + x, r.right() - 1 - x] {
                buf[(column, r.y + y)].set_char(mark).set_fg(ink);
            }
        }
    }
}

// Five rows in both the narrow and regular faces. Each bit is one stroke.
const WIDE: [[u8; 5]; 5] = [
    [15, 16, 16, 16, 15],
    [17, 10, 4, 4, 4],
    [30, 17, 30, 17, 30],
    [31, 16, 30, 16, 31],
    [30, 17, 30, 18, 17],
];
const SLIM: [[u8; 5]; 5] = [
    [7, 4, 4, 4, 7],
    [5, 5, 2, 2, 2],
    [6, 5, 6, 5, 6],
    [7, 4, 6, 4, 7],
    [6, 5, 6, 5, 5],
];

fn banner_stroke(font: &[[u8; 5]; 5], w: u16, cell: u16, y: u16) -> bool {
    let col = cell % (w + 1);
    if col == w {
        return false;
    }
    let pixels = font[(cell / (w + 1)) as usize][usize::from(y)];
    pixels & (1 << (w - col - 1)) != 0
}

pub(super) fn banners(buf: &mut Buffer, r: Rect, state: &SceneState) {
    if r.width < 19 || r.height < 5 {
        center(buf, row(r, r.height / 2), "CYBERCENTER", MINT);
        return;
    }
    let (font, w, subhead) = if r.width >= 29 {
        (&WIDE, 5, "C O N T R O L   C E N T E R")
    } else {
        (&SLIM, 3, "CONTROL CENTER")
    };
    let width = w * 5 + 4;
    let sx = (r.width / width).min((r.height / 3).max(1));
    let sy = ((r.height.saturating_sub(2) / 5).max(1)).min(sx);
    let left = r.x + (r.width - width * sx) / 2;
    let caption = u16::from(r.height >= 5 * sy + 2);
    let top = (r.height - 5 * sy - 2 * caption) / 2;
    let glyph = if state.ascii { '#' } else { '█' };
    let scan = (state.tick / 3) % u64::from(width * sx + 10);
    for y in 0..5 * sy {
        let ink = [MINT, TEXT, TEAL, MINT, TEAL][usize::from(y / sy)];
        for x in 0..width * sx {
            if banner_stroke(font, w, x / sx, y / sy) {
                let color = if scan == u64::from(x) { AMBER } else { ink };
                buf[(left + x, r.y + top + y)].set_char(glyph).set_fg(color);
            }
        }
    }
    if caption != 0 {
        center(buf, row(r, top + 5 * sy + 1), subhead, TEXT);
    }
}

pub(super) fn manual(buf: &mut Buffer, r: Rect, ascii: bool) {
    use crate::keymap::{DESK_HELP, MOVE_HELP};
    if r.width < 73 || r.height < 15 {
        return quick_keys(buf, r, ascii);
    }
    let glossary = r.height >= 23;
    let extra = if glossary { 8 } else { 0 };
    let body = Rect {
        height: r.height - extra,
        ..r
    };
    theme::columns(buf, body, 2, ascii, |buf, col, i| {
        let (title, keys) = if i == 0 {
            (" MOVE & FOCUS", MOVE_HELP)
        } else {
            (" DASHBOARD", DESK_HELP)
        };
        theme::key_table(buf, col, title, keys, false);
    });
    if glossary {
        theme::source_legend(buf, super::below(r, body.height.into()));
    }
}

fn quick_keys(buf: &mut Buffer, r: Rect, ascii: bool) {
    use crate::keymap::QUICK_HELP;
    let count = if r.width >= 49 { 2 } else { 1 };
    let per_col = QUICK_HELP.len().div_ceil(count as usize);
    theme::columns(buf, r, count, ascii, |buf, col, i| {
        let start = i as usize * per_col;
        let title = if i == 0 {
            " CYBERCENTER(1)"
        } else {
            " DESK & LIBRARY"
        };
        let keys = &QUICK_HELP[start..QUICK_HELP.len().min(start + per_col)];
        theme::key_table(buf, col, title, keys, false);
    });
}

fn ship_sprite(r: Rect) -> (&'static [&'static str], [u16; 2]) {
    const CRUISER: &[&str] = &[
        r"               /\               ",
        r"              /++\              ",
        r"          |  /_/\_\  |          ",
        r"         /| /|[==]|\ |\         ",
        r"     ___/ |/ |[==]| \| \___     ",
        r"   _/  _  /  \____/  \  _  \_   ",
        r"  /   /.\ | + |  | + | /.\   \  ",
        r" /___/___\|___/  \___|/___\___\ ",
        r"     \___/    \__/    \___/     ",
        r"      | |              | |      ",
    ];
    const LARGE: &[&str] = &[
        r"        /\        ",
        r"    ___/==\___    ",
        r"  _/ + |  | + \_  ",
        r" / [O] \__/ [O] \ ",
        r"/_____/ /\ \_____\",
        r"    ||      ||    ",
    ];
    const SMALL: &[&str] = &[r"   /\   ", r"__/==\__", r"\_o__o_/"];
    if r.height >= 15 && r.width >= 60 {
        (CRUISER, [7, 24])
    } else if r.height >= 7 && r.width >= 20 {
        (LARGE, [4, 12])
    } else {
        (SMALL, [2, 5])
    }
}

pub(super) fn ship(buf: &mut Buffer, r: Rect, state: &SceneState) {
    if r.height < 3 || r.width < 8 {
        return;
    }
    let (sprite, thrusters) = ship_sprite(r);
    let span = (usize::from(r.width) - sprite[0].len()) as u64;
    let phase = (state.tick as f32 * 0.032 + (state.seed % 97) as f32).sin();
    let dx = (span as f32 * (0.5 + 0.44 * phase)).round() as u16;
    let dy = (r.height - sprite.len() as u16) / 3;
    let mut star_state = state.seed;
    for n in 0..usize::from(r.width) * usize::from(r.height.div_ceil(12)) {
        let x = (n % usize::from(r.width)) as u16;
        star_state = hash(star_state ^ u64::from(x));
        let velocity = 2 + star_state % 5;
        let y = ((star_state % u64::from(r.height) + state.tick / velocity) % u64::from(r.height))
            as u16;
        let (ch, color) = if velocity < 4 {
            ('+', MUTED)
        } else {
            ('.', TEAL)
        };
        buf[(r.x + x, r.y + y)].set_char(ch).set_fg(color);
    }
    for (i, line) in sprite.iter().enumerate() {
        let line_area = Rect::new(r.x + dx, r.y + dy + i as u16, sprite[0].len() as u16, 1);
        let color = if i == 0 {
            MINT
        } else if i + 1 == sprite.len() {
            AMBER
        } else {
            TEAL
        };
        write(buf, line_area, line, bold(color));
    }
    for y in dy + sprite.len() as u16..r.height {
        for x in thrusters {
            let hot = (state.tick / 3 + u64::from(x + y)).is_multiple_of(3);
            let dot = if hot { ':' } else { '|' };
            buf[(r.x + dx + x, r.y + y)]
                .set_char(dot)
                .set_fg(if hot { AMBER } else { TEAL });
        }
    }
}

pub(super) fn log_row(
    buf: &mut Buffer,
    r: Rect,
    clock: &str,
    message: &str,
    accent: Color,
    ascii: bool,
) {
    let stamp = if r.width < 34 {
        clock.get(3..).unwrap_or(clock)
    } else {
        clock
    };
    let w = stamp.len() as u16;
    write(buf, r, stamp, fg(MUTED));
    if r.width > w + 3 {
        write(
            buf,
            Rect::new(r.x + w + 1, r.y, 1, 1),
            if ascii { "*" } else { "◆" },
            bold(accent),
        );
        let msg = Rect::new(r.x + w + 3, r.y, r.width - w - 3, 1);
        theme::ellipsize(buf, msg, message, fg(accent));
    }
}
