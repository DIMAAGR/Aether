//! Print only validated, generation-local process observations.
use std::{io, path::Path};
fn main() -> io::Result<()> {
    let mut count = 0;
    for arg in std::env::args_os().skip(1) {
        let path = Path::new(&arg);
        let id = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.rsplit('-').next())
            .filter(|id| id.len() == 10 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(io::ErrorKind::InvalidInput)?;
        for case in ["v6-public", "v6-temporary"] {
            let sample = aether_dashboard::sample(path, case)?;
            let rows = sample["workers"]
                .as_array()
                .ok_or(io::ErrorKind::InvalidData)?;
            for row in rows {
                println!(
                    "{}",
                    serde_json::json!({"batch":id,"case":case,"worker":row})
                );
            }
            count += 1;
        }
    }
    if count == 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}
