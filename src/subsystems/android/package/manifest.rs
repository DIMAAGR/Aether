//! Informações do `AndroidManifest.xml` compilado usadas pelo inventário.
//!
//! Os atributos `android:` são reconhecidos pelo identificador de recurso,
//! como faz o PackageParser. Sem mapa de recursos, o nome no namespace
//! Android é usado.

use super::axml::{self, Attribute, Event, Value};

const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";
const MAX_DEPTH: usize = 64;

const ACTION_MAIN: &str = "android.intent.action.MAIN";
const CATEGORY_LAUNCHER: &str = "android.intent.category.LAUNCHER";

/// Atributos `android:` usados aqui, com seus identificadores de recurso.
#[derive(Clone, Copy)]
struct AndroidAttr {
    name: &'static str,
    id: u32,
}

const NAME: AndroidAttr = AndroidAttr {
    name: "name",
    id: 0x0101_0003,
};
const VERSION_CODE: AndroidAttr = AndroidAttr {
    name: "versionCode",
    id: 0x0101_021b,
};
const VERSION_NAME: AndroidAttr = AndroidAttr {
    name: "versionName",
    id: 0x0101_021c,
};
const MIN_SDK: AndroidAttr = AndroidAttr {
    name: "minSdkVersion",
    id: 0x0101_020c,
};
const TARGET_SDK: AndroidAttr = AndroidAttr {
    name: "targetSdkVersion",
    id: 0x0101_0270,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub package: String,
    pub version_code: Option<i64>,
    pub version_name: Option<String>,
    /// Número da API ou codinome de prévia.
    pub min_sdk: Option<String>,
    pub target_sdk: Option<String>,
    /// Nome completo da primeira Activity com `MAIN` e `LAUNCHER`.
    pub launcher_activity: Option<String>,
    /// Quantidade de `<activity>` e `<activity-alias>` declaradas.
    pub activities: usize,
    /// Fully qualified Activity and alias declarations. Resolution and launch
    /// authorization depend on the session and are outside static inspection.
    pub activity_declarations: Vec<ActivityDeclaration>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityDeclaration {
    pub name: String,
    pub is_alias: bool,
}

pub(super) fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    let events = axml::parse(bytes)?;
    let mut manifest = Manifest::default();
    let mut package = None;
    let mut stack: Vec<String> = Vec::new();
    let mut activity: Option<ActivityDeclaration> = None;
    let mut activity_is_launcher = false;
    let mut filter = (false, false);

    for event in &events {
        match event {
            Event::Start { name, attributes } => {
                if stack.len() >= MAX_DEPTH {
                    return Err(format!("XML com mais de {MAX_DEPTH} níveis"));
                }
                let parent = stack.last().map(String::as_str);
                match (parent, name.as_str()) {
                    (None, "manifest") => {
                        package = plain(attributes, "package");
                        manifest.version_code = int(attributes, VERSION_CODE);
                        manifest.version_name = string(attributes, VERSION_NAME);
                    }
                    (None, other) => return Err(format!("raiz `{other}`; esperado `manifest`")),
                    (Some("manifest"), "uses-sdk") => {
                        manifest.min_sdk = sdk(attributes, MIN_SDK);
                        manifest.target_sdk = sdk(attributes, TARGET_SDK);
                    }
                    (Some("application"), "activity" | "activity-alias") if stack.len() == 2 => {
                        let name_attr = string(attributes, NAME)
                            .ok_or_else(|| format!("<{name}> sem android:name"))?;
                        activity = Some(ActivityDeclaration {
                            name: name_attr,
                            is_alias: name == "activity-alias",
                        });
                        activity_is_launcher = false;
                    }
                    (Some("activity" | "activity-alias"), "intent-filter") if stack.len() == 3 => {
                        filter = (false, false)
                    }
                    (Some("intent-filter"), "action") if stack.len() == 4 => {
                        filter.0 |= string(attributes, NAME).as_deref() == Some(ACTION_MAIN);
                    }
                    (Some("intent-filter"), "category") if stack.len() == 4 => {
                        filter.1 |= string(attributes, NAME).as_deref() == Some(CATEGORY_LAUNCHER);
                    }
                    _ => {}
                }
                stack.push(name.clone());
            }
            Event::End { name } => {
                if stack.pop().as_deref() != Some(name.as_str()) {
                    return Err(format!("fechamento de `{name}` fora de ordem"));
                }
                match name.as_str() {
                    "intent-filter" if stack.len() == 3 && filter == (true, true) => {
                        activity_is_launcher = true;
                    }
                    "activity" | "activity-alias" if stack.len() == 2 => {
                        if let Some(declaration) = activity.take() {
                            if activity_is_launcher && manifest.launcher_activity.is_none() {
                                manifest.launcher_activity = Some(declaration.name.clone());
                            }
                            manifest.activity_declarations.push(declaration);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if !stack.is_empty() {
        return Err("elementos sem fechamento".into());
    }

    manifest.package = package.ok_or("manifesto sem atributo `package`")?;
    if !is_package_name(&manifest.package) {
        return Err(format!("nome de pacote inválido `{}`", manifest.package));
    }
    manifest.launcher_activity = manifest
        .launcher_activity
        .map(|name| qualify(&manifest.package, &name));
    for activity in &mut manifest.activity_declarations {
        activity.name = qualify(&manifest.package, &activity.name);
    }
    manifest.activities = manifest.activity_declarations.len();
    Ok(manifest)
}

/// Atributo sem namespace (`package`).
fn plain(attributes: &[Attribute], name: &str) -> Option<String> {
    attributes
        .iter()
        .find(|a| a.namespace.is_none() && a.name == name)
        .and_then(|a| match &a.value {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        })
}

fn find(attributes: &[Attribute], attr: AndroidAttr) -> Option<&Value> {
    attributes
        .iter()
        .find(|a| match a.resource_id {
            Some(id) => id == attr.id,
            None => a.namespace.as_deref() == Some(ANDROID_NS) && a.name == attr.name,
        })
        .map(|a| &a.value)
}

fn string(attributes: &[Attribute], attr: AndroidAttr) -> Option<String> {
    match find(attributes, attr)? {
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

fn int(attributes: &[Attribute], attr: AndroidAttr) -> Option<i64> {
    match find(attributes, attr)? {
        Value::Int(v) => Some(*v),
        _ => None,
    }
}

fn sdk(attributes: &[Attribute], attr: AndroidAttr) -> Option<String> {
    match find(attributes, attr)? {
        Value::Int(v) => Some(v.to_string()),
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// Resolve nomes relativos como o Android: `.Main` e `Main` ficam sob o pacote.
fn qualify(package: &str, name: &str) -> String {
    if name.starts_with('.') {
        format!("{package}{name}")
    } else if !name.contains('.') {
        format!("{package}.{name}")
    } else {
        name.to_owned()
    }
}

/// Pelo menos dois segmentos Java, cada um começando por letra.
fn is_package_name(name: &str) -> bool {
    let segments: Vec<&str> = name.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|s| {
            let mut chars = s.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualifies_activity_names_like_android() {
        assert_eq!(qualify("dev.app", ".Main"), "dev.app.Main");
        assert_eq!(qualify("dev.app", "Main"), "dev.app.Main");
        assert_eq!(qualify("dev.app", "other.pkg.Main"), "other.pkg.Main");
    }

    #[test]
    fn validates_package_names() {
        assert!(is_package_name("dev.aether.probe"));
        assert!(!is_package_name("probe"));
        assert!(!is_package_name("dev..probe"));
        assert!(!is_package_name("dev.1probe"));
        assert!(!is_package_name("dev.pro be"));
    }
}
