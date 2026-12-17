use std::{io, path::Path};
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_none() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for arg in args {
        for row in aether_dashboard::report(Path::new(&arg))? {
            println!("{row}");
        }
    }
    Ok(())
}
