"""Expose the original standalone reconstruction probes by exact name."""
import unittest

from .host import HERE, run_one


class Standalone(unittest.TestCase):
    def policy(self, name):
        run_one(HERE / "configuracao.rs", name, features=("keystore",))

    def test_preferences(self):
        self.policy("core::preferences_reject_corruption_without_changing_grammar")

    def test_display(self):
        self.policy("display_uses_one_decoder")

    def test_limit(self):
        self.policy("declaration_is_bounded_even_without_a_filesystem")

    def test_decision(self):
        self.policy("decision_table_has_no_file_dependency")

    def test_reason(self):
        self.policy("refused_policy_keeps_the_private_reader_cause")

    def test_headers(self):
        run_one(HERE / "elf_headers.rs", "prefix_and_admission_have_distinct_contracts")

    def test_cache(self):
        run_one(HERE / "elf_headers.rs", "package_cache_covers_header_sources")

    def resources(self, name, *, bundled=True):
        features = ("bundled-runtime", "counter-audit") if bundled else ()
        run_one(HERE / "recursos.rs", name, features=features,
                assets=("aether-window", "aether-web.dylib", "counter-clicks", "app-script"))

    def test_assets(self):
        self.resources("both_consumers_use_the_same_asset_keys")

    def test_counter(self):
        self.resources("audit_selection_does_not_resolve_window")

    def test_recheck(self):
        self.resources("paths_are_once_per_key_but_files_are_rechecked")

    def test_unbundled(self):
        self.resources("paths_are_once_per_key_but_files_are_rechecked", bundled=False)

    def test_missing_window(self):
        self.resources("missing_window_names_the_required_build_artifact", bundled=False)
