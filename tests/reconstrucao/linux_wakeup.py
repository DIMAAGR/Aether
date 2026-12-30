"""Count fresh allocations in the EventHub registration name only."""
import unittest

from .allocations import FRESH_COUNTER
from .selecao import ROOT, pilot


class LinuxWakeup(unittest.TestCase):
    def test_one_buffer_per_registration(self):
        source = (ROOT / "src/subsystems/linux/eventhub_wake.rs").read_text()
        prefix = source[source.index("const NAME_PREFIX"):source.index("static NEXT_NAME")]
        start = source.index("\n", source.index("let number = NEXT_NAME"))
        naming = source[start:source.index("let active = fd_events", start)]
        pilot(FRESH_COUNTER + prefix + """
fn name(number: u64) -> std::io::Result<Vec<u8>> {
""" + naming + """
    Ok(name)
}
fn main() {
    for number in [1, 10, u64::MAX] {
        let expected = format!("aether:epoll-wakeup:{number}");
        let before = FRESH.load(Relaxed);
        let actual = name(number).unwrap();
        let count = FRESH.load(Relaxed) - before;
        assert_eq!(actual, expected.as_bytes());
        assert_eq!(count, 1);
    }
}
""")
