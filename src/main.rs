mod metrics;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod network;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod network;
mod ui;

use chrono::{Local, NaiveTime, Timelike};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{execute, terminal::SetTitle};
use std::{
    io::{self, IsTerminal},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const USAGE: &str = concat!(
    "Usage: ",
    env!("CARGO_BIN_NAME"),
    " [--update-terminal-title] [--version]"
);

fn main() -> io::Result<()> {
    let mut title = None;
    for arg in std::env::args_os().skip(1) {
        if arg == "--update-terminal-title" {
            title = Some(Title::default());
        } else if arg == "--version" {
            let version = option_env!("BOODO_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
            println!("{} {version}", env!("CARGO_BIN_NAME"));
            return Ok(());
        } else if arg == "-h" || arg == "--help" {
            println!(
                "{USAGE}\n\n  --update-terminal-title  Show local time and 1-minute load in the terminal title (22:10 1.23)\n  --version                Print the version and exit"
            );
            return Ok(());
        } else {
            eprintln!("Unknown option: {}\n{USAGE}", arg.to_string_lossy());
            std::process::exit(2);
        }
    }

    if !io::stdout().is_terminal() {
        return Err(io::Error::other("boodo requires a terminal on stdout"));
    }

    let terminate = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&terminate))?;
    let result = ratatui::try_init().and_then(|terminal| run(terminal, title.as_mut(), &terminate));
    if title.is_some_and(|t| !t.last.is_empty()) {
        let _ = execute!(io::stdout(), SetTitle(""));
    }
    ratatui::restore();
    result
}

#[derive(Default)]
struct Title {
    last: String,
}

impl Title {
    fn update(
        &mut self,
        out: &mut impl io::Write,
        time: NaiveTime,
        load: Option<f64>,
    ) -> io::Result<()> {
        let value = format!("{} {}", time.format("%H:%M"), ui::format_load(load));
        if value != self.last {
            execute!(out, SetTitle(&value))?;
            self.last = value;
        }
        Ok(())
    }
}

fn run(
    mut terminal: ratatui::DefaultTerminal,
    mut title: Option<&mut Title>,
    terminate: &AtomicBool,
) -> io::Result<()> {
    let hostname = metrics::hostname();
    let mut meter = metrics::Meter::default();
    let mut load_history = metrics::History::default();
    let mut load = None;
    let mut mem = None;
    let mut ticks = 0;
    while !terminate.load(Ordering::Relaxed) {
        let now = Local::now();
        let deadline =
            Instant::now() + Duration::from_nanos(1_000_000_000 - u64::from(now.nanosecond()));
        if ticks == 0 {
            load = metrics::load();
            load_history.push(load);
            mem = metrics::memory();
        }
        if let Some(title) = &mut title {
            title.update(&mut io::stdout(), now.time(), load)?;
        }
        ticks = (ticks + 1) % 5;
        let rates = meter.update(network::sample(), Instant::now());
        loop {
            terminal.draw(|f| {
                ui::render(
                    f,
                    &hostname,
                    now.naive_local(),
                    load,
                    load_history.as_slice(),
                    mem,
                    rates,
                )
            })?;
            while Instant::now() < deadline
                && event::poll(deadline.saturating_duration_since(Instant::now()))?
            {
                match event::read()? {
                    Event::Resize(..) => break,
                    Event::Key(k)
                        if k.kind != KeyEventKind::Release
                            && (k.code == KeyCode::Char('q')
                                || (k.code == KeyCode::Char('c')
                                    && k.modifiers.contains(KeyModifiers::CONTROL))) =>
                    {
                        return Ok(());
                    }
                    _ => {}
                }
            }
            if Instant::now() >= deadline {
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_only_changes_with_visible_values() {
        let mut title = Title::default();
        let mut output = Vec::new();
        let time = |m, s| NaiveTime::from_hms_opt(22, m, s).unwrap();
        title.update(&mut output, time(10, 0), Some(1.23)).unwrap();
        title.update(&mut output, time(10, 5), Some(1.231)).unwrap();
        assert_eq!(output, b"\x1b]0;22:10 1.23\x07");
        output.clear();
        title.update(&mut output, time(10, 10), Some(1.24)).unwrap();
        title.update(&mut output, time(11, 0), Some(1.24)).unwrap();
        title.update(&mut output, time(11, 5), None).unwrap();
        assert_eq!(
            output,
            b"\x1b]0;22:10 1.24\x07\x1b]0;22:11 1.24\x07\x1b]0;22:11 --\x07"
        );
    }
}
