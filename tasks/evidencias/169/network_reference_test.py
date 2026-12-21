"""Offline dynamic symbol table controls for the reference inventory."""
import contextlib
import io
import unittest

from network_reference import candidate_inventory, dynamic_symbols

TABLE = """Symbol table '.dynsym' contains 8 entries:
   Num: Value Size Type Bind Vis Ndx Name
   0: 0000 0 NOTYPE LOCAL DEFAULT UND
   1: 0000 0 FUNC GLOBAL DEFAULT UND needed@V1
   2: 0000 0 FUNC WEAK DEFAULT UND optional
   3: 0000 8 FUNC GLOBAL DEFAULT 1 available@@V1
   4: 0000 8 FUNC GLOBAL PROTECTED 1 available@V0
   5: 0000 8 FUNC GLOBAL HIDDEN 1 hidden
   6: 0000 8 FUNC LOCAL DEFAULT 1 local
   7: 0000 8 FUNC WEAK DEFAULT 1 another
"""


class DynamicSymbolsTest(unittest.TestCase):
    def test_versioned_candidates_and_binding(self):
        imports, exports = dynamic_symbols(TABLE)
        self.assertEqual(imports, {("needed", "V1", "GLOBAL"), ("optional", "", "WEAK")})
        self.assertEqual(exports, {("available", "V1"), ("available", "V0"), ("available", ""), ("another", "")})
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(candidate_inventory("member", imports, {"provider": {("needed", "V1")}}))
            self.assertFalse(candidate_inventory("member", imports, {"provider": {("needed", "V0"), ("needed", "")}}))
            self.assertFalse(candidate_inventory("member", imports, {}))

    def test_missing_or_repeated_entries_are_refused(self):
        for wrong in (TABLE.replace("contains 8", "contains 9"), TABLE.replace("   7:", "   6:"),
                      TABLE.replace("needed@V1", "needed@"), TABLE.replace(".dynsym", ".symtab"),
                      TABLE.replace("GLOBAL DEFAULT UND needed@V1", "GLOBAL DEFAULT UND")):
            with self.assertRaises(ValueError):
                dynamic_symbols(wrong)


if __name__ == "__main__":
    unittest.main()
