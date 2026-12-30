use super::*;

impl Element<'_> {
    pub(super) fn value(&self, attr: AndroidAttr) -> Option<&Value> {
        find(self.attributes, attr)
    }
    pub(super) fn reference(&self, attr: AndroidAttr) -> io::Error {
        unsupported(format!(
            "<{}> android:{} is a resource reference",
            self.tag, attr.name
        ))
    }
    pub(super) fn bool(&self, default: bool, attr: AndroidAttr) -> io::Result<bool> {
        match self.value(attr) {
            None => Ok(default),
            Some(Value::Bool(value)) => Ok(*value),
            Some(Value::Int(value)) => Ok(*value != 0),
            Some(_) => Err(self.reference(attr)),
        }
    }
    /// `TypedArray.getInt`: a boolean reads as -1 (true) or 0.
    pub(super) fn int(&self, default: i32, attr: AndroidAttr) -> io::Result<i32> {
        match self.value(attr) {
            None => Ok(default),
            Some(Value::Int(value)) => Ok(*value as i32),
            Some(Value::Bool(value)) => Ok(-i32::from(*value)),
            Some(_) => Err(self.reference(attr)),
        }
    }
    pub(super) fn resource(&self, attr: AndroidAttr) -> io::Result<i32> {
        match self.value(attr) {
            None => Ok(0),
            Some(Value::Reference(id)) => Ok(*id as i32),
            Some(_) => Err(unsupported(format!(
                "<{}> android:{} is not a resource",
                self.tag, attr.name
            ))),
        }
    }
    pub(super) fn text(&self, attr: AndroidAttr) -> io::Result<Option<&str>> {
        match self.value(attr) {
            None => Ok(None),
            Some(Value::Str(value)) => Ok(Some(value)),
            Some(_) => Err(self.reference(attr)),
        }
    }
    pub(super) fn string(&self, attr: AndroidAttr) -> io::Result<Option<String>> {
        Ok(self.text(attr)?.map(str::to_owned))
    }
    /// Whether `class_name` of this `android:name` is `class`, without
    /// building it for each declaration of a search.
    pub(super) fn is_class(&self, package: &str, class: &str) -> io::Result<bool> {
        Ok(self.class_match(package, class)?.unwrap_or(false))
    }
    /// A missing or empty name is invalid for a service or receiver lookup.
    pub(super) fn class_match(&self, package: &str, class: &str) -> io::Result<Option<bool>> {
        let Some(name) = self.text(NAME)?.filter(|name| !name.is_empty()) else {
            return Ok(None);
        };
        let inside = class.strip_prefix(package);
        Ok(Some(if name.starts_with('.') {
            inside == Some(name)
        } else if name.contains('.') {
            name == class
        } else {
            inside.and_then(|rest| rest.strip_prefix('.')) == Some(name)
        }))
    }
    /// `anInt(1, …)` then `PackageImpl.set…Supported(int)`: 1 leaves the
    /// value unset, a negative value is true.
    pub(super) fn tristate(&self, attr: AndroidAttr) -> io::Result<Option<bool>> {
        Ok(match self.int(1, attr)? {
            1 => None,
            value => Some(value < 0),
        })
    }
}

/// `ParsingUtils.buildClassName`.
pub(super) fn class_name(package: &str, name: Option<String>) -> Option<String> {
    let name = name.filter(|name| !name.is_empty())?;
    Some(if name.starts_with('.') {
        format!("{package}{name}")
    } else if !name.contains('.') {
        format!("{package}.{name}")
    } else {
        name
    })
}

/// `FrameworkParsingPackageUtils.validateName` without file name checks.
fn valid_name(name: &str, require_separator: bool) -> bool {
    // An empty segment passes, so `.ReminderActivity` is a task affinity.
    (!require_separator || name.contains('.'))
        && name.split('.').all(|segment| {
            let mut chars = segment.chars();
            chars.next().is_none_or(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// `ComponentParseUtils.buildCompoundName`.
/// `ComponentParseUtils.buildProcessName`: the process a component declares,
/// or that of its application.
pub(super) fn component_process(
    manifest: &Manifest,
    app: &ApplicationInfo,
    component: &Element<'_>,
) -> io::Result<Option<String>> {
    match component.text(PROCESS)?.filter(|name| !name.is_empty()) {
        None => Ok(app.process_name.clone()),
        Some(name) => compound_name(&manifest.package, name, "process").map(Some),
    }
}

/// Whether a component of the package runs outside the process of the app.
pub(crate) fn has_other_process(manifest: &Manifest, app: &ApplicationInfo) -> bool {
    (manifest.processes.iter()).any(|name| {
        compound_name(&manifest.package, name, "process")
            .ok()
            .as_ref()
            != app.process_name.as_ref()
    })
}

fn reserved_global_process(package: &str, name: &str) -> bool {
    if name == package {
        return false;
    }
    name.eq_ignore_ascii_case("system")
        || ["android", "com.android", "dev.aether"].iter().any(|root| {
            matches!(name.as_bytes().get(root.len()), None | Some(b'.'))
                && name
                    .get(..root.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(root))
        })
}

/// Validates and resolves an `android:process` declaration according to Android
/// 15 `FrameworkParsingPackageUtils.validateName` / `ComponentParseUtils.buildProcessName`
/// and ADR 110. Global names must be valid dot-separated identifiers and never
/// alias reserved platform namespaces.
pub(crate) fn valid_process_name(package: &str, name: &str) -> Result<String, &'static str> {
    if name.is_empty() {
        return Err("processo inválido");
    }
    if let Some(sub) = name.strip_prefix(':') {
        if sub.is_empty() || !valid_name(sub, false) {
            return Err("processo inválido");
        }
        return Ok(format!("{package}{name}"));
    }
    if reserved_global_process(package, name) {
        return Err("processo global reservado");
    }
    if !valid_name(name, true) {
        return Err("processo inválido");
    }
    Ok(name.to_owned())
}

/// Exact set of resolved process names declared in the signed manifest of an
/// app (ADR 110). Used as the trust boundary instead of package-prefix checks.
pub(crate) fn declared_processes(manifest: &Manifest) -> Result<Vec<String>, &'static str> {
    let mut resolved = vec![manifest.package.clone()];
    for raw in &manifest.processes {
        let name = valid_process_name(&manifest.package, raw)?;
        if !resolved.contains(&name) {
            resolved.push(name);
        }
    }
    Ok(resolved)
}

pub(super) fn compound_name(package: &str, name: &str, kind: &str) -> io::Result<String> {
    if let Some(sub) = name.strip_prefix(':') {
        if sub.is_empty() || !valid_name(sub, false) {
            return Err(invalid(format!("bad {kind} name {name}")));
        }
        return Ok(format!("{package}{name}"));
    }
    if name != "system" && !valid_name(name, true) {
        return Err(invalid(format!("bad {kind} name {name}")));
    }
    Ok(name.to_owned())
}

pub(super) fn sdk_level(value: Option<&str>, default: i32, what: &str) -> io::Result<i32> {
    match value {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|_| unsupported(format!("{what} codename {value}"))),
    }
}
