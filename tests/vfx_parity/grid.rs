//! Exercise the real dashboard, including the terminal transport. A registered
//! rectangle by itself does not prove a single visible pixel was transmitted.
use super::*;
use cybercenter::{
    catalog::PANELS,
    holo,
    layout::{HitMap, HitTarget},
    model::Snapshot,
    ui::draw_with_fx,
};
use ratatui::layout::{Margin, Rect};

// These effects are made of letters, symbols and terminal colours by design.
// Future instruments default to requiring a plot on both rendering paths.
fn character_effect(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Matrix
            | Kind::Code
            | Kind::Hex
            | Kind::Logs
            | Kind::Passwords
            | Kind::Randomart
            | Kind::Banners
            | Kind::Trees
            | Kind::Manuals
            | Kind::Files
            | Kind::Transfers
            | Kind::Ascii
    )
}

fn placement(stream: &str, offset: usize) -> Rect {
    let cursor = stream[..offset].rsplit_once("\x1b[").unwrap().1;
    let (row, col) = cursor.strip_suffix('H').unwrap().split_once(';').unwrap();
    let fields = stream[offset..].split_once(';').unwrap().0;
    Rect::new(
        col.parse::<u16>().unwrap() - 1,
        row.parse::<u16>().unwrap() - 1,
        parse_kv(fields, "c").unwrap().try_into().unwrap(),
        parse_kv(fields, "r").unwrap().try_into().unwrap(),
    )
}

fn check_image(panes: &[(Kind, Rect)], area: Rect, img: &DecodedImage) {
    let mut owners = panes.iter().filter(|(_, p)| p.intersection(area) == area);
    let (kind, _) = owners
        .next()
        .unwrap_or_else(|| panic!("image escaped its pane: {area:?}"));
    assert!(owners.next().is_none(), "{kind:?} ambiguous placement");
    assert!(
        holo::skip_rects(|rs| rs.contains(&area)),
        "{kind:?} unprotected image"
    );
    assert!(!area.is_empty() && img.w > 0 && img.h > 0, "{kind:?}");
    assert_eq!(img.rgb.len(), img.w * img.h * 3, "{kind:?}");
    let (lo, hi) = img
        .rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|px| px[0].max(px[1]).max(px[2]))
        .fold((255, 0), |(a, b), v| (a.min(v), b.max(v)));
    assert!(
        hi.saturating_sub(lo) >= 32,
        "{kind:?} blank plot at {area:?} ({lo}..{hi})"
    );
}

fn check_transport(wire: &[u8], panes: &[(Kind, Rect)]) -> Vec<Rect> {
    let stream = std::str::from_utf8(wire).unwrap();
    let plots: Vec<_> = stream
        .match_indices("\x1b_Ga=T,")
        .map(|(offset, _)| placement(stream, offset))
        .collect();
    let images = decode_kitty_stream(wire);
    assert_eq!(plots.len(), images.len(), "incomplete graphics transfer");
    for (&area, img) in plots.iter().zip(&images) {
        check_image(panes, area, img);
    }
    plots
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Output {
    Kitty,
    Unicode,
    Ascii,
    Monochrome,
}

fn check_cells(buf: &Buffer, area: Rect, kind: Kind, output: Output) {
    let mut nonempty = 0;
    let mut shapes = 0;
    for p in area.positions() {
        let sym = buf[p].symbol();
        if sym.trim().is_empty() {
            continue;
        }
        nonempty += 1;
        if sym.starts_with(|ch: char| {
            ('\u{2500}'..='\u{28ff}').contains(&ch) || ".:-=+*#%@".contains(ch)
        }) {
            shapes += 1;
        }
    }
    assert!(nonempty >= 8, "empty {output:?} effect {kind:?} {area:?}");
    if !character_effect(kind) {
        assert!(
            shapes * 20 >= area.area(),
            "missing {output:?} plot {kind:?} {area:?}"
        );
    }
}

fn check_panes(buf: &Buffer, panes: &[(Kind, Rect)], output: Output) {
    let mut wire = Vec::new();
    flush_pending(&mut wire).unwrap();
    if output != Output::Kitty {
        assert!(wire.is_empty());
    }
    if output == Output::Ascii {
        assert!(buf.content.iter().all(|c| c.symbol().is_ascii()));
    }
    let images = check_transport(&wire, panes);
    // A single summary row leaves no space for extra labels. Native
    // graphics live behind glyphs, so leftover subtitles mask the artwork.
    // The CPU spark grid has its own reserved subcolumns for core IDs.
    for plot in images.iter().filter(|r| r.height <= 3) {
        if panes
            .iter()
            .any(|(k, p)| *k == Kind::System && p.intersects(*plot))
        {
            continue;
        }
        assert!(
            plot.positions().all(|p| buf[p].symbol().trim().is_empty()),
            "text over a shallow plot {plot:?} in {panes:?}"
        );
    }
    for &(kind, area) in panes {
        if output == Output::Kitty && !character_effect(kind) {
            assert!(
                images.iter().any(|r| area.intersects(*r)),
                "missing native plot {kind:?} {area:?}"
            );
        } else {
            check_cells(buf, area, kind, output);
        }
    }
}

fn render_page(
    state: &ViewState,
    sources: &BTreeMap<String, Snapshot>,
    output: Output,
) -> Vec<(Kind, Rect)> {
    cleanup_on_exit(&mut std::io::sink());
    set_runtime_caps(GpuCaps {
        mode: if output != Output::Unicode {
            GpuMode::KittyDirect
        } else {
            GpuMode::Disabled
        },
        cell_w: 5,
        cell_h: 10,
    });
    let mut hits = HitMap::default();
    let screen = state.nav.screen_area;
    let mut term = Terminal::new(TestBackend::new(screen.width, screen.height)).unwrap();
    term.draw(|f| draw_with_fx(f, state, sources, &mut hits, None))
        .unwrap();
    let panes: Vec<_> = hits
        .regions
        .iter()
        .flatten()
        .filter_map(|h| {
            if let HitTarget::Pane(i) = h.target {
                // At 16×5 the title is the only chrome. The plot can touch
                // all other edges of the window, including the last row.
                let r = h.rect;
                let content = if r.width < 18 || r.height < 6 {
                    Rect::new(r.x, r.y + 1, r.width, r.height - 1)
                } else {
                    r.inner(Margin::new(1, 1))
                };
                Some((state.widgets()[i].kind, content))
            } else {
                None
            }
        })
        .collect();
    assert!(!panes.is_empty());
    check_panes(term.backend().buffer(), &panes, output);
    cleanup_on_exit(&mut std::io::sink());
    panes
}

fn page(kinds: &[Kind], layout: DeskLayout, (w, h): (u16, u16), mode: Mode) -> ViewState {
    let mut st = build_state(None, ThemeId::PhosphorMint, layout, 72);
    st.mode = mode;
    if mode != Mode::Demo {
        st.signals = Default::default();
    }
    st.nav.screen_area = Rect::new(0, 0, w, h);
    let d = &mut st.config.dashboards[0];
    d.home = kinds.to_vec();
    st.selected = d.index_of(kinds[0]).unwrap();
    st.secondary = d.index_of(kinds[1]).unwrap();
    st
}

fn sweep(size: (u16, u16), layout: DeskLayout, mode: Mode, output: Output) {
    let mut start = 0;
    while start < PANELS.len() {
        let kinds: Vec<_> = PANELS.iter().copied().cycle().skip(start).take(6).collect();
        let mut state = page(&kinds, layout, size, mode);
        state.ascii = output == Output::Ascii;
        state.reduced_color = output == Output::Monochrome;
        let panes = render_page(&state, &BTreeMap::new(), output);
        for (idx, (kind, _)) in panes.iter().enumerate() {
            assert_eq!(
                *kind, kinds[idx],
                "skipped channel on page starting at {start}"
            );
        }
        start += panes.len();
    }
}

#[test]
fn every_channel_has_a_visible_image_or_text_effect_in_the_grid() {
    sweep(
        (132, 34),
        DeskLayout::CommandGrid,
        Mode::Demo,
        Output::Kitty,
    );
    sweep((64, 20), DeskLayout::CommandGrid, Mode::Demo, Output::Kitty);
    // One tile after a terminal split, leaving only 16×4 content cells.
    sweep((18, 6), DeskLayout::CommandGrid, Mode::Demo, Output::Kitty);
    sweep((16, 5), DeskLayout::CommandGrid, Mode::Demo, Output::Kitty);
    sweep(
        (160, 50),
        DeskLayout::ControlDesk,
        Mode::Demo,
        Output::Kitty,
    );
}

#[test]
fn every_channel_has_a_cell_fallback_in_small_tiles() {
    for output in [Output::Unicode, Output::Ascii, Output::Monochrome] {
        sweep((64, 20), DeskLayout::CommandGrid, Mode::Demo, output);
        sweep((16, 5), DeskLayout::CommandGrid, Mode::Demo, output);
    }
}

#[test]
fn no_feed_yet_keeps_grid_graphics_visible() {
    sweep(
        (132, 34),
        DeskLayout::CommandGrid,
        Mode::Live,
        Output::Kitty,
    );
    sweep((20, 8), DeskLayout::CommandGrid, Mode::Live, Output::Kitty);
}

// A transport error may leave a cached message but no typed observations.
// Use the real dashboard's per-widget lookup keys, including shared sources.
fn failed_sources(state: &ViewState, cached_line: bool) -> BTreeMap<String, Snapshot> {
    let mut data = BTreeMap::new();
    for widget in state.widgets() {
        let Some(key) = widget.kind.source_key() else {
            continue;
        };
        let id = match key {
            "system" | "moon" => key.to_owned(),
            _ => format!("{}:{key}", widget.id),
        };
        let lines = if cached_line {
            vec!["Last contact 06:00 UTC".into()]
        } else {
            Vec::new()
        };
        data.insert(
            id,
            Snapshot {
                id: key.into(),
                source: key.into(),
                error: Some("Source offline".into()),
                lines,
                ..Default::default()
            },
        );
    }
    data
}

#[test]
fn grid_waits_for_missing_measurements_even_with_cached_status_lines() {
    let feeds: Vec<_> = PANELS
        .iter()
        .copied()
        .filter(|k| k.source_key().is_some())
        .collect();
    for kinds in feeds.chunks(4) {
        let wall: Vec<_> = kinds
            .iter()
            .copied()
            .chain(PANELS.iter().copied().filter(|k| !kinds.contains(k)))
            .take(4)
            .collect();
        let state = page(&wall, DeskLayout::CommandGrid, (80, 24), Mode::Live);
        for cached_line in [false, true] {
            let data = failed_sources(&state, cached_line);
            let drawn = render_page(&state, &data, Output::Kitty);
            assert_eq!(drawn.len(), 4);
        }
    }
}

#[test]
fn empty_watchlists_do_not_leave_a_hole_in_a_demo_wall() {
    use Kind::*;
    let kinds = [Stocks, Weather, Satellites, Flights, Probe, GlobalThreats];
    let mut st = page(&kinds, DeskLayout::CommandGrid, (132, 34), Mode::Demo);
    for w in &mut st.config.dashboards[0].widgets {
        w.symbols.clear();
        w.cities.clear();
        w.satellites.clear();
    }
    assert_eq!(
        render_page(&st, &BTreeMap::new(), Output::Kitty).len(),
        kinds.len()
    );
}

#[test]
fn core_sparks_and_fft_have_visible_traces_even_in_short_rows() {
    use Kind::*;
    for size in [(132, 34), (80, 24), (64, 20), (28, 9), (16, 5)] {
        let kinds = [System, Scope, Matrix, Hex, Code, Logs];
        let mut st = page(&kinds, DeskLayout::CommandGrid, size, Mode::Demo);
        let system = st.widget().id.clone();
        let scope = st.widgets()[st.secondary].id.clone();
        st.telemetry_pages
            .insert(system.clone(), cybercenter::telemetry::Page::Cpu);
        st.telemetry_ctrls.entry(system).or_default().core_style = 1;
        st.scope_modes.insert(scope, ScopeMode::Spectrum);
        for output in [Output::Kitty, Output::Unicode] {
            render_page(&st, &BTreeMap::new(), output);
        }
        let mut quiet = page(&[Scope, Matrix], DeskLayout::CommandGrid, size, Mode::Live);
        set_scope_mode(&mut quiet, ScopeMode::Spectrum);
        for active in [false, true] {
            quiet.signals.audio.active = active;
            render_page(&quiet, &BTreeMap::new(), Output::Kitty);
        }
    }
}
