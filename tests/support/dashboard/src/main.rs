mod commands;
mod images;
mod journal;
mod navigation;
mod sources;
mod state;
mod theme;
mod views;
mod widgets;
use crossterm::{
    event::{self, DisableMouseCapture},
    execute,
    terminal::*,
};
use ratatui::{Terminal, TerminalOptions, Viewport, backend::CrosstermBackend};
use state::State;
use std::{
    io::{self, IsTerminal, stdout},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

struct Restore(bool);
impl Drop for Restore {
    fn drop(&mut self) {
        if !self.0 {
            let _ = execute!(stdout(), DisableMouseCapture, LeaveAlternateScreen);
        }
        let _ = execute!(stdout(), crossterm::cursor::Show);
        let _ = disable_raw_mode();
    }
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut args = args.as_slice();
    if let Some(cmd) = args.first() {
        if cmd == "task" {
            return commands::publish(&args[1..]);
        }
        if cmd == "dashboard" {
            args = &args[1..]
        }
    }
    let mut name = None;
    let mut compact = false;
    let mut inline = false;
    let mut tab = 0;
    while !args.is_empty() {
        match args {
            [flag, n, rest @ ..] if flag == "--run" && journal::id(n) => {
                let suffix = n.strip_prefix("m05-suite-").unwrap_or(n);
                let key = journal::discover()
                    .into_iter()
                    .find(|k| k.rsplit('-').next() == Some(suffix))
                    .ok_or_else(|| io::Error::other("campanha indisponível"))?;
                if !journal::safe(
                    &std::path::Path::new(journal::ROOT)
                        .join(&key)
                        .join("events.jsonl"),
                ) {
                    return Err(io::Error::other("campanha indisponível"));
                }
                name = Some(key);
                args = rest
            }
            [flag, n, rest @ ..] if flag == "--tab" => {
                tab = views::TABS
                    .iter()
                    .position(|t| t.eq_ignore_ascii_case(n))
                    .ok_or_else(|| io::Error::other("aba inválida"))?;
                args = rest
            }
            [flag, rest @ ..] if flag == "--compact" => {
                compact = true;
                args = rest
            }
            [flag, rest @ ..] if flag == "--inline" => {
                inline = true;
                args = rest
            }
            _ => {
                return Err(io::Error::other(
                    "dashboard [--inline] [--compact] [--run id] [--tab Tests]",
                ));
            }
        }
    }
    let mut s = State::new(name);
    s.inline = inline;
    s.compact = compact;
    s.select(tab);
    if !stdout().is_terminal()
        || !io::stdin().is_terminal()
        || std::env::var("TERM").is_ok_and(|v| v == "dumb")
    {
        println!("Aether {} {} {}", s.meta, s.run.name, s.run.status());
        for row in s.rows() {
            println!("{}  {}  {}", row.title, row.state, row.file.display());
        }
        return Ok(());
    }
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGHUP,
    ] {
        signal_hook::flag::register(sig, stop.clone())?;
    }
    enable_raw_mode()?;
    let _restore = Restore(inline);
    if !inline {
        // Capture buttons and wheel only. Mouse movement must not wake the renderer.
        execute!(
            stdout(),
            EnterAlternateScreen,
            crossterm::style::Print("\x1b[?1000h\x1b[?1006h")
        )?;
    }
    let mut terminal = Terminal::with_options(
        CrosstermBackend::new(stdout()),
        TerminalOptions {
            viewport: if inline {
                Viewport::Inline(17)
            } else {
                Viewport::Fullscreen
            },
        },
    )?;
    let mut system = sysinfo::System::new();
    let mut last = None;
    let mut next = Instant::now();
    let mut dirty = true;
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= next {
            dirty |= s.refresh();
            if last.is_none_or(|t: Instant| {
                t.elapsed().as_secs() >= if s.run.exit.is_some() { 15 } else { 5 }
            }) {
                system.refresh_cpu_usage();
                system.refresh_memory();
                let disk = sysinfo::Disks::new_with_refreshed_list();
                let free = disk
                    .iter()
                    .find(|d| d.mount_point() == std::path::Path::new("/"))
                    .map(|d| format!("{:.1} GiB livres", d.available_space() as f64 / 1073741824.))
                    .unwrap_or_else(|| "—".into());
                let cpu = if last.is_some() {
                    format!("{:.1}%", system.global_cpu_usage())
                } else {
                    "—".into()
                };
                s.host = format!(
                    "Host · CPU {cpu} · GPU —\nRAM {:.1} GiB · {free}",
                    system.used_memory() as f64 / 1073741824.
                );
                last = Some(Instant::now());
                dirty = true;
            }
            next = Instant::now()
                + Duration::from_millis(if s.run.exit.is_some() { 1000 } else { 350 });
        }
        if dirty {
            terminal.draw(|f| views::draw(f, &mut s))?;
            dirty = false
        }
        if event::poll(next.saturating_duration_since(Instant::now()))? {
            if !navigation::handle(&mut s, event::read()?) {
                break;
            }
            dirty = true;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests;
