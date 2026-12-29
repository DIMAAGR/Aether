"""Mount the real Studio collector in isolated, named campaign pilots."""
import json

from .selecao import ROOT

COLLECT = ROOT / "interfaces/studio/src/collect"


def collector_source():
    """Keep child visibility and paths when the test copies the façade to probe.rs."""
    source = (COLLECT / "mod.rs").read_text()
    for unit in ("feeds", "session"):
        declaration = f"mod {unit};"
        path = json.dumps(str(COLLECT / f"{unit}.rs"), ensure_ascii=False)
        source = source.replace(declaration, f"#[path = {path}]\n{declaration}", 1)
    return source
