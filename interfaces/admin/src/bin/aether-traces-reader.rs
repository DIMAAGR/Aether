//! Local read-only helper. Keep the payload off command lines and disk.
fn main() -> std::process::ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next() else {
        return 2.into();
    };
    if args.next().is_some() {
        return 2.into();
    }
    match aether_admin::traces::read(std::path::Path::new(&path)) {
        Ok(data) => {
            if serde_json::to_writer(std::io::stdout().lock(), &data).is_ok() {
                0.into()
            } else {
                3.into()
            }
        }
        Err(error) => match error.kind() {
            std::io::ErrorKind::FileTooLarge => 4.into(),
            std::io::ErrorKind::Interrupted => 5.into(),
            std::io::ErrorKind::InvalidData => 6.into(),
            _ => 7.into(),
        },
    }
}
