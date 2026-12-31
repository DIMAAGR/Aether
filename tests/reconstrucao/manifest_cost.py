"""R247-MAN. Measure serialization separately from the mandatory reader."""
import json
import unittest

from .allocations import FRESH_COUNTER, LIVE_COUNTER
from .selecao import ROOT, function, pilot
from .shared_hex import hex_functions


def receipt(minor, **extra):
    fields = dict(schema=f"1.{minor}", package="com.test", base="package/base.apk",
                  sha256="a" * 64, instance_id="b" * 32, generation=2,
                  version_code=-(2**63), version_name=None, signers=[], lineage=[],
                  abis=[], installed_at=2**64 - 1)
    fields.update(extra)
    # The wire contract uses four hex digits even for newline.
    text = json.dumps(fields, ensure_ascii=False, separators=(",", ":"))
    return text.replace(r"\n", r"\u000a") + "\n"


def manifest_support():
    src = ROOT / "src"
    env = src / "subsystems/environment"
    # The standalone pilot selects only production items under keystore.
    manifest = (env / "manifest.rs").read_text().split("#[cfg(test)]")[0]
    manifest = manifest.replace('#[cfg(feature = "keystore")]', "")
    codec = (src / "shared/codecs/json.rs").read_text().split("#[cfg(test)]")[0]
    codec = codec.replace('#[cfg(any(test, feature = "keystore"))]', "")
    codec = codec.replace('#[cfg(feature = "keystore")]', "")
    admission = (src / "subsystems/android/admission/digest.rs").read_text()
    admission += "\n" + hex_functions()
    names = "\n".join(function(admission, n) for n in (
        "java_name", "package_name", "split_name", "split_file", "hex_text", "hex"))
    container = (env / "container.rs").read_text()
    end = "impl std::error::Error for Failure {}"
    errors = container[container.index("#[derive(Clone, Copy, Debug, PartialEq, Eq)]"):
                       container.index(end) + len(end)]
    return ("\nmod shared { pub mod codecs { pub mod json {\n" + codec
            + "\n}}}\nmod subsystems { pub mod android { pub mod admission {\n" + names
            + "\n}}}\nmod container {\nuse std::fmt;\n" + errors + "\n}\nmod manifest {\n"
            + manifest + "\n}\nuse manifest::*;\nuse container::Rule;\n")


def compare(samples, negatives):
    # One fresh String for the record and one per actual quoted value.
    cases = ",\n".join(f'(r####"{text}"####, {count})' for text, count in samples)
    pilot(FRESH_COUNTER + manifest_support() + "fn main() {\nlet cases = ["
          + cases + r'''];
    let mut observations = Vec::new();
    for (wire, expected) in cases {
        FRESH.store(0, Relaxed);
        let original = Manifest::parse(wire.as_bytes()).unwrap();
        let reader = FRESH.load(Relaxed);
        let details = original.details.clone().unwrap();
        FRESH.store(0, Relaxed);
        let (parsed, written) = Manifest::installed(
            &original.package, &original.base, &original.sha256, details).unwrap();
        let total = FRESH.load(Relaxed);
        assert_eq!(written, wire);
        assert_eq!(parsed, original);
        println!("schema={:?} bytes={} total={total} reader={reader} writer={}",
            parsed.schema, written.len(), total - reader);
        observations.push((total - reader, expected));
    }
    let original = Manifest::parse(cases.last().unwrap().0.as_bytes()).unwrap();
    let mut bad = original.details.unwrap();
    let refuse = |details| Manifest::installed(
        &original.package, &original.base, &original.sha256, details).unwrap_err().rule;
''' + negatives + r'''
    for (actual, expected) in observations { assert_eq!(actual, expected); }
}
''')


class Cost(unittest.TestCase):
    def test_peak_during_readback(self):
        splits = [dict(name=f"config.f{i:02}", sha256="9"*64) for i in range(64)]
        wire = receipt(4, splits=splits)
        pilot(LIVE_COUNTER + manifest_support() + 'const WIRE: &str = r####"' + wire + r'''"####;
fn main() {
    let original = Manifest::parse(WIRE.as_bytes()).unwrap();
    let before = LIVE.load(Relaxed);
    PEAK.store(before, Relaxed);
    let reference = Manifest::parse(WIRE.as_bytes()).unwrap();
    let reader_peak = PEAK.load(Relaxed) - before;
    drop(reference);
    assert_eq!(LIVE.load(Relaxed), before);

    let details = original.details.clone().unwrap();
    let retained = LIVE.load(Relaxed) - before;
    PEAK.store(LIVE.load(Relaxed), Relaxed);
    let (parsed, written) = Manifest::installed(
        &original.package, &original.base, &original.sha256, details).unwrap();
    let peak = PEAK.load(Relaxed) - before;
    let overlap = retained + written.capacity() + reader_peak;
    assert_eq!(written, WIRE);
    assert_eq!(parsed, original);
    println!("requested bytes: retained={retained} reader={reader_peak} overlap={overlap} peak={peak}");
    // The writer can release at least the 64 digest strings before parsing.
    assert!(peak + 64 * 64 <= overlap);
}
''')

    def test_optional_source(self):
        source = dict(initiating="org.start", originating=None, installing="org.store",
                      update_owner=None, package_source=5)
        compare([
            (receipt(1), 5),
            (receipt(2, version_name='β "x" \\ 🚀\n', install_source=source), 8),
        ], r'''
    bad.install_source.as_mut().unwrap().package_source = 6;
    assert_eq!(refuse(bad.clone()), Rule::Field);
    bad.install_source = None;
    bad.version_name = Some("x".repeat(MANIFEST_LIMIT));
    assert_eq!(refuse(bad), Rule::ManifestSize);
''')

    def test_ordered_arrays(self):
        certificates = dict(signers=["c"*64, "d"*64], lineage=["e"*64, "f"*64],
                            abis=["arm64-v8a", "abi\"β"], lineage_capabilities=[0, 2**32 - 1])
        splits = [dict(name=f"config.f{i:02}", sha256="9"*64) for i in range(64)]
        source = dict(initiating=None, originating="com.from", installing=None,
                      update_owner="com.owner", package_source=0)
        compare([
            (receipt(3, **certificates), 11),
            (receipt(4, splits=splits[:1]), 7),
            (receipt(4, install_source=source, **certificates, splits=splits[:2]), 17),
            (receipt(4, **certificates, splits=splits), 139),
        ], r'''
    bad.splits.swap(0,1);
    assert_eq!(refuse(bad.clone()), Rule::Field);
    bad.splits.swap(0,1);
    bad.splits.push(("other".into(), "a".repeat(64)));
    assert_eq!(refuse(bad.clone()), Rule::Field);
    bad.splits.truncate(1);
    bad.signers[0] = "x\"y".into();
    assert_eq!(refuse(bad), Rule::Field);
''')
