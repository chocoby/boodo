use chrono::NaiveDateTime;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Stylize},
    text::{Line, Span},
    widgets::{Paragraph, Sparkline},
};

fn rate(mut value: f64) -> String {
    let mut unit = "B/s";
    for next in ["kB/s", "MB/s", "GB/s"] {
        if value.round() < 1000. {
            break;
        }
        value /= 1000.;
        unit = next;
    }
    if value < 9.95 && unit != "B/s" {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

pub fn format_load(load: Option<f64>) -> String {
    load.map_or_else(|| "--".into(), |v| format!("{v:.2}"))
}

pub fn format_memory(bytes: Option<u64>) -> String {
    let Some(mut value) = bytes.map(|b| b as f64) else {
        return "--".into();
    };
    let mut unit = "B";
    for next in ["kB", "MB", "GB", "TB"] {
        if value.round() < 1000. {
            break;
        }
        value /= 1000.;
        unit = next;
    }
    if value < 9.95 && unit != "B" {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

pub fn render(
    frame: &mut Frame,
    hostname: &str,
    now: NaiveDateTime,
    load: Option<f64>,
    load_history: &[Option<u64>],
    memory: Option<u64>,
    rates: Option<[f64; 2]>,
) {
    let area = frame.area();
    let mut lines = Vec::with_capacity(9);
    if area.height >= 5 {
        lines.push(Line::from(now.format("%Y-%m-%d").to_string()));
    }
    lines.push(Line::from(
        now.format("%H:%M:%S").to_string().light_cyan().bold(),
    ));
    if area.height >= 7 {
        lines.push(Line::from("---".dark_gray()));
    }
    let load = format_load(load);
    lines.push(Line::from(load.light_cyan().bold()));
    let load_row = lines.len() - 1;
    lines.push(Line::from(format_memory(memory).light_cyan().bold()));

    let mut width = 10;
    if area.height >= 6 {
        let host = Line::from(hostname);
        width = width.max(host.width() as u16);
        lines.push(host);
    }

    for (index, arrow) in ["↓", "↑"].into_iter().enumerate() {
        let value = rates.map_or_else(|| "--".into(), |r| rate(r[index]));
        lines.push(Line::from(vec![
            arrow.light_cyan(),
            Span::raw(format!(" {value}")),
        ]));
    }

    let width = area.width.min(width);
    // Only the last `width` samples are visible, so select the window
    // before scaling: older spikes must not affect the bar heights.
    let start = load_history.len().saturating_sub(usize::from(width));
    let visible = &load_history[start..];
    let show_sparkline = area.height >= 9 && visible.iter().filter(|v| v.is_some()).count() >= 2;
    if show_sparkline {
        lines.insert(load_row + 1, Line::from(""));
    }

    let height = area.height.min(lines.len() as u16);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    frame.render_widget(Paragraph::new(lines), Rect::new(x, y, width, height));
    if show_sparkline {
        let sparkline = Sparkline::default()
            .data(visible)
            .light_cyan()
            .absent_value_symbol("·")
            .absent_value_style(Color::DarkGray);
        frame.render_widget(sparkline, Rect::new(x, y + (load_row + 1) as u16, width, 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use ratatui::{Terminal, backend::TestBackend};

    fn view(w: u16, h: u16) -> String {
        view_with_history(w, h, &[])
    }

    fn view_with_history(w: u16, h: u16, load_history: &[Option<u64>]) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let now = NaiveDate::from_ymd_opt(2026, 12, 17)
            .unwrap()
            .and_hms_opt(22, 0, 39)
            .unwrap();
        term.draw(|f| {
            render(
                f,
                "dummy.local",
                now,
                Some(1.23),
                load_history,
                Some(10_000_000_000),
                Some([8_200., 1_000.]),
            )
        })
        .unwrap();
        term.backend()
            .buffer()
            .content
            .chunks(w.into())
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn decimal_units() {
        assert_eq!(rate(999.), "999 B/s");
        assert_eq!(rate(999_999.), "1.0 MB/s");
        assert_eq!(rate(1000.), "1.0 kB/s");
        assert_eq!(rate(1_200_000.), "1.2 MB/s");
        assert_eq!(rate(1e9), "1.0 GB/s");
    }

    #[test]
    fn memory_units() {
        assert_eq!(format_memory(None), "--");
        assert_eq!(format_memory(Some(999)), "999 B");
        assert_eq!(format_memory(Some(1_000)), "1.0 kB");
        assert_eq!(format_memory(Some(10_000_000_000)), "10 GB");
        assert_eq!(format_memory(Some(1_000_000_000_000)), "1.0 TB");
    }

    #[test]
    fn vertical_layout() {
        let expected = [
            "2026-12-17",
            "22:00:39",
            "---",
            "1.23",
            "10 GB",
            "dummy.local",
            "↓ 8.2 kB/s",
            "↑ 1.0 kB/s",
        ];
        for (w, h) in [(11, 8), (64, 18)] {
            let screen = view(w, h);
            let rows: Vec<_> = screen.lines().map(str::trim_end).collect();
            let top = usize::from((h - 8) / 2);
            let indent = " ".repeat(usize::from((w - 11) / 2));
            for (i, text) in expected.iter().enumerate() {
                assert_eq!(rows[top + i], format!("{indent}{text}"));
            }
        }
    }

    #[test]
    fn short_panes_keep_time_and_drop_separator_first() {
        let rows = |h| {
            view(10, h)
                .lines()
                .map(|r| r.trim().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(7),
            [
                "2026-12-17",
                "22:00:39",
                "---",
                "1.23",
                "10 GB",
                "dummy.loca",
                "↓ 8.2 kB/s"
            ]
        );
        assert_eq!(
            rows(6),
            [
                "2026-12-17",
                "22:00:39",
                "1.23",
                "10 GB",
                "dummy.loca",
                "↓ 8.2 kB/s"
            ]
        );
        assert_eq!(
            rows(5),
            ["2026-12-17", "22:00:39", "1.23", "10 GB", "↓ 8.2 kB/s"]
        );
        assert_eq!(rows(4), ["22:00:39", "1.23", "10 GB", "↓ 8.2 kB/s"]);
        assert_eq!(rows(1), ["22:00:39"]);
    }

    fn sparkline_row(w: u16, h: u16, load_history: &[Option<u64>]) -> Option<String> {
        let screen = view_with_history(w, h, load_history);
        let rows: Vec<_> = screen.lines().map(str::trim_end).collect();
        rows.get(4).map(|r| r.trim_start().to_string())
    }

    #[test]
    fn sparkline_appears_under_load_at_height_9() {
        let history = [Some(0), Some(100), Some(200), Some(123)];
        let screen = view_with_history(11, 9, &history);
        let rows: Vec<_> = screen.lines().map(str::trim_end).collect();
        assert_eq!(rows[3].trim(), "1.23");
        assert_eq!(rows[4].trim(), "▄█▄");
        assert_eq!(rows[5].trim(), "10 GB");
        assert_eq!(rows[8].trim(), "↑ 1.0 kB/s");
    }

    #[test]
    fn sparkline_hidden_below_height_9_and_with_few_valid_samples() {
        let history = [Some(0), Some(100), Some(200), Some(123)];
        assert_eq!(sparkline_row(11, 8, &history), Some("10 GB".to_string()));
        assert_eq!(
            sparkline_row(11, 9, &[Some(123), None]),
            Some("10 GB".to_string())
        );
        assert_eq!(
            sparkline_row(11, 9, &[Some(123)]),
            Some("10 GB".to_string())
        );
    }

    #[test]
    fn sparkline_visibility_uses_visible_window_only() {
        // Width 1 can never show two samples.
        assert_eq!(
            sparkline_row(1, 9, &[Some(100), Some(200)]),
            Some("1".to_string())
        );
        // Valid samples outside the visible window do not count.
        assert_eq!(
            sparkline_row(2, 9, &[Some(100), None, Some(200)]),
            Some("10".to_string())
        );
        assert_eq!(
            sparkline_row(2, 9, &[None, Some(100), Some(200)]),
            Some("▄█".to_string())
        );
        assert_eq!(
            sparkline_row(3, 9, &[None, None, None]),
            Some("10".to_string())
        );
    }

    #[test]
    fn sparkline_block_is_centered_in_tall_pane() {
        let history = [Some(0), Some(100), Some(200), Some(123)];
        let screen = view_with_history(64, 18, &history);
        let rows: Vec<_> = screen.lines().map(str::trim_end).collect();
        let indent = " ".repeat(26);
        assert_eq!(rows[7], format!("{indent}1.23"));
        assert_eq!(rows[8], format!("{indent} ▄█▄"));
        assert_eq!(rows[12], format!("{indent}↑ 1.0 kB/s"));
    }

    #[test]
    fn all_zero_history_reserves_blank_sparkline_row() {
        let screen = view_with_history(11, 9, &[Some(0), Some(0)]);
        let rows: Vec<_> = screen.lines().map(str::trim_end).collect();
        assert_eq!(rows[4], "");
        assert_eq!(rows[5].trim(), "10 GB");
    }

    #[test]
    fn sparkline_shows_missing_marker_for_none() {
        let history = [Some(100), Some(200), None];
        assert_eq!(sparkline_row(11, 9, &history), Some("▄█·".to_string()));
    }

    #[test]
    fn sparkline_keeps_newest_samples_and_scales_by_visible_window() {
        let mut history = vec![Some(10_000)];
        history.extend((1..=12).map(|i| Some(i * 100)));
        // Width 10 shows only the last 10 samples (300..=1200); the old
        // spike must not flatten them.
        assert_eq!(
            sparkline_row(10, 9, &history),
            Some("▂▂▃▄▄▅▆▆▇█".to_string())
        );
    }
}
