mod counter;
mod details;
mod images;
mod navigation;
mod palette;
mod rows;
mod sources;
mod state;
mod theme;
mod views;
mod wake;
mod widgets;
use aether_admin::{actions as commands, journal, release};
use aether_admin::{format, watch::Watch};
use crossterm::{
    event::{self, DisableMouseCapture},
    execute,
    terminal::*,
};
use ratatui::{Terminal, TerminalOptions, Viewport, backend::CrosstermBackend};
use state::State;
use std::{
    io::{self, IsTerminal, stdout},
    os::fd::AsRawFd,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

fn host(system: &mut sysinfo::System, again: bool) -> String {
    system.refresh_cpu_usage();
    system.refresh_memory();
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let free = disks
        .iter()
        .find(|d| d.mount_point() == std::path::Path::new("/"))
        .map_or("—".into(), |d| format::bytes(d.available_space()));
    // The first reading has no interval to average.
    let cpu = if again {
        format!("{:.0}%", system.global_cpu_usage())
    } else {
        "—".into()
    };
    format!(
        "CPU do host  {cpu}\nMemória em uso  {} de {}\nDisco livre  {free}",
        format::bytes(system.used_memory()),
        format::bytes(system.total_memory())
    )
}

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
// On Darwin the event reader can keep retrying EOF inside poll after
// the terminal disappears. Watch hangup independently, never read input
// here. This process is only the UI, not the owner of a test run.
#[cfg(target_os = "macos")]
fn watch_terminal() -> io::Result<()> {
    use std::os::fd::{AsFd, AsRawFd};
    let terminal = io::stdin().as_fd().try_clone_to_owned()?;
    std::thread::Builder::new()
        .name("terminal-hangup".into())
        .spawn(move || {
            let mut fd = libc::pollfd {
                fd: terminal.as_raw_fd(),
                events: libc::POLLHUP,
                revents: 0,
            };
            loop {
                // SAFETY: the dedicated descriptor and writable single record
                // stay live across poll. No callback or pointer is retained.
                let result = unsafe { libc::poll(&mut fd, 1, 1000) };
                if result < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                // Darwin may revoke the tty without waking an existing
                // poll. Bound the wait even if crossterm is spinning on EOF.
                // Probe our own descriptor without taking stdin's read lock.
                if fd.revents & (libc::POLLHUP | libc::POLLNVAL) != 0 || !terminal.is_terminal() {
                    std::process::exit(0);
                }
                if result != 0 {
                    break;
                }
            }
        })?;
    Ok(())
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
    if matches!(args, [flag] if flag == "--version" || flag == "-V") {
        println!(
            "aether-dashboard {}",
            release::label(env!("CARGO_PKG_VERSION"))
        );
        return Ok(());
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
                    .find(|k| {
                        k.rsplit('-').next() == Some(suffix) || k.rsplit('/').next() == Some(n)
                    })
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
    s.acquire();
    if !stdout().is_terminal()
        || !io::stdin().is_terminal()
        || std::env::var("TERM").is_ok_and(|v| v == "dumb")
    {
        println!("Aether {} {} {}", s.meta, s.run.name, s.run.status());
        for row in s.rows() {
            println!("{}  {}  {}", row.title, row.state, row.file.display());
            if tab == 3 {
                println!("{}", row.detail);
            }
        }
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    watch_terminal()?;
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
    let mut wake = wake::Wake::new()?;
    let mut files = None::<Watch>;
    let mut system = sysinfo::System::new();
    let mut sampled = None;
    s.acquire();
    let mut last = Instant::now();
    let mut dirty = true;
    while !stop.load(Ordering::Relaxed) {
        let pause = if s.warming() { 1 } else { 5 };
        if s.tab == state::OVERVIEW
            && sampled.is_none_or(|t: Instant| {
                t.elapsed()
                    >= s.period()
                        .unwrap_or_default()
                        .max(Duration::from_secs(pause))
            })
        {
            s.host = host(&mut system, sampled.is_some());
            sampled = Some(Instant::now());
            dirty = true;
        }
        if dirty {
            terminal.draw(|f| views::draw(f, &mut s))?;
            dirty = false
        }
        // Selecting a row or a tab changes the files that matter.
        let paths = s.watched();
        if files.as_ref().is_none_or(|w| !w.covers(&paths)) {
            files = Some(Watch::new(&paths, wake.notifier()?)?);
            // A change between the last read and the new watch is not lost.
            dirty |= s.refresh();
            last = Instant::now();
            if dirty {
                continue;
            }
        }
        let period = s.period();
        wake.wait(io::stdin().as_raw_fd(), period.map(|p| last + p))?;
        dirty |= s.reap();
        if wake.changed() {
            dirty |= s.refresh();
            last = Instant::now();
        } else if period.is_some_and(|p| last.elapsed() >= p) {
            dirty |= s.beat();
            last = Instant::now();
        }
        while event::poll(Duration::ZERO)? {
            if !navigation::handle(&mut s, event::read()?) {
                return Ok(());
            }
            dirty = true;
        }
        dirty |= s.acquire();
    }
    Ok(())
}
#[cfg(test)]
mod tests;
