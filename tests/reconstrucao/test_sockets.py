"""AET-243. Check the socket module boundary without booting a guest."""

import re
import unittest
from pathlib import Path

SOCKETS = Path(__file__).resolve().parents[2] / "src/subsystems/linux/sockets"


class SocketArchitecture(unittest.TestCase):
    def test_socket_roles_and_imports(self):
        # Check free functions only. Socket methods keep their own state and locks.
        for directory, roles in [
            (SOCKETS, {
                "endpoints": "pair create connect bind shutdown listen accept get_own_name get_peer_name",
                "options": "get_option set_option",
            }),
            (SOCKETS / "inet", {
                "messages": "buffer message",
                "options": "get_option set_option",
            }),
        ]:
            with self.subTest(module=directory.name):
                self.assertFalse(directory.with_suffix(".rs").exists(), "ambiguous module layout")
                sources = {
                    path.stem: path.read_text().split("#[cfg(test)]\nmod ", 1)[0]
                    for path in directory.glob("*.rs")
                    if path.stem in roles or path.stem == "mod"
                }
                facade = sources["mod"]
                for role, functions in roles.items():
                    for name in functions.split():
                        signature = rf"(?m)^(?:pub\([^)]+\) )?fn {name}\("
                        owners = [
                            stem for stem, code in sources.items()
                            for _ in re.finditer(signature, code)
                        ]
                        self.assertEqual(owners, [role], name)
                        exports = re.findall(
                            rf"(?m)^pub\([^)]+\) use {role}::([^;]+);", facade
                        )
                        self.assertIn(name, re.findall(r"\w+", " ".join(exports)))
                    self.assertIn(f"mod {role};", facade)
                    self.assertNotIn("::*", sources[role])
                    if role != "endpoints":
                        self.assertNotIn("android::netd", sources[role])


if __name__ == "__main__":
    unittest.main()
