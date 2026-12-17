// rustc --edition 2024 --test -O tasks/evidencias/141/catalog.rs -o target/catalog29
#[path = "../../../tests/differential/hwui_catalog.rs"]
mod catalog;

#[test]
fn paired_lookup() {
    use std::{hint::black_box, time::Instant};
    let expected = catalog::baseline();
    assert_eq!(expected, catalog::selected().unwrap());
    for pair in 0..20 {
        for indexed in [pair % 2 == 0, pair % 2 != 0] {
            let start = Instant::now();
            let rows = if indexed {
                catalog::selected().unwrap()
            } else {
                catalog::baseline()
            };
            let ns = start.elapsed().as_nanos();
            assert_eq!(black_box(rows), expected);
            println!("{{\"pair\":{pair},\"indexed\":{indexed},\"ns\":{ns}}}");
        }
    }
}
