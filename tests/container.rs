//! Integration of `inspect` with an AET container (AET-072): the CLI over a
//! plain directory built here, one mutation per rule.
mod common;

use common::{aether, artifact, report_value, stderr, stdout, zip};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

const INSTANCE: &str = "00112233445566778899aabbccddeeff";

struct Container(PathBuf);

impl Drop for Container {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn digest(path: &Path) -> String {
    let output = std::process::Command::new("/usr/bin/shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()[..64].to_owned()
}

impl Container {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("aether-{}-{name}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        fs::create_dir_all(root.join("app.aet/package")).unwrap();
        let this = Self(root);
        fs::copy(artifact("probe-apk/build/probe.apk"), this.apk()).unwrap();
        this.write(&this.manifest());
        this
    }
    fn path(&self) -> PathBuf {
        self.0.join("app.aet")
    }
    fn apk(&self) -> PathBuf {
        self.path().join("package/base.apk")
    }
    fn manifest(&self) -> String {
        format!(
            r#"{{"schema":"1.1","package":"dev.aether.probe","base":"package/base.apk","sha256":"{}","instance_id":"{INSTANCE}","generation":1,"version_code":1,"version_name":"1.0","signers":[],"lineage":[],"abis":["arm64-v8a"],"installed_at":1798000000}}"#,
            digest(&self.apk())
        )
    }
    fn write(&self, manifest: &str) {
        fs::write(self.path().join("manifest.json"), manifest).unwrap();
    }
    fn replace(&self, from: &str, to: &str) {
        let before = self.manifest();
        let after = before.replacen(from, to, 1);
        assert_ne!(before, after, "{from}");
        self.write(&after);
    }
    fn inspect(&self) -> (Option<i32>, String, String) {
        let output = aether(&["inspect", self.path().to_str().unwrap()]);
        (output.status.code(), stdout(&output), stderr(&output))
    }
    fn refused(&self, rule: &str) {
        let (code, out, err) = self.inspect();
        assert_eq!(code, Some(3), "{rule}: {out}{err}");
        assert!(err.contains(&format!("regra: {rule}: ")), "{rule}: {err}");
        assert!(out.is_empty(), "{out}");
    }
}

#[test]
fn a_valid_container_reports_what_was_checked() {
    let c = Container::new("valid");
    let (code, out, err) = c.inspect();
    assert_eq!(code, Some(0), "{out}{err}");
    for (key, value) in [
        ("resultado", "verificado"),
        ("schema", "1.1"),
        ("pacote", "dev.aether.probe"),
        ("versão", "1 (1.0)"),
        ("geração", "1"),
        ("ABIs", "arm64-v8a"),
        ("instância", INSTANCE),
    ] {
        assert_eq!(report_value(&out, key), Some(value), "{key}");
    }
    assert!(out.contains(&format!("sha256: {} (conferido)", digest(&c.apk()))));
}

#[test]
fn the_first_schema_and_a_newer_minor_are_read() {
    let c = Container::new("minors");
    c.write(&format!(
        r#"{{"schema":"1.0","package":"dev.aether.probe","sha256":"{}","base":"package/base.apk"}}"#,
        digest(&c.apk())
    ));
    let (code, out, err) = c.inspect();
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(report_value(&out, "geração"), Some("1"));
    c.replace("\"1.1\"", "\"1.7\",\"future\":[{}]");
    let (code, out, err) = c.inspect();
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("não interpretados: future"), "{out}");
}

/// The APK of these cases is a directory: opening it would fail with another
/// diagnosis, so the rule named here was decided before reading the content.
#[test]
fn the_manifest_and_the_paths_are_settled_before_the_apk() {
    let c = Container::new("before");
    let good = c.manifest();
    fs::remove_file(c.apk()).unwrap();
    fs::create_dir(c.apk()).unwrap();
    let put = |from: &str, to: &str| {
        let text = good.replacen(from, to, 1);
        assert_ne!(text, good, "{from}");
        c.write(&text);
    };
    put("\"1.1\"", "\"2.0\"");
    c.refused("schema");
    c.write("{\"schema\"");
    c.refused("sintaxe do manifest");
    c.write(&format!("{good}{}", " ".repeat(16 * 1024)));
    c.refused("limite do manifest");
    put("\"generation\":1,", "");
    c.refused("campo do manifest");
    for path in ["package/../../x.apk", "/etc/x.apk", "data/x.apk"] {
        put("package/base.apk", path);
        c.refused("caminho");
    }
    fs::remove_file(c.path().join("manifest.json")).unwrap();
    c.refused("manifest ausente");
    c.write(&good);
    c.refused("caminho");
}

#[test]
fn no_link_is_followed() {
    let c = Container::new("links");
    let outside = c.0.join("outside");
    // The target is valid: only the link itself can be the reason.
    fs::rename(c.path().join("package"), &outside).unwrap();
    symlink(&outside, c.path().join("package")).unwrap();
    c.refused("link simbólico");
    fs::remove_file(c.path().join("package")).unwrap();
    fs::create_dir(c.path().join("package")).unwrap();
    symlink(outside.join("base.apk"), c.apk()).unwrap();
    c.refused("link simbólico");
    fs::remove_file(c.apk()).unwrap();
    fs::rename(outside.join("base.apk"), c.apk()).unwrap();
    assert_eq!(c.inspect().0, Some(0));
    symlink(&outside, c.path().join("runtime")).unwrap();
    c.refused("link simbólico");
    fs::remove_file(c.path().join("runtime")).unwrap();
    let record = c.path().join("manifest.json");
    fs::rename(&record, outside.join("manifest.json")).unwrap();
    symlink(outside.join("manifest.json"), &record).unwrap();
    c.refused("link simbólico");
    fs::remove_file(&record).unwrap();
    c.write(&c.manifest());
    let link = c.0.join("link.aet");
    symlink(c.path(), &link).unwrap();
    for suffix in ["", "/"] {
        let output = aether(&["inspect", &format!("{}{suffix}", link.display())]);
        assert_eq!(output.status.code(), Some(3), "{suffix}");
        assert!(stderr(&output).contains("link simbólico"));
    }
}

#[test]
fn the_apk_must_be_the_one_the_manifest_names() {
    let c = Container::new("apk");
    c.replace("dev.aether.probe", "dev.aether.other");
    c.refused("identidade do APK");
    c.replace("\"version_code\":1", "\"version_code\":2");
    c.refused("identidade do APK");
    c.replace("arm64-v8a", "x86_64");
    c.refused("identidade do APK");
    c.write(&c.manifest());
    let mut bytes = fs::read(c.apk()).unwrap();
    bytes[100] ^= 1;
    fs::write(c.apk(), &bytes).unwrap();
    c.refused("hash do APK");
    fs::write(c.apk(), zip(&[("a", b"b", true)])).unwrap();
    c.write(&c.manifest());
    c.refused("APK inválido");
    fs::remove_file(c.apk()).unwrap();
    c.refused("APK ausente");
}

#[test]
fn an_unreadable_container_is_undetermined_and_a_missing_one_refused() {
    let c = Container::new("unreadable");
    fs::set_permissions(c.apk(), fs::Permissions::from_mode(0o000)).unwrap();
    let (code, out, err) = c.inspect();
    assert_eq!(code, Some(7), "{out}{err}");
    assert!(err.contains("resultado: indeterminado"), "{err}");
    fs::remove_dir_all(c.path()).unwrap();
    c.refused("diretório");
}
