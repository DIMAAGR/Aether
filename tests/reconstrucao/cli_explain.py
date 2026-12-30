"""AET-245. Explain against real pure parsers without any runtime or collector."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

from .cli_language import display
from .selecao import ROOT, function

CLI = ROOT / "src/interfaces/cli"


def explain(case, *, keystore):
    dispatch = (CLI / "mod.rs").read_text()
    branch = dispatch.split('if verb == Some("explain") {', 1)[1].split("} as u8);", 1)[0]
    source = 'extern crate self as aether;\n' + display() + 'mod interfaces { pub mod cli {\n'
    source += f'#[path={json.dumps(str(CLI / "natural/mod.rs"))}] pub mod natural;\n'
    if keystore:
        source += 'pub mod profile {\n'
        for module in ("options", "request"):
            path = CLI / "profile" / f"{module}.rs"
            source += f'#[path={json.dumps(str(path))}] pub mod {module};\n'
        source += 'pub(crate) use options::ProfileOptions; pub(crate) use request::*;\n}\n'
    if "match natural::explain(" in branch:
        source += "pub(crate) use natural::explain;\n"
    elif "match explain(" in branch:
        source += function(dispatch, "explain").replace("fn explain(", "pub(crate) fn explain(")
    else:
        raise AssertionError("unrecognized explain dispatch")
    source += r'''
}}
fn answer(cmd:&str)->Result<String,String>{
    let args=cmd.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    interfaces::cli::explain(&args)
}
fn private(cmd:&str)->Result<String,String>{
    let result=answer(cmd);
    let text=match &result {Ok(s)|Err(s)=>s};
    assert!(!text.contains("HIDDEN"), "private input reproduced");
    assert!(!text.trim().is_empty());
    result
}
fn main(){
''' + case + '\n}\n'
    with tempfile.TemporaryDirectory() as directory:
        Path(directory, "pilot.rs").write_text(source)
        cfg = ["--cfg", 'feature="keystore"'] if keystore else []
        subprocess.run(["rustc", "--edition", "2024", "-Adead_code", "-Aunused_imports",
                        *cfg, "pilot.rs"], check=True, cwd=directory)
        subprocess.run(["./pilot"], check=True, cwd=directory)


class CliExplain(unittest.TestCase):
    def test_core(self):
        explain(r'''
    let expected=private("run HIDDEN --profile --profile-source core --json").unwrap();
    assert!(expected.to_lowercase().contains("core"));
    assert!(expected.to_lowercase().contains("aggregate"));
    assert_eq!(expected,private("profile HIDDEN and export as json --profile-source core").unwrap());
    assert_eq!(expected,private("run HIDDEN with profiling and export as json --profile-source core").unwrap());
    let detailed=private("run HIDDEN --profile --profile-source core --deep").unwrap();
    assert!(detailed.to_lowercase().contains("detailed"));
    for input in [
        "run HIDDEN --profile --profile-source core --out HIDDEN-FILE",
        "run HIDDEN --profile --profile-metrics cpu",
        "run HIDDEN --profile --trace",
        "run HIDDEN --profile --profile-scope package",
        "run HIDDEN --profile --profile-min-duration 1ms",
    ] {let _=private(input);}
    for input in [
        "run HIDDEN --profile-source core",
        "run HIDDEN --profile --profile-source HIDDEN-BAD",
        "profile HIDDEN --profile-source core --focus HIDDEN-FOCUS",
        "run HIDDEN --profile --profile-source core --bench",
        "profile HIDDEN --profile-source core --profile-source core",
    ] {assert!(private(input).is_err());}
''', keystore=True)

    def test_reduced(self):
        explain(r'''
    for input in [
        "run HIDDEN --profile --profile-source core --out HIDDEN-FILE",
        "profile HIDDEN --profile-min-duration 1ms",
        "run HIDDEN --profile --trace",
        "profile-next arm HIDDEN",
        "profile-next status HIDDEN",
        "profile-next cancel HIDDEN",
    ] {assert!(private(input).is_err());}
''', keystore=False)

    def test_compatibility(self):
        explain(r'''
    let old=answer("run demo --profile --json --out report.json").unwrap();
    assert!(old.ends_with("  aether run demo --profile --json --out report.json\n"));
    assert!(answer("profile demo memory").unwrap()
        .ends_with("  aether run demo --profile --focus memory\n"));
    assert!(answer("run demo on quickcore with logs for 30 seconds").unwrap()
        .ends_with("  aether run demo --regime quickcore -l --hold 30\n"));
    assert!(answer("run profile-next").unwrap().ends_with("  aether run profile-next\n"));
    assert!(answer("run demo --env profiling").unwrap().ends_with("  aether run demo --env profiling\n"));
    assert!(answer("run demo --out --profile").unwrap().ends_with("  aether run demo --out --profile\n"));
    for verb in ["arm","status","cancel"]{
        let _=private(&format!("profile-next {verb} HIDDEN"));
    }
''', keystore=True)
