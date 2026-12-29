//! Only the CLI owns framing and stdout errors. Inventory defines both formats.
use super::Inventory;
use std::io::{self, Write};

pub(super) fn emit(found: Inventory, json: bool, output: &mut impl Write) -> io::Result<()> {
    let text = if json {
        found.to_json() + "\n"
    } else {
        found.to_text()
    };
    output.write_all(text.as_bytes())
}
