//! `manifest.json` of an AET container.
//! Specification: `docs/architecture/container-aet.md`.
use super::container::{Failure, Rule};
use crate::shared::codecs::json::Json;
#[cfg(feature = "keystore")]
use crate::shared::codecs::json::{quoted, write_array};
use crate::subsystems::android::admission::{hex, hex_text, package_name, split_name};

pub const MANIFEST_NAME: &str = "manifest.json";
pub const MANIFEST_LIMIT: usize = 16 * 1024;
/// Bytes of the longest package name that a container may have.
pub const PACKAGE_LIMIT: usize = 230;
/// The only major this reader understands, and the newest minor it knows.
const MAJOR: u32 = 1;
const MINOR: u32 = 4;
/// More than any app seen, within the size of the manifest.
pub(crate) const MAX_SPLITS: usize = 64;
/// The base APK of the first generation, and the only one schema 1.0 had.
pub(crate) const FIRST_BASE: &str = "package/base.apk";

/// Installer provenance persisted in schema 1.2 (`manifest.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestInstallSource {
    pub initiating: Option<String>,
    pub originating: Option<String>,
    pub installing: Option<String>,
    pub update_owner: Option<String>,
    /// `PackageInstaller.PACKAGE_SOURCE_*` (`0..=5`).
    pub package_source: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub schema: (u32, u32),
    pub package: String,
    /// Path of the active base APK, relative to the container.
    pub base: String,
    pub sha256: String,
    /// Absent in schema 1.0.
    pub details: Option<Details>,
    /// Names a newer minor added. They are reported, never interpreted.
    pub unknown: Vec<String>,
}

/// What schema 1.1 added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    /// Stable across updates. Two containers with the same value are copies.
    pub instance: String,
    pub generation: u32,
    pub version_code: i64,
    pub version_name: Option<String>,
    /// SHA-256 of the signing certificates. Empty for a package that only
    /// has a v1 signature, which can be stored and never executed.
    pub signers: Vec<String>,
    /// Each certificate and what it may still do, which schema 1.3 added. One
    /// without that record may do nothing.
    pub lineage: Vec<(String, u32)>,
    pub abis: Vec<String>,
    /// Seconds since the Unix epoch.
    pub installed_at: u64,
    /// Optional installer provenance (schema 1.2; absent in 1.1 and manual installs).
    pub install_source: Option<ManifestInstallSource>,
    /// Name and SHA-256 of each other APK, by name, which schema 1.4 added.
    /// They are beside the base as `split_<name>.apk`.
    pub splits: Vec<(String, String)>,
}

fn field(name: &str, reason: &str) -> Failure {
    Failure::new(Rule::Field, format!("{name}: {reason}"))
}

/// Whether an app of this name can have a container. The host adds a suffix
/// to the name for its files, within the 255 bytes of a path component.
pub fn container_package(name: &str) -> bool {
    name.len() <= PACKAGE_LIMIT && package_name(name)
}

/// Relative, below `package/`, without a component another system could
/// read differently. The grammar leaves nothing to normalize.
pub(super) fn base_path(path: &str) -> bool {
    let Some(relative) = path.strip_prefix("package/") else {
        return false;
    };
    // One optional directory. Any further slash fails the component alphabet.
    let valid = |part: &str| {
        (1..=64).contains(&part.len())
            && !part.starts_with('.')
            && !part.ends_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    };
    relative.ends_with(".apk")
        && match relative.split_once('/') {
            Some((folder, apk)) => valid(folder) && valid(apk),
            None => valid(relative),
        }
}

fn schema(text: &str) -> Option<(u32, u32)> {
    let number = |s: &str| {
        (s.len() <= 5
            && !s.is_empty()
            && (s == "0" || !s.starts_with('0'))
            && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
    };
    let (major, minor) = text.split_once('.')?;
    Some((number(major)?, number(minor)?))
}

impl Manifest {
    /// The schema decides first: no other field of an unknown major is read.
    pub fn parse(bytes: &[u8]) -> Result<Self, Failure> {
        if bytes.len() > MANIFEST_LIMIT {
            return Err(Failure::new(
                Rule::ManifestSize,
                format!("{} bytes, limite de {MANIFEST_LIMIT}", bytes.len()),
            ));
        }
        let Some(Json::Object(mut fields)) = Json::parse(bytes) else {
            return Err(Failure::new(
                Rule::ManifestSyntax,
                "esperado um objeto JSON sem nomes repetidos",
            ));
        };
        let mut take = |name: &str| {
            fields
                .iter()
                .position(|(known, _)| known == name)
                .map(|at| fields.swap_remove(at).1)
        };
        let version = take("schema").ok_or_else(|| field("schema", "ausente"))?;
        let schema = version
            .text()
            .and_then(schema)
            .ok_or_else(|| field("schema", "esperado \"maior.menor\""))?;
        if schema.0 != MAJOR {
            return Err(Failure::new(
                Rule::Schema,
                format!(
                    "versão {}.{}, este Aether lê a {MAJOR}.x",
                    schema.0, schema.1
                ),
            ));
        }
        let mut text = |name: &str| match take(name) {
            None => Err(field(name, "ausente")),
            Some(Json::String(value)) => Ok(value),
            Some(_) => Err(field(name, "esperado texto")),
        };
        let package = text("package")?;
        if !container_package(&package) {
            return Err(field("package", "nome de pacote inválido"));
        }
        let base = text("base")?;
        if !base_path(&base) {
            return Err(Failure::new(
                Rule::Path,
                format!("base {base:?} fora de package/ ou com componente não permitido"),
            ));
        }
        let sha256 = text("sha256")?;
        if !hex(&sha256) {
            return Err(field(
                "sha256",
                "esperados 64 dígitos hexadecimais minúsculos",
            ));
        }
        let details = if schema.1 == 0 {
            if base != FIRST_BASE {
                return Err(Failure::new(
                    Rule::Path,
                    format!("schema 1.0 só admite {FIRST_BASE}"),
                ));
            }
            None
        } else {
            Some(Details::take(&mut take, schema.1)?)
        };
        let mut unknown: Vec<_> = fields.into_iter().map(|(name, _)| name).collect();
        unknown.sort_unstable();
        if schema.1 <= MINOR && !unknown.is_empty() {
            return Err(field(&unknown[0], "campo inexistente nesta versão"));
        }
        Ok(Self {
            schema,
            package,
            base,
            sha256,
            details,
            unknown,
        })
    }

    /// The other APKs of the app: name and SHA-256.
    pub fn splits(&self) -> &[(String, String)] {
        self.details.as_ref().map_or(&[], |d| &d.splits)
    }

    /// The path of a split, beside the base.
    pub(crate) fn split_path(&self, name: &str) -> String {
        let folder = self.base.rsplit_once('/').map_or("", |(folder, _)| folder);
        format!(
            "{folder}/{}",
            crate::subsystems::android::admission::split_file(name)
        )
    }

    /// Generation 1 is the installation. Every update creates the next one.
    pub fn generation(&self) -> u32 {
        self.details.as_ref().map_or(1, |d| d.generation)
    }

    #[cfg(feature = "keystore")]
    pub(crate) fn installed(
        package: &str,
        base: &str,
        sha256: &str,
        details: Details,
    ) -> Result<(Self, String), Failure> {
        use std::borrow::Cow;
        use std::fmt::Write as _;

        let optional = |value: Option<&str>| match value {
            Some(text) => Cow::Owned(quoted(text)),
            None => Cow::Borrowed("null"),
        };
        // Emit the oldest minor that represents every supplied field.
        let minor = if !details.splits.is_empty() {
            4
        } else if !details.lineage.is_empty() {
            3
        } else if details.install_source.is_some() {
            2
        } else {
            1
        };
        let mut record = format!(
            "{{\"schema\":\"{MAJOR}.{minor}\",\"package\":{},\"base\":{},\"sha256\":{},\"instance_id\":{},\"generation\":{},\"version_code\":{},\"version_name\":{},\"signers\":",
            quoted(package),
            quoted(base),
            quoted(sha256),
            quoted(&details.instance),
            details.generation,
            details.version_code,
            optional(details.version_name.as_deref()),
        );
        let string = |out: &mut String, value: &String| out.push_str(&quoted(value));
        write_array(&mut record, &details.signers, string);
        record.push_str(",\"lineage\":");
        // Keep the same order in lineage_capabilities below. The reader
        // pairs each flag with a certificate by position.
        write_array(&mut record, &details.lineage, |out, (cert, _)| {
            string(out, cert)
        });
        record.push_str(",\"abis\":");
        write_array(&mut record, &details.abis, string);
        write!(record, ",\"installed_at\":{}", details.installed_at).unwrap();
        if let Some(src) = &details.install_source {
            write!(
                record,
                ",\"install_source\":{{\"initiating\":{},\"originating\":{},\"installing\":{},\"update_owner\":{},\"package_source\":{}}}",
                optional(src.initiating.as_deref()),
                optional(src.originating.as_deref()),
                optional(src.installing.as_deref()),
                optional(src.update_owner.as_deref()),
                src.package_source,
            )
            .unwrap();
        }
        if !details.lineage.is_empty() {
            record.push_str(",\"lineage_capabilities\":");
            // Schema 1.3 and later require flags only for a nonempty lineage.
            write_array(&mut record, &details.lineage, |out, (_, may)| {
                write!(out, "{may}").unwrap();
            });
        }
        if !details.splits.is_empty() {
            record.push_str(",\"splits\":");
            write_array(&mut record, &details.splits, |out, (name, digest)| {
                write!(
                    out,
                    "{{\"name\":{},\"sha256\":{}}}",
                    quoted(name),
                    quoted(digest)
                )
                .unwrap();
            });
        }
        record.push_str("}\n");
        // The reader rebuilds all owned fields, including every split digest.
        // Release the writer's copy before allocating the parsed representation.
        drop(details);
        // What is written must satisfy the reader of the next session.
        Ok((Self::parse(record.as_bytes())?, record))
    }
}

impl Details {
    fn take(take: &mut impl FnMut(&str) -> Option<Json>, minor: u32) -> Result<Self, Failure> {
        let mut need = |name: &str| take(name).ok_or_else(|| field(name, "ausente"));
        fn number<T: std::str::FromStr>(name: &str, value: Json) -> Result<T, Failure> {
            match value {
                Json::Number(text) => text.parse().ok(),
                _ => None,
            }
            .ok_or_else(|| field(name, "esperado inteiro no intervalo"))
        }
        fn list(
            name: &str,
            value: Json,
            valid: impl Fn(&str) -> bool,
        ) -> Result<Vec<String>, Failure> {
            let Json::Array(items) = value else {
                return Err(field(name, "esperada uma lista"));
            };
            if items.len() > 32 {
                return Err(field(name, "mais de 32 itens"));
            }
            items
                .into_iter()
                .map(|item| match item {
                    Json::String(text) if valid(&text) => Ok(text),
                    _ => Err(field(name, "item inválido")),
                })
                .collect()
        }
        let instance = match need("instance_id")? {
            Json::String(value) if hex_text(&value, 32) => value,
            _ => {
                return Err(field(
                    "instance_id",
                    "esperados 32 dígitos hexadecimais minúsculos",
                ));
            }
        };
        let generation = number("generation", need("generation")?)?;
        if generation == 0 {
            return Err(field("generation", "começa em 1"));
        }
        let version_name = match need("version_name")? {
            Json::Null => None,
            Json::String(value) => Some(value),
            _ => return Err(field("version_name", "esperado texto ou null")),
        };
        let mut lineage: Vec<_> = (list("lineage", need("lineage")?, hex)?.into_iter())
            .map(|certificate| (certificate, 0))
            .collect();
        let capabilities =
            (minor >= 3 && !lineage.is_empty()).then(|| need("lineage_capabilities"));
        if let Some(capabilities) = capabilities.transpose()? {
            let name = "lineage_capabilities";
            match capabilities {
                Json::Array(items) if items.len() == lineage.len() => {
                    for ((_, may), item) in lineage.iter_mut().zip(items) {
                        *may = number(name, item)?;
                    }
                }
                _ => return Err(field(name, "esperado um inteiro por certificado")),
            }
        }
        Ok(Self {
            instance,
            generation,
            version_code: number("version_code", need("version_code")?)?,
            version_name,
            signers: list("signers", need("signers")?, hex)?,
            lineage,
            abis: list("abis", need("abis")?, |s| {
                // Any directory name below lib/ is an ABI to Android.
                !s.is_empty() && s.len() <= 255 && !s.chars().any(|c| c.is_control() || c == '/')
            })?,
            installed_at: number("installed_at", need("installed_at")?)?,
            install_source: if minor >= 2 {
                match take("install_source") {
                    None | Some(Json::Null) => None,
                    Some(value) => Some(ManifestInstallSource::parse(value)?),
                }
            } else {
                None
            },
            splits: match (minor >= 4).then(|| take("splits")).flatten() {
                None => Vec::new(),
                Some(value) => splits(value)?,
            },
        })
    }
}

fn splits(value: Json) -> Result<Vec<(String, String)>, Failure> {
    const NAME: &str = "splits";
    let refused = || {
        field(
            NAME,
            "esperados nome e SHA-256 de cada APK, em ordem de nome",
        )
    };
    let Json::Array(items) = value else {
        return Err(refused());
    };
    if items.is_empty() || items.len() > MAX_SPLITS {
        return Err(field(NAME, "de 1 a 64 itens"));
    }
    let mut found: Vec<(String, String)> = Vec::with_capacity(items.len());
    for item in items {
        let Json::Object(fields) = item else {
            return Err(refused());
        };
        let mut pair: [_; 2] = fields.try_into().map_err(|_| refused())?;
        if pair[0].0 == "sha256" {
            pair.swap(0, 1);
        }
        let [(a, Json::String(name)), (b, Json::String(sha256))] = pair else {
            return Err(refused());
        };
        // The disk of the Mac may not tell two cases of a name apart.
        let repeated = found
            .iter()
            .any(|(known, _)| known.eq_ignore_ascii_case(&name));
        let ordered = found.last().is_none_or(|(last, _)| last < &name);
        if a != "name"
            || b != "sha256"
            || !split_name(&name)
            || !hex(&sha256)
            || repeated
            || !ordered
        {
            return Err(refused());
        }
        found.push((name, sha256));
    }
    Ok(found)
}

impl ManifestInstallSource {
    fn parse(value: Json) -> Result<Self, Failure> {
        let Json::Object(mut fields) = value else {
            return Err(field("install_source", "esperado objeto JSON"));
        };
        let mut take = |name: &str| {
            fields
                .iter()
                .position(|(k, _)| k == name)
                .map(|at| fields.swap_remove(at).1)
        };
        let opt_pkg = |name: &str, v: Option<Json>| match v {
            None | Some(Json::Null) => Ok(None),
            Some(Json::String(s)) if container_package(&s) => Ok(Some(s)),
            Some(_) => Err(field(name, "nome de pacote inválido em install_source")),
        };
        let initiating = opt_pkg("initiating", take("initiating"))?;
        let originating = opt_pkg("originating", take("originating"))?;
        let installing = opt_pkg("installing", take("installing"))?;
        let update_owner = opt_pkg("update_owner", take("update_owner"))?;
        let package_source = match take("package_source") {
            None => 0,
            Some(Json::Number(text)) => match text.parse::<i32>() {
                Ok(v) if (0..=5).contains(&v) => v,
                _ => return Err(field("package_source", "esperado inteiro entre 0 e 5")),
            },
            Some(_) => return Err(field("package_source", "esperado inteiro entre 0 e 5")),
        };
        if !fields.is_empty() {
            return Err(field(&fields[0].0, "campo inexistente em install_source"));
        }
        Ok(Self {
            initiating,
            originating,
            installing,
            update_owner,
            package_source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn first() -> String {
        format!(
            r#"{{"schema":"1.0","package":"org.example","sha256":"{HASH}","base":"package/base.apk"}}"#
        )
    }

    fn second() -> String {
        format!(
            r#"{{"schema":"1.1","package":"org.example","base":"package/2/base.apk","sha256":"{HASH}","instance_id":"00112233445566778899aabbccddeeff","generation":2,"version_code":-7,"version_name":"1.0 \"β\"","signers":["{HASH}"],"lineage":[],"abis":["arm64-v8a","x86_64"],"installed_at":1798000000}}"#
        )
    }

    fn refused(text: &str) -> Rule {
        Manifest::parse(text.as_bytes()).unwrap_err().rule
    }

    #[test]
    fn both_minors_and_a_newer_one_are_read() {
        let old = Manifest::parse(first().as_bytes()).unwrap();
        assert_eq!((old.generation(), old.details), (1, None));
        let new = Manifest::parse(second().as_bytes()).unwrap();
        assert_eq!(new.generation(), 2);
        assert_eq!(
            new.details.unwrap().version_name.as_deref(),
            Some("1.0 \"β\"")
        );
        let newer = second()
            .replace("\"1.1\"", "\"1.9\"")
            .replace("\"lineage\"", "\"future\":{\"a\":[1]},\"lineage\"");
        assert_eq!(
            Manifest::parse(newer.as_bytes()).unwrap().unknown,
            ["future"]
        );
        // The same field in a version that never had it is an error.
        assert_eq!(refused(&newer.replace("1.9", "1.1")), Rule::Field);
    }

    mod reconstrucao {
        use super::*;

        #[test]
        fn split_fields_move_in_either_order_and_reject_extra_keys() {
            for reversed in [false, true] {
                let name = String::from("config.pt");
                let hash = HASH.to_owned();
                let storage = (name.as_ptr(), hash.as_ptr());
                let mut fields = vec![
                    ("name".into(), Json::String(name)),
                    ("sha256".into(), Json::String(hash)),
                ];
                if reversed {
                    fields.reverse();
                }
                let parsed = splits(Json::Array(vec![Json::Object(fields)])).unwrap();
                let (name, hash) = &parsed[0];
                assert_eq!((name.as_str(), hash.as_str()), ("config.pt", HASH));
                assert_eq!((name.as_ptr(), hash.as_ptr()), storage);
            }
            let extra = Json::Object(vec![
                ("name".into(), Json::String("config.pt".into())),
                ("sha256".into(), Json::String(HASH.into())),
                ("other".into(), Json::Null),
            ]);
            assert_eq!(
                splits(Json::Array(vec![extra])).unwrap_err().rule,
                Rule::Field
            );
        }
    }

    #[test]
    #[cfg(feature = "keystore")]
    fn the_other_apks_are_listed_once_each_since_1_4() {
        let read = Manifest::parse(second().as_bytes()).unwrap();
        let mut details = read.details.clone().unwrap();
        details.splits = vec![
            ("config.arm64_v8a".into(), HASH.into()),
            ("config.pt".into(), HASH.into()),
        ];
        let (kept, record) =
            Manifest::installed(&read.package, &read.base, &read.sha256, details.clone()).unwrap();
        assert_eq!((kept.schema, kept.splits()), ((1, 4), details.splits.as_slice()));
        assert_eq!(kept.split_path("config.pt"), "package/2/split_config.pt.apk");
        assert!(kept.unknown.is_empty());
        for (from, to) in [
            ("\"1.4\"", "\"1.3\""),
            ("config.arm64_v8a", "../x"),
            ("config.arm64_v8a", "config.pt"),
            ("config.arm64_v8a", "config.PT"),
            ("config.arm64_v8a", "zz"),
            ("{\"name\"", "{\"path\""),
        ] {
            let text = record.replacen(from, to, 1);
            assert_ne!(text, record, "{from}");
            assert_eq!(refused(&text), Rule::Field, "{from} -> {to}");
        }
    }

    #[test]
    fn an_unknown_major_is_refused_before_the_other_fields() {
        for version in ["2.0", "0.9"] {
            assert_eq!(
                refused(&format!("{{\"schema\":\"{version}\",\"package\":3}}")),
                Rule::Schema
            );
        }
        for version in ["1", "1.", ".1", "01.0", "1.00", "1.0.0", "1.-1", "999999.0"] {
            assert_eq!(
                refused(&first().replace("\"1.0\"", &format!("\"{version}\""))),
                Rule::Field,
                "{version}"
            );
        }
    }

    #[test]
    fn size_syntax_and_every_field_are_checked() {
        assert_eq!(
            refused(&format!("{}{}", first(), " ".repeat(MANIFEST_LIMIT))),
            Rule::ManifestSize
        );
        for text in ["", "{}x", "[]", "{\"schema\":\"1.0\",\"schema\":\"1.0\"}"] {
            assert_eq!(refused(text), Rule::ManifestSyntax, "{text}");
        }
        for (from, to) in [
            ("org.example", "../org"),
            ("\"org.example\"", "null"),
            (HASH, "0011"),
            ("0011223344", "0011223344AA"),
            ("\"generation\":2", "\"generation\":0"),
            ("\"generation\":2", "\"generation\":4294967296"),
            ("\"generation\":2,", ""),
            ("-7", "1.5"),
            ("\"signers\":[", "\"signers\":[1,"),
            ("arm64-v8a", "arm64/v8a"),
            ("1798000000", "-1"),
            (
                "\"instance_id\":\"00112233445566778899aabbccddeeff\"",
                "\"instance_id\":\"x\"",
            ),
        ] {
            let text = second().replacen(from, to, 1);
            assert_ne!(text, second(), "{from}");
            assert_eq!(refused(&text), Rule::Field, "{from} -> {to}");
        }
    }

    #[test]
    fn the_base_path_never_leaves_the_package_area() {
        for bad in [
            "../base.apk",
            "package/../base.apk",
            "package/../../base.apk",
            "/package/base.apk",
            "package//base.apk",
            "./package/base.apk",
            "package/./base.apk",
            "package\\\\base.apk",
            "package/a/b/base.apk",
            "package/.hidden.apk",
            "package/Base.apk",
            "package/base.dex",
            "package",
            "data/base.apk",
            "package/base.apk/",
            "package/con:x.apk",
            "",
        ] {
            assert_eq!(
                refused(&second().replace("package/2/base.apk", bad)),
                Rule::Path,
                "{bad}"
            );
        }
        // Schema 1.0 had one generation and one place.
        assert_eq!(
            refused(&first().replace("package/base.apk", "package/2/base.apk")),
            Rule::Path
        );
    }

    #[cfg(feature = "keystore")]
    #[test]
    fn a_written_manifest_reads_back() {
        let read = Manifest::parse(second().as_bytes()).unwrap();
        let (again, record) = Manifest::installed(
            &read.package,
            &read.base,
            &read.sha256,
            read.details.clone().unwrap(),
        )
        .unwrap();
        assert_eq!(again, read);
        assert_eq!(record.trim_end(), second());

        let mut with_source = read.details.clone().unwrap();
        with_source.install_source = Some(ManifestInstallSource {
            initiating: Some("org.example.store".into()),
            originating: None,
            installing: Some("org.example.store".into()),
            update_owner: Some("org.example.store".into()),
            package_source: 2,
        });
        let (parsed, text) = Manifest::installed(
            &read.package,
            &read.base,
            &read.sha256,
            with_source.clone(),
        )
        .unwrap();
        assert_eq!(parsed.schema, (1, 2));
        assert_eq!(
            parsed.details.as_ref().unwrap().install_source,
            with_source.install_source
        );
        // The capabilities of a lineage come with 1.3. A record from before
        // gives none to the old certificate.
        let old = "f".repeat(64);
        let mut rotated = read.details.clone().unwrap();
        rotated.lineage = vec![(old.clone(), 23), (HASH.into(), 31)];
        let (kept, record) =
            Manifest::installed(&read.package, &read.base, &read.sha256, rotated.clone()).unwrap();
        assert_eq!((kept.schema, kept.details.as_ref()), ((1, 3), Some(&rotated)));
        let before = (record.replace("\"1.3\"", "\"1.2\""))
            .replace(",\"lineage_capabilities\":[23,31]", "");
        let before = Manifest::parse(before.as_bytes()).unwrap().details.unwrap();
        assert_eq!(before.lineage, [(old, 0), (HASH.into(), 0)]);
        for bad in ["[23]", "[23,-1]", "\"23\"", "null"] {
            assert_eq!(refused(&record.replace("[23,31]", bad)), Rule::Field);
        }

        // `install_source` is rejected in schema 1.1.
        assert_eq!(
            refused(&text.replace("\"1.2\"", "\"1.1\"")),
            Rule::Field
        );
        // Invalid package name or out-of-range package_source is refused.
        assert_eq!(
            refused(&text.replace("org.example.store", "../bad")),
            Rule::Field
        );
        assert_eq!(
            refused(&text.replace("\"package_source\":2", "\"package_source\":9")),
            Rule::Field
        );
    }
}
