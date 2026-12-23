//! Process and transfer tables share the host sample, units, meters and
//! history panels with System. Reserve rows for a chart only after every
//! sampled row fits. Never replace the device or process name with a bar.
use super::*;
use crate::metrics::Task;
use std::collections::BTreeMap;

fn history_height(area: Rect, host: &Host, entries: usize) -> u16 {
    let rows = u16::try_from(entries).unwrap_or(u16::MAX);
    let spare = area.height.saturating_sub(rows.saturating_add(1));
    if spare >= 4 && area.width >= 42 && host.history.len() > 1 {
        spare
    } else {
        0
    }
}

pub(crate) fn tree(buf: &mut Buffer, r: Rect, state: &SceneState, host: &Host) {
    let tasks = &host.tasks;
    let height = history_height(r, host, tasks.len());
    if height > 0 {
        cpu_panel(buf, rows(r, 0, height), host, state.telemetry_ctrl, state);
    }
    let table = rows(r, height, r.height);
    let head = if r.width >= 48 {
        "PID        CPU        RSS S COMMAND TREE"
    } else {
        "PROCESS TREE"
    };
    section(buf, table, head, "", TEAL);
    let ceiling = tasks.iter().filter_map(|t| t.cpu).fold(100., f64::max);
    let order = task_tree_order(tasks);
    for (y, (index, depth)) in order
        .into_iter()
        .take(usize::from(table.height - 1))
        .enumerate()
    {
        draw_task(
            buf,
            row(table, y as u16 + 1),
            &tasks[index],
            depth,
            ceiling,
            state.ascii,
        );
    }
}

fn branch(buf: &mut Buffer, r: Rect, depth: usize, ascii: bool) -> Rect {
    let indent = (depth as u16 * 2).min(r.width.saturating_sub(14)).min(12);
    write(
        buf,
        cols(r, indent, 2),
        if ascii { "+-" } else { "├─" },
        fg(TEAL),
    );
    cols(r, indent + 3, r.width)
}

fn draw_task(buf: &mut Buffer, r: Rect, task: &Task, depth: usize, ceiling: f64, ascii: bool) {
    let color = task_color(task);
    if r.width < 48 {
        let area = branch(buf, r, depth, ascii);
        let label = if area.width >= 24 {
            format!("{:<6} {}", task.pid, task.name)
        } else {
            task.name.clone()
        };
        let name = theme::trailing(buf, area, &pct(task.cpu), bold(color));
        theme::ellipsize(buf, name, &label, fg(TEXT));
        return;
    }
    // Indent only the command. PID, measurements and bar origins stay
    // aligned across parents and children, including multi-core loads.
    let metrics = format!(
        "{:<7} {:>6} {:>10} {} ",
        task.pid,
        pct(task.cpu),
        bytes(task.rss),
        task.state
    );
    let start = ratatui::text::Span::raw(&metrics).width() as u16;
    write(buf, r, &metrics, fg(color));
    let bar = if r.width >= 68 { r.width / 4 } else { 0 };
    let command = branch(
        buf,
        cols(r, start, r.width.saturating_sub(start + bar)),
        depth,
        ascii,
    );
    let name = if task.cmdline.is_empty() || command.width < 24 {
        &task.name
    } else {
        &task.cmdline
    };
    theme::ellipsize(buf, command, name, fg(TEXT));
    if bar > 0 {
        gauge(
            buf,
            cols(r, r.width - bar + 1, bar - 1),
            task.cpu.map(|p| p / ceiling),
            color,
            ascii,
        );
    }
}

fn task_color(task: &Task) -> Color {
    if task.cpu.is_some_and(|v| v >= 50.) {
        AMBER
    } else if task.state == 'R' {
        MINT
    } else {
        TEAL
    }
}

pub(crate) fn transfers(buf: &mut Buffer, r: Rect, state: &SceneState, host: &Host) -> bool {
    let devices = transfer_rows(host);
    if devices.is_empty() {
        return false;
    }
    let height = history_height(r, host, devices.len());
    if height > 0 {
        io_history(buf, rows(r, 0, height), host, state.telemetry_ctrl, state);
    }
    let table = rows(r, height, r.height);
    let peak = devices.iter().filter_map(|v| v.rate).fold(0., f64::max);
    let title = if r.width >= 34 {
        "CHANNEL         THROUGHPUT"
    } else {
        "THROUGHPUT"
    };
    section(buf, table, title, "", TEAL);
    for (y, entry) in devices
        .iter()
        .take(usize::from(table.height - 1))
        .enumerate()
    {
        draw_rate(buf, row(table, y as u16 + 1), entry, peak, state.ascii);
    }
    true
}

struct TransferRow {
    label: String,
    rate: Option<f64>,
}

fn transfer_rows(host: &Host) -> Vec<TransferRow> {
    let mut rows = Vec::new();
    for (devices, prefix, rx, tx) in [
        (&host.interfaces, "NET", "RX", "TX"),
        (&host.disks, "DSK", "R", "W"),
    ] {
        for device in devices.iter().flatten().take(8) {
            for (dir, rate) in [(rx, device.rate.incoming), (tx, device.rate.outgoing)] {
                rows.push(TransferRow {
                    label: format!("{prefix} {} {dir}", device.name),
                    rate,
                });
            }
        }
    }
    rows
}

fn draw_rate(buf: &mut Buffer, r: Rect, entry: &TransferRow, peak: f64, ascii: bool) {
    let ink = if peak > 0. && entry.rate == Some(peak) {
        AMBER
    } else {
        TEAL
    };
    let text = if r.width < 29 {
        small_rate(entry.rate)
    } else {
        rate(entry.rate)
    };
    let mut name = theme::trailing(buf, r, &text, bold(ink));
    if r.width >= 36 {
        name.width = name.width.min(r.width - 12);
    }
    let width = if r.width < 36 {
        name.width
    } else {
        (r.width / 4).clamp(15, 28)
    };
    theme::ellipsize(buf, cols(name, 0, width), &entry.label, fg(TEXT));
    let ratio = entry.rate.map(|v| if peak > 0. { v / peak } else { 0. });
    gauge(buf, cols(name, width + 1, name.width), ratio, ink, ascii);
}

fn task_tree_order(tasks: &[Task]) -> Vec<(usize, usize)> {
    let positions: BTreeMap<u32, usize> = tasks
        .iter()
        .enumerate()
        .map(|(index, task)| (task.pid, index))
        .collect();
    let mut children: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut roots = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        if task.ppid != task.pid && positions.contains_key(&task.ppid) {
            children.entry(task.ppid).or_default().push(index);
        } else {
            roots.push(index);
        }
    }
    sort_task_indices(&mut roots, tasks);
    for child in children.values_mut() {
        sort_task_indices(child, tasks);
    }
    let mut out = Vec::with_capacity(tasks.len());
    for index in roots {
        walk_task_tree(index, 0, tasks, &children, &mut out);
    }
    out
}

fn sort_task_indices(indices: &mut [usize], tasks: &[Task]) {
    indices.sort_by(|&a, &b| compare_tasks(&tasks[a], &tasks[b]));
}

fn compare_tasks(a: &Task, b: &Task) -> std::cmp::Ordering {
    b.cpu
        .unwrap_or(-1.0)
        .total_cmp(&a.cpu.unwrap_or(-1.0))
        .then_with(|| b.rss.cmp(&a.rss))
        .then_with(|| a.pid.cmp(&b.pid))
}

fn walk_task_tree(
    index: usize,
    depth: usize,
    tasks: &[Task],
    children: &BTreeMap<u32, Vec<usize>>,
    out: &mut Vec<(usize, usize)>,
) {
    out.push((index, depth));
    if depth >= 6 {
        return;
    }
    if let Some(child) = children.get(&tasks[index].pid) {
        for &index in child {
            walk_task_tree(index, depth + 1, tasks, children, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn throughput_meters_use_one_scale_and_keep_the_rate_visible() {
        for w in [64, 108, 164] {
            let r = Rect::new(2, 1, w, 1);
            let filled = |value| {
                let mut buf = Buffer::empty(r);
                let row = TransferRow {
                    label: "NET eth0 TX".into(),
                    rate: Some(value),
                };
                draw_rate(&mut buf, r, &row, 200., true);
                let line = buf.content.iter().map(|c| c.symbol()).collect::<String>();
                assert!(line.contains(&rate(row.rate)));
                line.matches('#').count()
            };
            assert!(filled(200.) > w as usize / 2);
            assert!(filled(200.).abs_diff(filled(100.) * 2) <= 1);
        }
    }
}
