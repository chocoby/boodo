use chrono::NaiveDateTime;
use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    text::{Line, Span},
    widgets::Paragraph,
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
    memory: Option<u64>,
    rates: Option<[f64; 2]>,
) {
    let area = frame.area();
    let mut lines = Vec::with_capacity(8);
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
    let height = area.height.min(lines.len() as u16);
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - height) / 2;
    frame.render_widget(Paragraph::new(lines), Rect::new(x, y, width, height));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use ratatui::{Terminal, backend::TestBackend};

    fn view(w: u16, h: u16) -> String {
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
}
