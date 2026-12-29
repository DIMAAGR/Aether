"""AET-250. One selection of idle components for both pressure levels, with the same outcome."""
import unittest

from .zephyr_session import Z, run


class ZephyrPressure(unittest.TestCase):
    def test_selection(self):
        source = (Z / "lifecycle.rs").read_text().split("#[cfg(test)]")[0]
        table = source[source.index("impl ComponentTable"):]
        self.assertEqual(table.count(".suspend()"), 1, "one place suspends")
        run(r'''
fn main() {
    use GraphicsComponent as C;
    use LifecycleState as S;
    let paths: [&[S]; 5] = [&[], &[S::Initializing], &[S::Initializing, S::Active],
        &[S::Initializing, S::Active, S::Idle], &[S::Initializing, S::Active, S::Idle, S::Suspended]];
    for pressure in [MemoryPressure::Normal, MemoryPressure::Warning, MemoryPressure::Critical] {
        for mixed in 0..5 {
            let mut table = ComponentTable::new();
            for (i, c) in C::ALL.into_iter().enumerate() {
                for &s in paths[(i + mixed) % 5] { table.transition(c, s).unwrap(); }
            }
            let before = table;
            let action = table.apply_pressure(pressure);
            let mut suspended = 0;
            for c in C::ALL {
                let eligible = match pressure {
                    MemoryPressure::Normal => false,
                    MemoryPressure::Warning =>
                        matches!(c, C::ShaderCache | C::BufferPool | C::VideoDecoder | C::Diagnostics),
                    MemoryPressure::Critical => c != C::Presenter,
                } && before.state(c) == S::Idle;
                suspended += usize::from(eligible);
                assert_eq!(table.state(c), if eligible { S::Suspended } else { before.state(c) });
            }
            assert_eq!(action, match pressure {
                MemoryPressure::Normal => PressureAction::Keep,
                MemoryPressure::Warning => PressureAction::TrimIdle { suspended },
                MemoryPressure::Critical => PressureAction::SuspendOptional { suspended },
            });
        }
    }
}
''')
