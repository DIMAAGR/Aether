"""Compile extracted Rust consumers against the same Core constants as the runtime."""
from .selecao import ROOT, pilot as compile_pilot


CONSTANTS = ROOT / "src/core/constants/mod.rs"
ACTIVITY_CONTRACT = f'#[path="{ROOT}/src/core/contracts/activity.rs"] pub mod activity;'

CORE = f"""
mod core {{
    #[path="{CONSTANTS}"] pub mod constants;
    pub mod contracts {{
        {ACTIVITY_CONTRACT}
        #[path="{ROOT}/src/core/contracts/install_receipt.rs"] pub mod install_receipt;
        #[path="{ROOT}/src/core/contracts/gate_snapshot.rs"] pub mod gate_snapshot;
    }}
}}
"""


# Keep the real byte units and guest paths in standalone descriptor probes.
UNIT_CONTRACT = f'pub mod constants {{ #[path="{CONSTANTS.parent}/units/bytes.rs"] pub mod units; }} pub mod contracts {{ #[path="{ROOT}/src/core/contracts/bytes.rs"] pub mod bytes; }}'
GUEST_CORE = f"""
mod core {{
    #[path="{CONSTANTS}"] pub mod constants;
    pub mod contracts {{
        #[path="{ROOT}/src/core/contracts/bytes.rs"] pub mod bytes;
        #[path="{ROOT}/src/core/contracts/guest_files.rs"] pub mod guest_files;
    }}
}}
"""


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
    compile_pilot(body + "\n" + imports, setup, features=("keystore", *features))
