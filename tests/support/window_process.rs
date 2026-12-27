//! The window as a program of its own, to compare with the mode of `aether`
//! (AET-211, F2). Its first argument is the mode, as there.
fn main() -> std::process::ExitCode {
    aether::run_window(std::env::args_os().skip(2))
}
