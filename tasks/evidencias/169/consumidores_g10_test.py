"""Local parser controls; no APK execution or new dump needed."""
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from consumidores_g10 import scan, scan_logs, summary

CLIP = ('fachada', 'clipboard')
POWER = ('fachada', 'power')
CLIP_MANAGER = 'Landroid/content/ClipboardManager;'
POWER_MANAGER = 'Landroid/os/PowerManager;'
MATCHES = {CLIP_MANAGER: {CLIP}, POWER_MANAGER: {POWER}}
NAMES = {'clipboard': {CLIP}, 'power': {POWER}}
MANAGERS = MATCHES


def header(apk='app.apk', dex='classes.dex'):
    return f"Opened '{apk}:{dex}', DEX version '038'\n"


def method(name='x.y:()V'):
    return f'0000:          |[000000] {name}\n'


def instruction(pc, body, offset='001a'):
    return f'{offset}: 6e10 0024 0001  |{pc:04x}: {body}\n'


class Consumers(unittest.TestCase):
    def inspect(self, lines):
        sites, discoveries, seen = {}, {}, set()
        scan(lines, 'evidence', MATCHES, NAMES, MANAGERS, sites, discoveries, seen)
        return sites, discoveries, seen

    def test_direct_invokes_nested_distinct_signature_and_dex(self):
        body = [header(), method(),
                instruction(0, f'invoke-virtual {{v1}}, {CLIP_MANAGER}.getPrimaryClip:()Landroid/content/ClipData; // method@0012'),
                instruction(3, f'invoke-virtual {{v1}}, {CLIP_MANAGER}.getPrimaryClip:()Landroid/content/ClipData; // method@0012'),
                instruction(6, 'invoke-virtual {v1}, Lother/ClipboardManager;.getPrimaryClip:()V // method@0013'),
                header('app.apk', 'classes2.dex'), method('other.m:()V'),
                instruction(0, 'invoke-virtual {v1, v2}, Landroid/os/PowerManager$WakeLock;.acquire:(J)V // method@0014')]
        sites, _, seen = self.inspect(body)
        self.assertEqual(len(seen), 2)
        self.assertEqual(len(sites), 2)
        clip = (*CLIP, 'app.apk', CLIP_MANAGER, 'getPrimaryClip:()Landroid/content/ClipData;')
        self.assertEqual(sites[clip], (2, ('classes.dex', 'x.y:()V', '001a', '0000', 'evidence', 3)))
        power = (*POWER, 'app.apk', 'Landroid/os/PowerManager$WakeLock;', 'acquire:(J)V')
        self.assertEqual(sites[power][1][:2], ('classes2.dex', 'other.m:()V'))

    def test_discovery_requires_same_register_and_adjacent_instruction(self):
        name_call = 'invoke-virtual {v2, v0}, Landroid/content/Context;.getSystemService:(Ljava/lang/String;)Ljava/lang/Object; // method@0003'
        class_call = 'invoke-virtual/range {v1 .. v2}, Landroid/content/Context;.getSystemService:(Ljava/lang/Class;)Ljava/lang/Object; // method@0004'
        body = [header(), method(),
                instruction(0, 'const-string v0, "clipboard" // string@0001'), instruction(2, name_call),
                instruction(5, 'const-string v1, "clipboard" // string@0001'), instruction(7, name_call),
                instruction(10, 'const-string v0, "clipboard" // string@0001'), instruction(12, 'move-object v0, v1'), instruction(13, name_call),
                instruction(16, 'const-class v2, Landroid/os/PowerManager; // type@0002'), instruction(18, class_call),
                instruction(21, 'const-string/jumbo v0, "clipboard" // string@0001'), instruction(24, name_call),
                instruction(27, 'const-string v0, "power" // string@0001'), method('unrelated.m:()V'), instruction(29, name_call),
                instruction(32, 'const-string v0, "clipboard" // string@0001'), instruction(35, name_call)]
        _, found, _ = self.inspect(body)
        key = (*CLIP, 'app.apk', 'nome', 'clipboard', 'Landroid/content/Context;')
        power = (*POWER, 'app.apk', 'classe', POWER_MANAGER, 'Landroid/content/Context;')
        self.assertEqual(set(found), {key, power})
        self.assertEqual(found[key][0], 2)
        self.assertEqual(found[power][0], 1)

    def test_missing_method_and_duplicate_dex_refused(self):
        with self.assertRaisesRegex(ValueError, 'unbound invoke'):
            self.inspect([header(), instruction(0, f'invoke-virtual {{v0}}, {CLIP_MANAGER}.getPrimaryClip:()V // method@0000')])
        with self.assertRaisesRegex(ValueError, 'unbound invoke'):
            self.inspect([header(), method(), 'Class #1\n', instruction(0, f'invoke-virtual {{v0}}, {CLIP_MANAGER}.getPrimaryClip:()V // method@0000')])
        with self.assertRaisesRegex(ValueError, 'ambiguous DEX'):
            self.inspect([header(), header()])

    def test_raw_exit_and_cohort(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / 'stdout.log'
            path.write_text(header())
            status = Path(folder) / 'exit.txt'
            status.write_text('1\n')
            with self.assertRaisesRegex(ValueError, 'incomplete dexdump'):
                scan_logs([path], MATCHES, NAMES, MANAGERS, ['app.apk'])
            status.write_text('0\n')
            with self.assertRaisesRegex(ValueError, 'unexpected or missing APKs'):
                scan_logs([path], MATCHES, NAMES, MANAGERS, ['app.apk', 'second.apk'])
            with self.assertRaisesRegex(ValueError, 'missing DEX entries'):
                scan_logs([path], MATCHES, NAMES, MANAGERS, ['app.apk'], {'app.apk': 2})
            self.assertEqual(scan_logs([path], MATCHES, NAMES, MANAGERS, ['app.apk'], {'app.apk': 1})[2], {('app.apk', 'classes.dex')})

    def test_publication_counts_remain_by_alias(self):
        owner = ('responsabilidade', 'owner')
        coverage = {owner: {CLIP_MANAGER}, CLIP: set()}
        offer = {'component': 'owner', 'sessoes_oferta': '6', 'sessoes_app': '0', 'sessoes_outros': '1'}
        rows = list(summary(coverage, {}, {}, [dict(offer, binder='a'), dict(offer, binder='b')]))
        self.assertEqual(rows[0][-1], 'sem_classe_a6')
        self.assertEqual(rows[1][-2], 'a=6/0/1;b=6/0/1')
        self.assertEqual(rows[1][-1], 'sem_invoke_direto')


if __name__ == '__main__':
    unittest.main()
