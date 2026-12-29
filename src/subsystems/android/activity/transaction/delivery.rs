use super::*;

/// The request body of `scheduleTransaction` and its object offsets.
pub(crate) fn schedule(items: &[Item]) -> (Vec<u8>, Vec<u64>) {
    let mut writer = Writer::default();
    let mut offsets = Vec::new();
    writer
        .interface(super::bind::DESCRIPTOR)
        .i32(1)
        .i32(1)
        .i32(items.len() as i32);
    for item in items {
        item.write(&mut writer, &mut offsets);
    }
    (writer.bytes, offsets)
}
