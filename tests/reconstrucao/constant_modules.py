"""Compile extracted Rust consumers against the same Core constants as the runtime."""
from .selecao import ROOT, pilot as compile_pilot


CONSTANTS = ROOT / "src/core/constants/mod.rs"
CORE = f'mod core {{ #[path="{CONSTANTS}"] pub mod constants; }}\n'


def pilot(body, setup=lambda directory: None, *, features=()):
    imports = CORE
    for alias, module in (
        ("probe_ids", "android::probe"),
        ("property_keys", "android::properties"),
        ("apk_entries", "android::apk"),
        ("descriptors", "android::interfaces"),
        ("storage_paths", "android::storage"),
        ("session_files", "session"),
        ("profile_paths", "profile"),
        ("log_files", "logs"),
        ("permission_names", "android::permission"),
    ):
        if alias + "::" in body and f" as {alias};" not in body:
            imports += f"use crate::core::constants::{module} as {alias};\n"
    compile_pilot(imports + body, setup, features=("keystore", *features))
