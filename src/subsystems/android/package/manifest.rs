//! Informações do `AndroidManifest.xml` compilado usadas pelo inventário.
//!
//! Os atributos `android:` são reconhecidos pelo identificador de recurso,
//! como faz o PackageParser. Sem mapa de recursos, o nome no namespace
//! Android é usado.

use super::axml::{self, Attribute, Event, Value};
use super::search::{SearchDeclarations, SearchMetadata};
use std::io;

const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";
const MAX_DEPTH: usize = 64;

pub(crate) const ACTION_MAIN: &str = "android.intent.action.MAIN";
pub(crate) const CATEGORY_LAUNCHER: &str = "android.intent.category.LAUNCHER";
pub(crate) const CATEGORY_INFO: &str = "android.intent.category.INFO";

/// Atributos `android:` usados aqui, com seus identificadores de recurso.
#[derive(Clone, Copy)]
pub(super) struct AndroidAttr {
    pub(super) name: &'static str,
    pub(super) id: u32,
}

pub(super) const DIRECT_BOOT_AWARE: AndroidAttr = AndroidAttr {
    name: "directBootAware",
    id: 0x0101_0505,
};
pub(super) const NAME: AndroidAttr = AndroidAttr {
    name: "name",
    id: 0x0101_0003,
};
pub(super) const REQUIRED: AndroidAttr = AndroidAttr {
    name: "required",
    id: 0x0101_028e,
};
pub(super) const REQ_TOUCH_SCREEN: AndroidAttr = AndroidAttr {
    name: "reqTouchScreen",
    id: 0x0101_0227,
};
pub(super) const REQ_KEYBOARD_TYPE: AndroidAttr = AndroidAttr {
    name: "reqKeyboardType",
    id: 0x0101_0228,
};
pub(super) const REQ_HARD_KEYBOARD: AndroidAttr = AndroidAttr {
    name: "reqHardKeyboard",
    id: 0x0101_0229,
};
pub(super) const REQ_NAVIGATION: AndroidAttr = AndroidAttr {
    name: "reqNavigation",
    id: 0x0101_022a,
};
pub(super) const REQ_FIVE_WAY_NAV: AndroidAttr = AndroidAttr {
    name: "reqFiveWayNav",
    id: 0x0101_0232,
};
pub(super) const GL_ES_VERSION: AndroidAttr = AndroidAttr {
    name: "glEsVersion",
    id: 0x0101_0281,
};
pub(super) const VERSION: AndroidAttr = AndroidAttr {
    name: "version",
    id: 0x0101_0519,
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
// Identificadores públicos conferidos no framework-res do Android 15.
const SHARED_USER_ID: AndroidAttr = AndroidAttr {
    name: "sharedUserId",
    id: 0x0101_000b,
};
pub(super) const EXPORTED: AndroidAttr = AndroidAttr {
    name: "exported",
    id: 0x0101_0010,
};
const AUTHORITIES: AndroidAttr = AndroidAttr {
    name: "authorities",
    id: 0x0101_0018,
};
const ENABLED: AndroidAttr = AndroidAttr {
    name: "enabled",
    id: 0x0101_000e,
};
const PROCESS: AndroidAttr = AndroidAttr {
    name: "process",
    id: 0x0101_0011,
};
pub(super) const TARGET_ACTIVITY: AndroidAttr = AndroidAttr {
    name: "targetActivity",
    id: 0x0101_0202,
};

#[cfg(feature = "keystore")]
const IS_SPLIT_REQUIRED: AndroidAttr = AndroidAttr {
    name: "isSplitRequired",
    id: 0x0101_0591,
};
#[cfg(feature = "keystore")]
const ISOLATED_SPLITS: AndroidAttr = AndroidAttr {
    name: "isolatedSplits",
    id: 0x0101_054b,
};
#[cfg(feature = "keystore")]
const REQUIRED_SPLIT_TYPES: AndroidAttr = AndroidAttr {
    name: "requiredSplitTypes",
    id: 0x0101_064e,
};
#[cfg(feature = "keystore")]
const SPLIT_TYPES: AndroidAttr = AndroidAttr {
    name: "splitTypes",
    id: 0x0101_064f,
};
#[cfg(feature = "keystore")]
const REVISION_CODE: AndroidAttr = AndroidAttr {
    name: "revisionCode",
    id: 0x0101_04d5,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    pub package: String,
    /// Optional `split` name on `<manifest split="...">` for split APKs.
    pub split: Option<String>,
    pub version_code: Option<i64>,
    pub version_name: Option<String>,
    /// Número da API ou codinome de prévia.
    pub min_sdk: Option<String>,
    pub target_sdk: Option<String>,
    /// Nome completo da primeira Activity ou alias habilitado com `MAIN` e
    /// `LAUNCHER`. Componentes com `android:enabled="false"` não são
    /// resolvidos pelo PackageManager.
    pub launcher_activity: Option<String>,
    /// Quantidade de `<activity>` e `<activity-alias>` declaradas.
    pub activities: usize,
    /// Fully qualified Activity and alias declarations. Resolution and launch
    /// authorization depend on the session and are outside static inspection.
    pub activity_declarations: Vec<ActivityDeclaration>,
    /// Nomes de `<uses-permission>`, na ordem do manifesto.
    pub permissions: Vec<String>,
    pub shared_user_id: Option<String>,
    /// Valores de `android:process` na aplicação e nos componentes.
    pub processes: Vec<String>,
    pub services: usize,
    pub providers: usize,
    pub receivers: usize,
    /// Raw attributes that become `ApplicationInfo` (AET-169 G6).
    pub(super) declared: Declared,
}

/// Raw attributes of the elements the r1 `ParsingPackageUtils` turns into
/// `ApplicationInfo`, kept as declared so the package authority applies the
/// r1 defaults itself. Elements that change an answer but are not modelled
/// yet are named in `unmodelled`, so a derivation refuses them instead of
/// answering as if they were absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Declared {
    pub(super) manifest: Vec<Attribute>,
    pub(super) application: Option<Vec<Attribute>>,
    /// Only an unambiguous, direct launcher whose children are filters and
    /// whose MAIN/LAUNCHER filter has no data. Inventory still records the
    /// first candidate in other cases.
    pub(super) launcher: Option<Vec<Attribute>>,
    /// Export policy belongs to the alias, theme and launch policy to
    /// its earlier, direct target. Keep only the selected pair.
    pub(super) launcher_alias: Option<(Vec<Attribute>, Vec<Attribute>)>,
    /// Direct activities by declaration index. Explicit resolution only.
    pub(super) explicit_activities: Vec<(usize, Vec<Attribute>)>,
    /// The same for the aliases that are not the launcher.
    pub(super) aliases: Vec<(usize, Vec<Attribute>)>,
    /// The last `<supports-screens>`: r1 overwrites on each one.
    pub(super) supports_screens: Option<Vec<Attribute>>,
    /// Every `<profileable>` under `<application>`; r1 combines them.
    pub(super) profileable: Vec<Vec<Attribute>>,
    /// `<meta-data>` under `<application>`: only `GET_META_DATA` answers
    /// depend on it.
    pub(super) application_metadata: Vec<Vec<Attribute>>,
    /// `<meta-data>` of each activity or alias, by declaration index.
    pub(super) activity_metadata: Vec<Vec<Vec<Attribute>>>,
    /// Exact search metadata, aligned with the parsed activity declarations.
    /// An absent projection cannot establish the absence of a searchable.
    pub(super) search: Option<SearchDeclarations>,
    pub(super) has_migration: bool,
    pub(super) has_processes: bool,
    /// `<property>` under `<application>`.
    pub(super) application_properties: Vec<Vec<Attribute>>,
    pub(super) requested_java_libraries: Vec<Vec<Attribute>>,
    pub(super) provided_java_libraries: Vec<Vec<Attribute>>,
    /// `<uses-native-library>`, of libraries that a vendor makes public.
    pub(super) native_libraries: Vec<Vec<Attribute>>,
    pub(super) auto_verify: bool,
    pub(super) permission_trees: Vec<Vec<Attribute>>,
    pub(super) partially_direct_boot_aware: bool,
    pub(super) component_properties: bool,
    pub(super) provider_filter: bool,
    /// Enabled activities and aliases a MAIN and LAUNCHER query returns.
    pub(super) launchers: usize,
    /// A MAIN and LAUNCHER filter with a label, icon, priority or any other
    /// attribute that `ResolveInfo` copies from the filter.
    pub(super) launcher_filter_described: bool,
    /// The action names in the filters of every activity and alias, also of
    /// disabled ones. `None` stands for one that is not a literal.
    pub(super) activity_actions: Vec<Option<String>>,
    /// Every filter of every activity and alias, in manifest order.
    pub(super) activity_filters: Vec<super::intent_filter::ActivityFilter>,
    /// Any activity filter in the INFO category.
    pub(super) info_category: bool,
    /// Only unambiguous literal names. Missing entries prevent a negative lookup.
    pub(super) service_names: Vec<String>,
    /// Every declared service, in manifest order.
    pub(super) private_services: Vec<ServiceDeclaration>,
    /// Every declared receiver, in manifest order, in the same shape.
    pub(super) private_receivers: Vec<ServiceDeclaration>,
    /// Every declared provider, in manifest order.
    pub(super) private_providers: Vec<ProviderDeclaration>,
    /// What the app turned on or off itself. No manifest declares it.
    pub(super) states: super::app_info::ComponentStates,
    /// `<uses-permission>`, `<uses-permission-sdk-23>` and
    /// `<uses-permission-sdk-m>`, in manifest order, with the tag.
    pub(super) uses_permissions: Vec<(String, Vec<Attribute>)>,
    /// `<permission>` declarations.
    pub(super) permissions: Vec<Vec<Attribute>>,
    /// `<uses-configuration>` declarations under `<manifest>`.
    pub(super) uses_configurations: Vec<Vec<Attribute>>,
    /// `<uses-feature>` declarations directly under `<manifest>`.
    pub(super) uses_features: Vec<Vec<Attribute>>,
    /// `<feature-group>` declarations under `<manifest>`.
    pub(super) feature_groups: Vec<FeatureGroupDeclaration>,
    /// Unexpected child elements inside `<uses-configuration>` or `<uses-feature>`.
    pub(super) config_unmodelled: bool,
    pub(super) queries: super::visibility::Queries,
    /// The themes in use that are translucent or floating.
    see_through: Vec<u32>,
    pub(super) unmodelled: Vec<String>,
}

/// One `<feature-group>` under `<manifest>` with its `<uses-feature>` entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct FeatureGroupDeclaration {
    pub(super) features: Vec<Vec<Attribute>>,
    pub(super) other_child: bool,
}

/// Literal Java shared-library request from an application manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UsesJavaLibrary {
    pub(crate) name: String,
    pub(crate) required: bool,
}

fn library_name(attributes: &[Attribute]) -> io::Result<String> {
    let Some(Value::Str(name)) = find(attributes, NAME) else {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "nome literal de biblioteca Java ausente",
        ));
    };
    if name.is_empty()
        || name.len() > 255
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "nome de biblioteca Java fora do perfil",
        ));
    }
    Ok(name.clone())
}

impl Manifest {
    pub(crate) fn has_requested_java_libraries(&self) -> bool {
        !self.declared.requested_java_libraries.is_empty()
    }

    /// ParsingPackageUtils defaults required to true and upgrades a duplicate
    /// optional declaration to required. Preserve first declaration order.
    pub(super) fn requested_java_libraries(&self) -> io::Result<Vec<UsesJavaLibrary>> {
        let mut result: Vec<UsesJavaLibrary> = Vec::new();
        for attributes in &self.declared.requested_java_libraries {
            let name = library_name(attributes)?;
            let required = match find(attributes, REQUIRED) {
                None => true,
                Some(Value::Bool(required)) => *required,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "atributo required de biblioteca Java inválido",
                    ));
                }
            };
            let count = 1 + usize::from(find(attributes, REQUIRED).is_some());
            if attributes.len() != count {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "atributos de biblioteca Java não modelados",
                ));
            }
            if let Some(existing) = result.iter_mut().find(|entry| entry.name == name) {
                existing.required |= required;
            } else {
                result.push(UsesJavaLibrary { name, required });
            }
        }
        Ok(result)
    }

    pub(super) fn provided_java_library_names(&self) -> io::Result<Vec<String>> {
        self.declared
            .provided_java_libraries
            .iter()
            .map(|attributes| {
                if attributes.len() != 1 {
                    return Err(io::ErrorKind::Unsupported.into());
                }
                library_name(attributes)
            })
            .collect()
    }
}

/// `android:name` and `android:value` of a `<meta-data>`.
const METADATA_VALUE: u32 = 0x0101_0024;

fn values(metadata: &mut [Attribute]) -> impl Iterator<Item = &mut Attribute> {
    (metadata.iter_mut()).filter(|attribute| {
        [Some(METADATA_VALUE), Some(NAME.id)].contains(&attribute.resource_id)
    })
}

impl Declared {
    /// The service or receiver whose children are being read.
    fn last_of(&mut self, tag: &str) -> Option<&mut ServiceDeclaration> {
        match tag {
            "service" => self.private_services.last_mut(),
            "receiver" => self.private_receivers.last_mut(),
            _ => None,
        }
    }

    /// `android:enabled` of a component, `android:authorities` of a provider
    /// and `android:value` of a metadata, when the manifest names a resource.
    fn component_references(&mut self) -> impl Iterator<Item = &mut Attribute> {
        let services = (self.private_services.iter_mut())
            .chain(&mut self.private_receivers)
            .map(|item| (&mut item.attributes, &mut item.metadata));
        let providers = (self.private_providers.iter_mut())
            .map(|item| (&mut item.attributes, &mut item.metadata));
        services
            .chain(providers)
            .flat_map(|(attributes, metadata)| {
                let named = attributes.iter_mut().filter(|attribute| {
                    attribute.resource_id == Some(ENABLED.id)
                        || attribute.resource_id == Some(AUTHORITIES.id)
                });
                named.chain(metadata.iter_mut().flat_map(|item| values(item)))
            })
            .chain(
                self.activity_metadata
                    .iter_mut()
                    .flatten()
                    .flat_map(|item| values(item)),
            )
            .chain(
                self.application_metadata
                    .iter_mut()
                    .flat_map(|item| values(item)),
            )
            .filter(|attribute| matches!(attribute.value, Value::Reference(_)))
    }

    /// Themes of the package itself. One of the platform needs no table.
    fn own_themes(&self) -> Vec<u32> {
        let mut themes: Vec<u32> = (self.explicit_activities.iter())
            .chain(&self.aliases)
            .map(|(_, attributes)| attributes)
            .chain(&self.launcher)
            .chain(self.launcher_alias.iter().map(|(_, target)| target))
            .chain(&self.application)
            .filter_map(|attributes| {
                attributes.iter().find_map(|attribute| match attribute.value {
                    Value::Reference(id) if attribute.resource_id == Some(super::app_info::THEME.id) => Some(id),
                    _ => None,
                })
            })
            .collect();
        themes.sort_unstable();
        themes.dedup();
        themes
    }

    /// Whether an Activity with `theme` leaves the one below on screen.
    pub(super) fn is_see_through(&self, theme: u32) -> bool {
        self.see_through.contains(&theme) || super::theme::see_through(&[], theme)
    }

    pub(super) fn needs_resources(&mut self) -> bool {
        self.has_component_references() || self.own_themes().iter().any(|id| id >> 24 != 1)
    }

    pub(super) fn has_component_references(&mut self) -> bool {
        self.component_references().next().is_some()
    }

    /// Whether any `<provider>` carries a resource reference in
    /// `android:authorities` or `android:enabled`.
    #[cfg(feature = "keystore")]
    pub(super) fn has_provider_references(&self) -> bool {
        self.private_providers
            .iter()
            .flat_map(|item| &item.attributes)
            .any(|attribute| {
                (attribute.resource_id == Some(ENABLED.id)
                    || attribute.resource_id == Some(AUTHORITIES.id))
                    && matches!(attribute.value, Value::Reference(_))
            })
    }

    /// Give each of them its value when the package has a single, unqualified
    /// one, which no configuration changes: `getNonConfigurationString`. Any
    /// other stays a reference, refused when it is needed.
    pub(super) fn resolve_components(&mut self, table: &[u8]) {
        self.see_through = self.own_themes();
        (self.see_through).retain(|&theme| super::theme::see_through(table, theme));
        const TYPE_STRING: u8 = 0x03;
        const TYPE_FLOAT: u8 = 0x04;
        const TYPE_FIRST_INT: u8 = 0x10;
        const TYPE_LAST_INT: u8 = 0x1f;
        const TYPE_INT_BOOLEAN: u8 = 0x12;
        for attribute in self.component_references() {
            let Value::Reference(id) = attribute.value else {
                continue;
            };
            let mut found = Vec::new();
            let read = super::resource_table::lookup(table, id, |config, kind, data| {
                found.push((config[4..].iter().all(|b| *b == 0), kind, data));
                Ok(())
            });
            let (Ok(strings), [(true, kind, data)]) = (read, &found[..]) else {
                continue;
            };
            let flag = attribute.resource_id == Some(ENABLED.id);
            let metadata = attribute.resource_id == Some(METADATA_VALUE);
            match *kind {
                TYPE_INT_BOOLEAN if metadata => attribute.value = Value::Bool(*data != 0),
                TYPE_FLOAT if metadata => attribute.value = Value::FloatBits(*data),
                TYPE_FIRST_INT..=TYPE_LAST_INT if metadata => {
                    attribute.value = Value::Int(i64::from(*data));
                }
                TYPE_INT_BOOLEAN if flag => attribute.value = Value::Bool(*data != 0),
                TYPE_STRING if !flag => {
                    if let Ok(text) = strings.get(*data) {
                        attribute.value = Value::Str(text);
                    }
                }
                _ => {}
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ServiceDeclaration {
    pub(super) attributes: Vec<Attribute>,
    pub(super) metadata: Vec<Vec<Attribute>>,
    /// An intent filter exports a service that does not say otherwise.
    pub(super) filters: Vec<ServiceFilter>,
}

/// One `<intent-filter>` of a service or receiver.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ServiceFilter {
    pub(super) actions: Vec<String>,
    pub(super) categories: Vec<String>,
    /// Data or a type, which no Intent is compared with yet.
    pub(super) data: bool,
    /// What `ResolveInfo` copies from the filter.
    pub(super) priority: i32,
    pub(super) order: i32,
    pub(super) label: Option<Value>,
    pub(super) icon: u32,
    /// One of those with a value that has no model.
    pub(super) unmodelled: bool,
}

impl ServiceFilter {
    /// `ParsedIntentInfoUtils.parseIntentInfo`. The device does not use round
    /// icons, and no service or receiver verifies a link.
    fn new(attributes: &[Attribute]) -> Self {
        let mut filter = Self::default();
        for attribute in attributes {
            match (attribute.resource_id, &attribute.value) {
                (Some(0x0101_001c), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.priority = *n as i32;
                }
                (Some(0x0101_01ea), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.order = *n as i32;
                }
                (Some(0x0101_0001), value @ (Value::Reference(_) | Value::Str(_))) => {
                    filter.label = Some(value.clone());
                }
                (Some(0x0101_0002), Value::Reference(id)) => filter.icon = *id,
                (Some(0x0101_001c | 0x0101_01ea | 0x0101_0001 | 0x0101_0002), _) => {
                    filter.unmodelled = true;
                }
                _ => {}
            }
        }
        filter
    }
}

impl ServiceDeclaration {
    /// `IntentFilter.match` for an Intent without data or type.
    pub(super) fn accepts(&self, action: Option<&str>, categories: &[String]) -> bool {
        self.accepted(action, categories).is_some()
    }

    /// The first filter that matches. r1 answers a component only once.
    pub(super) fn accepted(
        &self,
        action: Option<&str>,
        categories: &[String],
    ) -> Option<&ServiceFilter> {
        self.filters.iter().find(|filter| {
            !filter.data
                && action.is_none_or(|action| filter.actions.iter().any(|a| a == action))
                && categories.iter().all(|c| filter.categories.contains(c))
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ProviderDeclaration {
    pub(super) attributes: Vec<Attribute>,
    pub(super) metadata: Vec<Vec<Attribute>>,
    /// `<grant-uri-permission>` and `<path-permission>`, in this order.
    pub(super) grants: Vec<Vec<Attribute>>,
    pub(super) paths: Vec<Vec<Attribute>>,
    /// A child that the projection refuses. Filters are answered apart.
    pub(super) other_children: bool,
}

/// `<manifest>` and `<application>` children that would change a package
/// answer and have no model here yet.
const UNMODELLED: &[(&str, &str)] = &[
    ("manifest", "uses-split"),
    ("manifest", "uses-sdk-library"),
    ("application", "uses-static-library"),
    ("application", "uses-sdk-library"),
    ("application", "static-library"),
    ("application", "sdk-library"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityDeclaration {
    pub name: String,
    pub is_alias: bool,
    /// Falso só para `android:enabled="false"` literal.
    pub enabled: bool,
    /// Activity alvo de um alias, com nome completo.
    pub target_activity: Option<String>,
}

pub(super) fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    parse_as(bytes, false, None)
}

/// The `framework-res.apk` manifest: the one package whose name, `android`,
/// has no separator. r1 `ParsingPackageUtils.parseBaseApk` exempts exactly
/// that name; an admitted app never gets this exemption.
#[cfg(any(test, feature = "keystore"))]
pub(super) fn parse_platform(bytes: &[u8]) -> Result<Manifest, String> {
    let manifest = parse_as(bytes, true, None)?;
    if manifest.package != "android" {
        return Err(format!(
            "`{}` is not the platform package",
            manifest.package
        ));
    }
    Ok(manifest)
}

/// Capture the single provider only for the image package that needs it.
pub(super) fn with_provider(bytes: &[u8]) -> Result<(Manifest, Vec<Attribute>), String> {
    let mut provider = Vec::new();
    let manifest = parse_as(bytes, false, Some(&mut provider))?;
    if manifest.providers != 1 {
        return Err("esperado um único provedor".into());
    }
    Ok((manifest, provider))
}

/// Only earlier plain activities are eligible. The package authority
/// checks uniqueness against the complete inventory before use.
fn alias_pair(
    package: Option<&str>,
    alias: Option<&[Attribute]>,
    targets: &[&[Attribute]],
) -> Option<(Vec<Attribute>, Vec<Attribute>)> {
    let package = package?;
    let alias = alias?;
    let name = qualify(package, &string(alias, TARGET_ACTIVITY)?);
    let target = targets.iter().find(
        |attrs| matches!(find(attrs, NAME), Some(Value::Str(raw)) if qualify(package,raw) == name),
    )?;
    Some((alias.to_vec(), target.to_vec()))
}

fn parse_as(
    bytes: &[u8],
    platform: bool,
    mut provider: Option<&mut Vec<Attribute>>,
) -> Result<Manifest, String> {
    let capture_provider = provider.is_some();
    let events = axml::parse(bytes)?;
    let mut manifest = Manifest::default();
    let mut package = None;
    let mut stack: Vec<String> = Vec::new();
    let mut activity: Option<ActivityDeclaration> = None;
    let mut activity_search = SearchMetadata::empty();
    let mut activity_metadata = Vec::new();
    let mut activity_is_launcher = false;
    let mut launcher_attrs = None;
    let mut explicit_attrs = None;
    let mut filtered = false;
    let mut activity_exported = false;
    // Borrow candidates from the parsed AXML only until launcher selection.
    let mut targets: Vec<&[Attribute]> = Vec::new();
    let mut explicit_action = false;
    let mut filter_data = false;
    let mut filter_ranked = false;
    let mut filter = (false, false);
    let mut described = false;

    for event in &events {
        match event {
            Event::Start { name, attributes } => {
                if stack.len() >= MAX_DEPTH {
                    return Err(format!("XML com mais de {MAX_DEPTH} níveis"));
                }
                let parent = stack.last().map(String::as_str);
                // ParsedMainComponentUtils reads this on each concrete component.
                // An alias uses NOT_SET and cannot independently set the bit.
                if stack.len() == 2
                    && parent == Some("application")
                    && matches!(
                        name.as_str(),
                        "activity" | "receiver" | "service" | "provider"
                    )
                {
                    match find(attributes, DIRECT_BOOT_AWARE) {
                        Some(Value::Bool(value)) => {
                            manifest.declared.partially_direct_boot_aware |= value
                        }
                        Some(Value::Int(value)) => {
                            manifest.declared.partially_direct_boot_aware |= *value != 0
                        }
                        Some(_) => manifest
                            .declared
                            .unmodelled
                            .push(format!("<{name}> android:directBootAware")),
                        None => {}
                    }
                }
                if stack.get(2).is_some_and(|s| s == "provider") && !capture_provider {
                    if stack.len() == 3 && name == "intent-filter" {
                        manifest.declared.provider_filter = true;
                    }
                    if let Some(declaration) = manifest.declared.private_providers.last_mut() {
                        let list = match name.as_str() {
                            _ if stack.len() != 3 => None,
                            "meta-data" => Some(&mut declaration.metadata),
                            "grant-uri-permission" => Some(&mut declaration.grants),
                            "path-permission" => Some(&mut declaration.paths),
                            _ => None,
                        };
                        let filter = name == "intent-filter"
                            || stack.get(3).is_some_and(|tag| tag == "intent-filter");
                        if let Some(list) = list {
                            list.push(attributes.clone());
                        } else if !filter {
                            declaration.other_children = true;
                        }
                    }
                }
                if stack.len() == 3
                    && let Some(service) = parent.and_then(|tag| manifest.declared.last_of(tag))
                {
                    match name.as_str() {
                        "meta-data" => service.metadata.push(attributes.clone()),
                        "intent-filter" => {
                            service.filters.push(ServiceFilter::new(attributes));
                        }
                        _ => {}
                    }
                }
                if stack.len() == 4
                    && parent == Some("intent-filter")
                    && let Some(filter) = (manifest.declared.last_of(&stack[2]))
                        .and_then(|service| service.filters.last_mut())
                {
                    match name.as_str() {
                        "action" => filter.actions.extend(string(attributes, NAME)),
                        "category" => filter.categories.extend(string(attributes, NAME)),
                        _ => filter.data = true,
                    }
                }
                if activity.is_some() {
                    // Intent filters do not change ActivityInfo, and makeAlias
                    // does not inherit them. No URI matching or implicit routing.
                    let simple = match (stack.len(), parent, name.as_str()) {
                        (3, Some("activity" | "activity-alias"), "intent-filter") => {
                            explicit_action = false;
                            filter_data = false;
                            // A label or icon describes the match. Priority and
                            // order rank the matches of this filter alone, and an
                            // explicit launch reads no filter.
                            filter_ranked = attributes.iter().any(|a| {
                                matches!(a.name.as_str(), "priority" | "order")
                                    || matches!(a.resource_id, Some(0x0101_001c))
                            });
                            true
                        }
                        (3, Some("activity" | "activity-alias"), "meta-data") => {
                            activity_metadata.push(attributes.clone());
                            true
                        }
                        (4, Some("intent-filter"), "action" | "category") => {
                            explicit_action |= name == "action";
                            attributes.len() == 1 && string(attributes, NAME).is_some()
                        }
                        (4, Some("intent-filter"), "data") => {
                            // Data declarations do not participate in an explicit
                            // same-UID launch. URI grants and matching stay separate.
                            filter_data = true;
                            !attributes.is_empty()
                        }
                        _ => false,
                    };
                    if !simple {
                        explicit_attrs = None;
                        launcher_attrs = None;
                    }
                }
                if stack.get(1).is_some_and(|tag| tag == "queries") {
                    let inside = &stack[2..];
                    manifest.declared.queries.read(inside, name, attributes)?;
                }
                match (parent, name.as_str()) {
                    (None, "manifest") => {
                        manifest.declared.manifest = attributes.clone();
                        package = plain(attributes, "package");
                        manifest.split = plain(attributes, "split");
                        manifest.version_code = int(attributes, VERSION_CODE);
                        manifest.version_name = string(attributes, VERSION_NAME);
                        manifest.shared_user_id = string(attributes, SHARED_USER_ID);
                    }
                    (Some("manifest"), "uses-permission") => {
                        if let Some(permission) = string(attributes, NAME) {
                            manifest.permissions.push(permission);
                        }
                        manifest
                            .declared
                            .uses_permissions
                            .push((name.clone(), attributes.clone()));
                    }
                    (Some("manifest"), "uses-permission-sdk-23" | "uses-permission-sdk-m") => {
                        manifest
                            .declared
                            .uses_permissions
                            .push((name.clone(), attributes.clone()));
                    }
                    (Some("manifest"), "uses-configuration") if stack.len() == 1 => {
                        manifest
                            .declared
                            .uses_configurations
                            .push(attributes.clone());
                    }
                    (Some("manifest"), "uses-feature") if stack.len() == 1 => {
                        manifest.declared.uses_features.push(attributes.clone());
                    }
                    (Some("manifest"), "feature-group") if stack.len() == 1 => {
                        manifest
                            .declared
                            .feature_groups
                            .push(FeatureGroupDeclaration::default());
                    }
                    (Some("feature-group"), "uses-feature") if stack.len() == 2 => {
                        if let Some(group) = manifest.declared.feature_groups.last_mut() {
                            group.features.push(attributes.clone());
                        }
                    }
                    (Some("feature-group"), _) if stack.len() == 2 => {
                        if let Some(group) = manifest.declared.feature_groups.last_mut() {
                            group.other_child = true;
                        }
                    }
                    (Some("uses-configuration" | "uses-feature"), _) => {
                        manifest.declared.config_unmodelled = true;
                    }
                    (Some("manifest"), "original-package" | "adopt-permissions")
                        if stack.len() == 1 =>
                    {
                        manifest.declared.has_migration = true;
                    }
                    (Some("manifest"), "permission-tree") => {
                        manifest
                            .declared
                            .permission_trees
                            .push(attributes.clone());
                    }
                    (Some("manifest"), "permission") => {
                        manifest.declared.permissions.push(attributes.clone());
                    }
                    (
                        Some(
                            "uses-permission" | "uses-permission-sdk-23" | "uses-permission-sdk-m",
                        ),
                        child,
                    ) if stack.len() == 2 => {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<uses-permission>/<{child}>"));
                    }
                    (
                        Some("service" | "provider" | "activity" | "activity-alias" | "receiver"),
                        "property",
                    ) if stack.len() == 3 => {
                        manifest.declared.component_properties = true;
                    }
                    (Some("manifest"), "application") => {
                        if manifest.declared.application.is_some() {
                            return Err("mais de um <application>".into());
                        }
                        manifest.declared.application = Some(attributes.clone());
                        manifest.declared.search = Some(SearchDeclarations {
                            application: SearchMetadata::empty(),
                            activities: Vec::new(),
                        });
                        manifest.processes.extend(process(attributes));
                    }
                    (Some("manifest"), "supports-screens") => {
                        manifest.declared.supports_screens = Some(attributes.clone());
                    }
                    (Some("application"), "meta-data") if stack.len() == 2 => {
                        manifest
                            .declared
                            .application_metadata
                            .push(attributes.clone());
                        manifest
                            .declared
                            .search
                            .as_mut()
                            .ok_or("metadata sem aplicação")?
                            .application
                            .observe(attributes);
                    }
                    (Some("application"), "uses-library") if stack.len() == 2 => {
                        manifest
                            .declared
                            .requested_java_libraries
                            .push(attributes.clone());
                    }
                    (Some("application"), "uses-native-library") if stack.len() == 2 => {
                        manifest.declared.native_libraries.push(attributes.clone());
                    }
                    (Some("application"), "library") if stack.len() == 2 => {
                        manifest
                            .declared
                            .provided_java_libraries
                            .push(attributes.clone());
                    }
                    (Some("application"), "processes") if stack.len() == 2 => {
                        manifest.declared.has_processes = true;
                    }
                    (Some("application"), "property") if stack.len() == 2 => {
                        manifest
                            .declared
                            .application_properties
                            .push(attributes.clone());
                    }
                    (Some("uses-library" | "library"), child) if stack.len() == 3 => {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<shared-library>/<{child}>"));
                    }
                    (Some("application"), "profileable") if stack.len() == 2 => {
                        manifest.declared.profileable.push(attributes.clone());
                    }
                    (Some(parent @ ("manifest" | "application")), child)
                        if stack.len() == 1 + usize::from(parent == "application")
                            && UNMODELLED.contains(&(parent, child)) =>
                    {
                        manifest
                            .declared
                            .unmodelled
                            .push(format!("<{parent}>/<{child}>"));
                    }
                    (Some("application"), "service" | "provider" | "receiver")
                        if stack.len() == 2 =>
                    {
                        manifest.processes.extend(process(attributes));
                        match name.as_str() {
                            "service" => {
                                manifest.services += 1;
                                manifest.declared.private_services.push(ServiceDeclaration {
                                    attributes: attributes.clone(),
                                    ..Default::default()
                                });
                                let mut names = attributes
                                    .iter()
                                    .filter_map(|a| find(std::slice::from_ref(a), NAME));
                                if let (Some(Value::Str(name)), None) = (names.next(), names.next())
                                    && !name.is_empty()
                                {
                                    manifest.declared.service_names.push(name.clone());
                                }
                            }
                            "provider" => {
                                manifest.providers += 1;
                                if !capture_provider {
                                    manifest
                                        .declared
                                        .private_providers
                                        .push(ProviderDeclaration {
                                            attributes: attributes.clone(),
                                            ..Default::default()
                                        });
                                }
                                if let Some(out) = provider.take() {
                                    out.clone_from(attributes);
                                }
                            }
                            _ => {
                                manifest.receivers += 1;
                                (manifest.declared.private_receivers).push(ServiceDeclaration {
                                    attributes: attributes.clone(),
                                    ..Default::default()
                                });
                            }
                        }
                    }
                    (Some("provider"), _) if capture_provider && stack.len() == 3 => {
                        return Err("filho de provider não suportado".into());
                    }
                    (None, other) => return Err(format!("raiz `{other}`; esperado `manifest`")),
                    (Some("manifest"), "uses-sdk") => {
                        manifest.min_sdk = sdk(attributes, MIN_SDK);
                        manifest.target_sdk = sdk(attributes, TARGET_SDK);
                    }
                    (Some("application"), "activity" | "activity-alias") if stack.len() == 2 => {
                        let name_attr = string(attributes, NAME)
                            .ok_or_else(|| format!("<{name}> sem android:name"))?;
                        manifest.processes.extend(process(attributes));
                        activity = Some(ActivityDeclaration {
                            name: name_attr,
                            is_alias: name == "activity-alias",
                            enabled: !matches!(find(attributes, ENABLED), Some(Value::Bool(false))),
                            target_activity: string(attributes, TARGET_ACTIVITY),
                        });
                        activity_search = SearchMetadata::empty();
                        activity_metadata = Vec::new();
                        activity_is_launcher = false;
                        launcher_attrs = Some(attributes);
                        explicit_attrs = Some(attributes);
                        filtered = false;
                        // Read only for a filter, which exports by default.
                        activity_exported = !matches!(
                            find(attributes, EXPORTED),
                            Some(Value::Bool(false) | Value::Int(0))
                        );
                    }
                    (Some("activity" | "activity-alias"), "meta-data") if stack.len() == 3 => {
                        activity_search.observe(attributes);
                    }
                    (Some("activity" | "activity-alias"), "intent-filter") if stack.len() == 3 => {
                        let auto = AndroidAttr {
                            name: "autoVerify",
                            id: 0x0101_04ee,
                        };
                        manifest.declared.auto_verify |= !matches!(
                            find(attributes, auto),
                            None | Some(Value::Bool(false) | Value::Int(0))
                        );
                        filter = (false, false);
                        const PRIORITY: u32 = 0x0101_001c;
                        manifest.declared.activity_filters.push(
                            super::intent_filter::ActivityFilter {
                                activity: manifest.activity_declarations.len(),
                                exported: activity_exported,
                                narrowed: (attributes.iter())
                                    .any(|a| a.resource_id == Some(PRIORITY)),
                                ..Default::default()
                            },
                        );
                        described = attributes
                            .iter()
                            .any(|a| find(std::slice::from_ref(a), auto).is_none());
                    }
                    (Some("intent-filter"), "action") if stack.len() == 4 => {
                        let action = string(attributes, NAME);
                        if activity.is_some()
                            && let Some(filter) = manifest.declared.activity_filters.last_mut()
                        {
                            filter.actions.extend(action.clone());
                        }
                        filter.0 |= action.as_deref() == Some(ACTION_MAIN);
                        if activity.is_some()
                            && !manifest.declared.activity_actions.contains(&action)
                        {
                            manifest.declared.activity_actions.push(action);
                        }
                    }
                    (Some("intent-filter"), "category") if stack.len() == 4 => {
                        let category = string(attributes, NAME);
                        if activity.is_some()
                            && let Some(filter) = manifest.declared.activity_filters.last_mut()
                        {
                            filter.categories.extend(category.clone());
                        }
                        filter.1 |= category.as_deref() == Some(CATEGORY_LAUNCHER);
                        manifest.declared.info_category |=
                            category.as_deref() == Some(CATEGORY_INFO);
                    }
                    (Some("intent-filter"), "data") if stack.len() == 4 && activity.is_some() => {
                        if let Some(filter) = manifest.declared.activity_filters.last_mut() {
                            filter.add_data(attributes);
                        }
                    }
                    _ => {}
                }
                stack.push(name.clone());
            }
            Event::End { name } => {
                if stack.pop().as_deref() != Some(name.as_str()) {
                    return Err(format!("fechamento de `{name}` fora de ordem"));
                }
                if name == "intent-filter"
                    && stack.len() == 3
                    && matches!(stack[2].as_str(), "activity" | "activity-alias")
                {
                    // r1 warns of a filter without actions and goes on as if it
                    // was not there (ParsedMainComponentUtils).
                    filtered |= explicit_action;
                    if !explicit_action {
                        manifest.declared.activity_filters.pop();
                    }
                }
                match name.as_str() {
                    "intent-filter" if stack.len() == 3 && filter == (true, true) => {
                        activity_is_launcher = true;
                        manifest.declared.launcher_filter_described |= described;
                        // MAIN without data does not match a filter with it.
                        if filter_data || filter_ranked {
                            launcher_attrs = None;
                        }
                    }
                    "activity" | "activity-alias" if stack.len() == 2 => {
                        if let Some(declaration) = activity.take() {
                            manifest.declared.launchers +=
                                usize::from(activity_is_launcher && declaration.enabled);
                            // getLaunchIntentForPackage takes the first of equal
                            // matches. Another entry is a component of its own.
                            let selected = activity_is_launcher
                                && declaration.enabled
                                && manifest.launcher_activity.is_none();
                            if selected {
                                manifest.launcher_activity = Some(declaration.name.clone());
                                if declaration.is_alias {
                                    manifest.declared.launcher_alias = alias_pair(
                                        package.as_deref(),
                                        launcher_attrs.map(Vec::as_slice),
                                        &targets,
                                    );
                                } else {
                                    manifest.declared.launcher = launcher_attrs.cloned();
                                }
                            }
                            let legacy_filtered = filtered
                                && manifest
                                    .target_sdk
                                    .as_deref()
                                    .and_then(|s| s.parse::<i32>().ok())
                                    .is_some_and(|sdk| sdk < 31);
                            if !selected
                                && let Some(attrs) = explicit_attrs
                                // Without filters it is private by default. Prior to API 31,
                                // an activity with intent-filters and omitted exported is legal.
                                && match find(attrs, EXPORTED) {
                                    Some(Value::Bool(_)) => true,
                                    None => !filtered || legacy_filtered,
                                    _ => false,
                                }
                            {
                                let kept = match declaration.is_alias {
                                    true => &mut manifest.declared.aliases,
                                    false => &mut manifest.declared.explicit_activities,
                                };
                                kept.push((manifest.activity_declarations.len(), attrs.clone()));
                            }
                            if !declaration.is_alias
                                && let Some(attrs) = launcher_attrs
                                && manifest.launcher_activity.is_none()
                            {
                                targets.push(attrs);
                            }
                            manifest.activity_declarations.push(declaration);
                            manifest
                                .declared
                                .activity_metadata
                                .push(std::mem::take(&mut activity_metadata));
                            manifest
                                .declared
                                .search
                                .as_mut()
                                .ok_or("atividade sem aplicação")?
                                .activities
                                .push(std::mem::replace(
                                    &mut activity_search,
                                    SearchMetadata::empty(),
                                ));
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
    if !(platform && manifest.package == "android") && !is_package_name(&manifest.package) {
        return Err(format!("nome de pacote inválido `{}`", manifest.package));
    }
    manifest.launcher_activity = manifest
        .launcher_activity
        .map(|name| qualify(&manifest.package, &name));
    for service in &mut manifest.declared.service_names {
        *service = qualify(&manifest.package, service);
    }
    for activity in &mut manifest.activity_declarations {
        activity.name = qualify(&manifest.package, &activity.name);
        activity.target_activity = activity
            .target_activity
            .take()
            .map(|name| qualify(&manifest.package, &name));
    }
    manifest.activities = manifest.activity_declarations.len();
    Ok(manifest)
}

/// Offline review of the pinned image, including service intent actions.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn review_product_apk(
    apk: &[u8],
    service_actions: &mut Vec<(String, String)>,
    properties: &mut Vec<String>,
    provider_actions: &mut Vec<String>,
) -> Result<String, String> {
    let xml = super::inspection::manifest_xml(apk).map_err(|e| e.message)?;
    let mut package = None;
    let mut stack = Vec::new();
    for event in axml::parse(&xml)? {
        match event {
            Event::Start { name, attributes } => {
                match name.as_str() {
                    "manifest" => package = plain(&attributes, "package"),
                    // The fixed list profile assumes the r1 default of
                    // profileable=true. Refuse resource indirection too.
                    "profileable"
                        if !matches!(
                            find(&attributes, ENABLED),
                            None | Some(Value::Bool(true))
                        ) =>
                    {
                        return Err("system package overrides profileable".into());
                    }
                    "action"
                        if stack == ["manifest", "application", "provider", "intent-filter"] =>
                    {
                        provider_actions
                            .push(string(&attributes, NAME).ok_or("unknown provider action")?);
                    }
                    "property" => {
                        properties.push(string(&attributes, NAME).ok_or("missing property name")?)
                    }
                    "action"
                        if stack == ["manifest", "application", "service", "intent-filter"] =>
                    {
                        service_actions.push((
                            package.clone().ok_or("missing package")?,
                            string(&attributes, NAME).ok_or("unknown service action")?,
                        ));
                    }
                    _ => {}
                }
                stack.push(name);
            }
            Event::End { name } => {
                if stack.pop() != Some(name) {
                    return Err("unbalanced element".into());
                }
            }
        }
    }
    if !stack.is_empty() {
        return Err("incomplete package".into());
    }
    package.ok_or_else(|| "missing package".into())
}

/// AconfigFlags.skipCurrentElement uses the qualified attribute name,
/// independently of the resource map. The pinned product projects none of
/// the four partition flag tables, so even a negated flag is unknown.
pub(super) fn unknown_feature_flag(attributes: &[Attribute]) -> bool {
    attributes
        .iter()
        .any(|a| a.namespace.as_deref() == Some(ANDROID_NS) && a.name == "featureFlag")
}

fn plain(attributes: &[Attribute], name: &str) -> Option<String> {
    attributes
        .iter()
        .find(|a| a.namespace.is_none() && a.name == name)
        .and_then(|a| match &a.value {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        })
}

pub(super) fn find(attributes: &[Attribute], attr: AndroidAttr) -> Option<&Value> {
    attributes
        .iter()
        .find(|a| match a.resource_id {
            Some(id) => id == attr.id,
            None => a.namespace.as_deref() == Some(ANDROID_NS) && a.name == attr.name,
        })
        .map(|a| &a.value)
}

impl Manifest {
    /// `ApkLite.isSplitRequired`.
    pub(crate) fn needs_splits(&self) -> bool {
        matches!(
            find(&self.declared.manifest, IS_SPLIT_REQUIRED),
            Some(Value::Bool(true))
        )
    }

    pub(crate) fn isolates_splits(&self) -> bool {
        matches!(
            find(&self.declared.manifest, ISOLATED_SPLITS),
            Some(Value::Bool(true))
        )
    }

    /// The types of split that this APK needs in the set, and those that it is.
    pub(crate) fn split_types(&self) -> [Vec<String>; 2] {
        [REQUIRED_SPLIT_TYPES, SPLIT_TYPES].map(|attr| {
            string(&self.declared.manifest, attr)
                .unwrap_or_default()
                .split(',')
                .map(|kind| kind.trim().to_owned())
                .filter(|kind| !kind.is_empty())
                .collect()
        })
    }

    pub(crate) fn revision(&self) -> i32 {
        int(&self.declared.manifest, REVISION_CODE)
            .and_then(|value| value.try_into().ok())
            .unwrap_or_default()
    }

    /// Components, which a split would add to those of the base APK.
    pub(crate) fn has_components(&self) -> bool {
        self.activities + self.services + self.providers + self.receivers != 0
    }

    /// Direct declarations, including SDK-qualified tags. Not effective grants.
    #[cfg(feature = "keystore")]
    pub(crate) fn declared_permission_names(&self) -> Vec<String> {
        self.declared
            .uses_permissions
            .iter()
            .filter_map(|(_, attrs)| string(attrs, NAME))
            .collect()
    }
}

fn string(attributes: &[Attribute], attr: AndroidAttr) -> Option<String> {
    match find(attributes, attr)? {
        Value::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// An empty name asks for the default process, as in r1 `buildProcessName`.
fn process(attributes: &[Attribute]) -> Option<String> {
    string(attributes, PROCESS).filter(|name| !name.is_empty())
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
pub(super) fn is_package_name(name: &str) -> bool {
    let segments: Vec<&str> = name.split('.').collect();
    segments.len() >= 2
        && segments.iter().all(|s| {
            let mut chars = s.chars();
            chars.next().is_some_and(|c| c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn qualifies_activity_names_like_android() {
        assert_eq!(qualify("dev.app", ".Main"), "dev.app.Main");
        assert_eq!(qualify("dev.app", "Main"), "dev.app.Main");
        assert_eq!(qualify("dev.app", "other.pkg.Main"), "other.pkg.Main");
    }

    #[test]
    fn search_metadata_is_projected_by_its_exact_name_and_component_scope() {
        use super::super::search::SearchLookup;

        let component = |name, children| {
            E(
                "activity",
                vec![("name", V::S(name)), ("exported", V::B(false))],
                children,
            )
        };
        let root = E(
            "manifest",
            vec![],
            vec![E(
                "application",
                vec![],
                vec![
                    E(
                        "meta-data",
                        vec![("name", V::S("unrelated.app")), ("value", V::B(true))],
                        vec![],
                    ),
                    component(".Plain", vec![]),
                    component(
                        ".SearchWithoutMetadata",
                        vec![E(
                            "intent-filter",
                            vec![],
                            vec![E(
                                "action",
                                vec![("name", V::S("android.intent.action.SEARCH"))],
                                vec![],
                            )],
                        )],
                    ),
                    component(
                        ".Searchable",
                        vec![E(
                            "meta-data",
                            vec![
                                ("name", V::S("android.app.searchable")),
                                ("resource", V::R(0x7f02_0000)),
                            ],
                            vec![],
                        )],
                    ),
                    component(
                        ".DefaultSearch",
                        vec![E(
                            "meta-data",
                            vec![
                                ("name", V::S("android.app.default_searchable")),
                                ("value", V::S(".Searchable")),
                            ],
                            vec![],
                        )],
                    ),
                    E(
                        "activity-alias",
                        vec![
                            ("name", V::S(".Alias")),
                            ("targetActivity", V::S(".Searchable")),
                            ("exported", V::B(false)),
                        ],
                        vec![],
                    ),
                    component(
                        ".Unknown",
                        vec![E(
                            "meta-data",
                            vec![("name", V::R(0x7f01_0000)), ("value", V::S(".Searchable"))],
                            vec![],
                        )],
                    ),
                    E(
                        "provider",
                        vec![
                            ("name", V::S(".Content")),
                            ("authorities", V::S("dev.search.data")),
                            ("exported", V::B(false)),
                        ],
                        vec![E(
                            "meta-data",
                            vec![
                                ("name", V::S("android.app.default_searchable")),
                                ("value", V::S(".Searchable")),
                            ],
                            vec![],
                        )],
                    ),
                ],
            )],
        );
        let manifest = parse(&compile(&root, "dev.search")).unwrap();
        assert!(!manifest.declared.application_metadata.is_empty());
        assert_eq!(manifest.activities, 6);
        let declarations = manifest.declared.search.as_ref().unwrap();
        for (class, expected) in [
            ("Plain", SearchLookup::NoSearchable),
            ("SearchWithoutMetadata", SearchLookup::NoSearchable),
            ("Searchable", SearchLookup::RequiresMetadata),
            ("DefaultSearch", SearchLookup::RequiresMetadata),
            ("Alias", SearchLookup::NoSearchable),
            ("Unknown", SearchLookup::Unknown),
            ("Missing", SearchLookup::MissingComponent),
        ] {
            assert_eq!(
                declarations.lookup(&manifest, &format!("dev.search.{class}")),
                expected,
                "{class}"
            );
        }
        assert!(Manifest::default().declared.search.is_none());
    }

    #[test]
    fn application_search_default_and_local_metadata_keep_distinct_scope() {
        use super::super::search::SearchLookup;

        let meta = |name, value| {
            E(
                "meta-data",
                vec![("name", V::S(name)), ("value", V::S(value))],
                vec![],
            )
        };
        let activity = |name, metadata| {
            E(
                "activity",
                vec![("name", V::S(name)), ("exported", V::B(false))],
                metadata,
            )
        };
        let root = E(
            "manifest",
            vec![],
            vec![E(
                "application",
                vec![],
                vec![
                    meta("android.app.default_searchable", ".Target"),
                    activity(
                        ".Target",
                        vec![E(
                            "meta-data",
                            vec![
                                ("name", V::S("android.app.searchable")),
                                ("resource", V::R(0x7f02_0000)),
                            ],
                            vec![],
                        )],
                    ),
                    activity(".Inherited", vec![]),
                    activity(
                        ".Deprecated",
                        vec![meta("android.app.default_searchable", "*")],
                    ),
                    activity(
                        ".Duplicate",
                        vec![
                            meta("android.app.default_searchable", ".Target"),
                            meta("android.app.default_searchable", ".Missing"),
                        ],
                    ),
                ],
            )],
        );
        let manifest = parse(&compile(&root, "dev.search")).unwrap();
        assert!(!manifest.declared.application_metadata.is_empty());
        let declarations = manifest.declared.search.as_ref().unwrap();
        assert_eq!(
            declarations.lookup(&manifest, "dev.search.Inherited"),
            SearchLookup::RequiresMetadata
        );
        assert_eq!(
            declarations.lookup(&manifest, "dev.search.Deprecated"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            declarations.lookup(&manifest, "dev.search.Duplicate"),
            SearchLookup::Unknown
        );
    }

    pub(in super::super) enum V {
        S(&'static str),
        B(bool),
        R(u32),
        I(u32),
    }

    // A tree element: name, android: attributes, children.
    pub(in super::super) struct E(
        pub(in super::super) &'static str,
        pub(in super::super) Vec<(&'static str, V)>,
        pub(in super::super) Vec<E>,
    );

    const IDS: [(&str, u32); 23] = [
        ("theme", 0x0101_0000),
        ("label", 0x0101_0001),
        ("launchMode", 0x0101_001d),
        ("screenOrientation", 0x0101_001e),
        ("mimeType", 0x0101_0026),
        ("scheme", 0x0101_0027),
        ("configChanges", 0x0101_001f),
        ("parentActivityName", 0x0101_03a7),
        ("icon", 0x0101_0002),
        ("exported", 0x0101_0010),
        ("name", 0x0101_0003),
        ("sharedUserId", 0x0101_000b),
        ("enabled", 0x0101_000e),
        ("process", 0x0101_0011),
        ("forceQueryable", 0x0101_0608),
        ("targetActivity", 0x0101_0202),
        ("versionCode", 0x0101_021b),
        ("authorities", 0x0101_0018),
        ("value", 0x0101_0024),
        ("resource", 0x0101_0025),
        ("targetSdkVersion", 0x0101_0270),
        ("directBootAware", 0x0101_0505),
        ("package", 0),
    ];

    // The attribute names of IDS lead the pool, so the resource map resolves
    // them by identifier, as aapt2 emits.
    pub(in super::super) fn compile(root: &E, package: &str) -> Vec<u8> {
        fn chunk(kind: u16, header: u16, body: &[u8]) -> Vec<u8> {
            let mut out = kind.to_le_bytes().to_vec();
            out.extend(header.to_le_bytes());
            out.extend(((8 + body.len()) as u32).to_le_bytes());
            out.extend(body);
            out
        }
        let mut pool: Vec<String> = IDS.iter().map(|(n, _)| n.to_string()).collect();
        pool.push(ANDROID_NS.into());
        let mut index = |s: &str, pool: &mut Vec<String>| -> u32 {
            match pool.iter().position(|p| p == s) {
                Some(i) => i as u32,
                None => {
                    pool.push(s.into());
                    (pool.len() - 1) as u32
                }
            }
        };
        let mut nodes = Vec::new();
        fn walk(
            e: &E,
            root: bool,
            package: &str,
            pool: &mut Vec<String>,
            index: &mut dyn FnMut(&str, &mut Vec<String>) -> u32,
            nodes: &mut Vec<Vec<u8>>,
        ) {
            let ns = index(ANDROID_NS, pool);
            let name = index(e.0, pool);
            let mut attrs = Vec::new();
            if root {
                let (key, value) = (index("package", pool), index(package, pool));
                attrs.push((u32::MAX, key, value, 0x03u8, value));
            }
            for (key, value) in &e.1 {
                let key = index(key, pool);
                let (raw, kind, data) = match value {
                    V::S(v) => {
                        let i = index(v, pool);
                        (i, 0x03, i)
                    }
                    V::R(id) => (u32::MAX, 0x01, *id),
                    V::I(n) => (u32::MAX, 0x10, *n),
                    V::B(b) => (u32::MAX, 0x12, if *b { u32::MAX } else { 0 }),
                };
                attrs.push((ns, key, raw, kind, data));
            }
            let mut body = vec![0u8; 8]; // line, comment
            body.extend(u32::MAX.to_le_bytes());
            body.extend(name.to_le_bytes());
            body.extend(20u16.to_le_bytes());
            body.extend(20u16.to_le_bytes());
            body.extend((attrs.len() as u16).to_le_bytes());
            body.extend([0u8; 6]);
            for (ns, key, raw, kind, data) in attrs {
                body.extend(ns.to_le_bytes());
                body.extend(key.to_le_bytes());
                body.extend(raw.to_le_bytes());
                body.extend(8u16.to_le_bytes());
                body.extend([0u8, kind]);
                body.extend(data.to_le_bytes());
            }
            nodes.push(chunk(0x0102, 16, &body));
            for child in &e.2 {
                walk(child, false, package, pool, index, nodes);
            }
            let mut end = vec![0u8; 8];
            end.extend(u32::MAX.to_le_bytes());
            end.extend(name.to_le_bytes());
            nodes.push(chunk(0x0103, 16, &end));
        }
        walk(root, true, package, &mut pool, &mut index, &mut nodes);
        let mut offsets = Vec::new();
        let mut data = Vec::new();
        for s in &pool {
            offsets.extend((data.len() as u32).to_le_bytes());
            data.extend([s.len() as u8, s.len() as u8]);
            data.extend(s.as_bytes());
            data.push(0);
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        let mut strings = (pool.len() as u32).to_le_bytes().to_vec();
        strings.extend(0u32.to_le_bytes());
        strings.extend((1u32 << 8).to_le_bytes());
        strings.extend((28 + offsets.len() as u32).to_le_bytes());
        strings.extend(0u32.to_le_bytes());
        strings.extend(&offsets);
        strings.extend(&data);
        let mut map = Vec::new();
        for (_, id) in &IDS[..IDS.len() - 1] {
            map.extend(id.to_le_bytes());
        }
        let mut body = chunk(0x0001, 28, &strings);
        body.extend(chunk(0x0180, 8, &map));
        for node in nodes {
            body.extend(node);
        }
        chunk(0x0003, 8, &body)
    }

    fn launcher(kind: &'static str, attrs: Vec<(&'static str, V)>) -> E {
        let filter = E(
            "intent-filter",
            vec![],
            vec![
                E("action", vec![("name", V::S(ACTION_MAIN))], vec![]),
                E("category", vec![("name", V::S(CATEGORY_LAUNCHER))], vec![]),
            ],
        );
        E(kind, attrs, vec![filter])
    }

    #[test]
    fn inventory_preserves_candidates_outside_the_direct_launcher_profile() {
        let main = || launcher("activity", vec![("name", V::S(".Main"))]);
        let read = |children| {
            let root = E("manifest", vec![], vec![E("application", vec![], children)]);
            parse(&compile(&root, "dev.app")).unwrap()
        };
        let single = read(vec![main()]).declared;
        assert!(single.launcher.is_some());
        assert_eq!(single.activity_actions, [Some(ACTION_MAIN.into())]);
        assert_eq!(
            (
                single.launchers,
                single.launcher_filter_described,
                single.info_category
            ),
            (1, false, false)
        );
        let mut named = main();
        named.2[0].1.push(("label", V::S("Other")));
        named.2[0]
            .2
            .push(E("category", vec![("name", V::S(CATEGORY_INFO))], vec![]));
        let named = read(vec![named]).declared;
        assert!(named.launcher_filter_described && named.info_category);
        let mut custom = main();
        custom.2.push(E("layout", vec![], vec![]));
        let manifest = read(vec![custom]);
        assert_eq!(manifest.launcher_activity.as_deref(), Some("dev.app.Main"));
        assert!(manifest.declared.launcher.is_none());
        // Priority ranks the matches of its own filter.
        let ranked = |at: usize| {
            let mut both = main();
            let mut view = E("intent-filter", vec![], vec![]);
            view.2
                .push(E("action", vec![("name", V::S("dev.VIEW"))], vec![]));
            both.2.push(view);
            both.2[at].1.push(("priority", V::I(999)));
            read(vec![both]).declared
        };
        assert!(ranked(0).launcher.is_none());
        assert!(ranked(1).launcher.is_some());
        // The first of two entries is the one getLaunchIntentForPackage
        // answers. The other stays an activity of its own.
        let manifest = read(vec![
            main(),
            launcher(
                "activity",
                vec![("name", V::S(".Other")), ("exported", V::B(true))],
            ),
        ]);
        assert_eq!(manifest.launcher_activity.as_deref(), Some("dev.app.Main"));
        let first = manifest.declared.launcher.as_ref().unwrap();
        assert_eq!(string(first, NAME).as_deref(), Some(".Main"));
        assert_eq!(manifest.declared.explicit_activities[0].0, 1);
        assert_eq!(manifest.declared.launchers, 2);
    }

    #[test]
    fn activity_attributes_override_the_defaults_of_the_application() {
        use crate::android::package::{app_info::launcher_info, parcel_info::ApplicationInfo};
        let mut app = ApplicationInfo {
            enabled: true,
            private_flags: 1 << 12,
            ..Default::default()
        };
        app.item.package_name = Some("dev.app".into());
        let read = |extra: Vec<(&'static str, V)>| {
            let mut attributes = vec![("name", V::S(".Main")), ("exported", V::B(true))];
            attributes.extend(extra);
            let main = launcher("activity", attributes);
            let root = E(
                "manifest",
                vec![],
                vec![E("application", vec![], vec![main])],
            );
            let manifest = parse(&compile(&root, "dev.app")).unwrap();
            launcher_info(&manifest, &app, false).unwrap()
        };
        let plain = read(vec![]);
        assert_eq!((plain.resize_mode, plain.private_flags), (1, 2));
        assert_eq!((plain.flags & 0x82, plain.max_recents), (0, 8));
        let set = read(vec![
            ("resizeableActivity", V::B(true)),
            ("enableOnBackInvokedCallback", V::B(true)),
            ("noHistory", V::B(true)),
            ("finishOnTaskLaunch", V::B(true)),
            ("supportsPictureInPicture", V::B(true)),
            ("autoRemoveFromRecents", V::B(true)),
            ("maxRecents", V::I(3)),
            ("directBootAware", V::B(true)),
            ("permission", V::S("dev.app.P")),
        ]);
        assert_eq!((set.resize_mode, set.private_flags), (2, 6));
        assert_eq!((set.flags & 0x82, set.max_recents), (0x82, 3));
        assert_eq!(
            (plain.flags & 0x40_2000, set.flags & 0x40_2000),
            (0, 0x40_2000)
        );
        assert!(set.component.direct_boot_aware);
        assert_eq!(set.permission.as_deref(), Some("dev.app.P"));
        let off = read(vec![
            ("resizeableActivity", V::B(false)),
            ("enableOnBackInvokedCallback", V::B(false)),
        ]);
        assert_eq!((off.resize_mode, off.private_flags), (0, 10));
    }

    #[test]
    fn an_activity_without_exported_or_filters_is_a_private_component() {
        let action = E("action", vec![("name", V::S("dev.app.OPEN"))], vec![]);
        let children = vec![
            launcher(
                "activity",
                vec![("name", V::S(".Main")), ("exported", V::B(true))],
            ),
            E("activity", vec![("name", V::S(".Intro"))], vec![]),
            E(
                "activity",
                vec![("name", V::S(".Filtered"))],
                vec![E("intent-filter", vec![], vec![action])],
            ),
            E(
                "activity",
                vec![("name", V::S(".Odd")), ("exported", V::R(9))],
                vec![],
            ),
            E(
                "activity",
                vec![("name", V::S(".Tested"))],
                vec![E(
                    "intent-filter",
                    vec![],
                    vec![E(
                        "category",
                        vec![("name", V::S("android.intent.category.MONKEY"))],
                        vec![],
                    )],
                )],
            ),
        ];
        let root = E("manifest", vec![], vec![E("application", vec![], children)]);
        let manifest = parse(&compile(&root, "dev.app")).unwrap();
        let admitted: Vec<usize> = (manifest.declared.explicit_activities.iter())
            .map(|(index, _)| *index)
            .collect();
        // A filter without actions is none.
        assert_eq!(admitted, [1, 4]);
        let filters = manifest.declared.activity_filters.iter();
        assert_eq!(filters.map(|f| f.activity).collect::<Vec<_>>(), [0, 2]);
    }

    #[test]
    fn filtered_activity_without_exported_follows_api_31_boundary() {
        let build = |sdk: u32| {
            let action = E("action", vec![("name", V::S("dev.app.OPEN"))], vec![]);
            let children = vec![
                launcher(
                    "activity",
                    vec![("name", V::S(".Main")), ("exported", V::B(true))],
                ),
                E(
                    "activity",
                    vec![("name", V::S(".Filtered"))],
                    vec![E("intent-filter", vec![], vec![action])],
                ),
            ];
            let root = E(
                "manifest",
                vec![],
                vec![
                    E("uses-sdk", vec![("targetSdkVersion", V::I(sdk))], vec![]),
                    E("application", vec![], children),
                ],
            );
            parse(&compile(&root, "dev.app"))
                .unwrap()
                .declared
                .explicit_activities
                .into_iter()
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
        };
        assert_eq!(build(30), [1]);
        assert_eq!(build(31), Vec::<usize>::new());
    }

    #[test]
    fn a_component_reference_resolves_only_to_a_single_unqualified_value() {
        fn chunk(kind: u16, header: u16, body: &[u8]) -> Vec<u8> {
            let size = 8 + body.len() as u32;
            let mut bytes = [kind.to_le_bytes(), header.to_le_bytes()].concat();
            bytes.extend(size.to_le_bytes());
            bytes.extend(body);
            bytes
        }
        // One entry of type 1 and a config of 28 bytes.
        fn typed(density: u16, kind: u8, value: u32) -> Vec<u8> {
            let mut body = vec![1, 0, 0, 0];
            body.extend(1u32.to_le_bytes());
            body.extend(52u32.to_le_bytes());
            let mut config = [0u8; 28];
            config[0] = 28;
            config[14..16].copy_from_slice(&density.to_le_bytes());
            body.extend(config);
            body.extend(0u32.to_le_bytes());
            body.extend([8, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, kind]);
            body.extend(value.to_le_bytes());
            chunk(0x0201, 48, &body)
        }
        let table = |types: &[Vec<u8>]| {
            let mut package = vec![0u8; 280];
            package[0] = 0x7f;
            package.extend(types.concat());
            let mut body = 1u32.to_le_bytes().to_vec();
            // One UTF-8 string: "dev.app.x".
            let pool = [1u32, 0, 0x100, 32, 0, 0].map(u32::to_le_bytes).concat();
            body.extend(chunk(1, 28, &[&pool[..], b"\x09\x09dev.app.x\0"].concat()));
            body.extend(chunk(0x0200, 288, &package));
            chunk(2, 12, &body)
        };
        let resolved = |types: &[Vec<u8>]| {
            let service = E(
                "service",
                vec![("name", V::S(".S")), ("enabled", V::R(0x7f01_0000))],
                vec![],
            );
            let root = E(
                "manifest",
                vec![],
                vec![E("application", vec![], vec![service])],
            );
            let mut manifest = parse(&compile(&root, "dev.app")).unwrap();
            assert!(manifest.declared.has_component_references());
            manifest.declared.resolve_components(&table(types));
            find(&manifest.declared.private_services[0].attributes, ENABLED).cloned()
        };
        assert_eq!(
            resolved(&[typed(0, 0x12, u32::MAX)]),
            Some(Value::Bool(true))
        );
        assert_eq!(resolved(&[typed(0, 0x12, 0)]), Some(Value::Bool(false)));
        let reference = Some(Value::Reference(0x7f01_0000));
        for types in [
            vec![],
            vec![typed(0, 0x10, 1)],
            vec![typed(320, 0x12, 1)],
            vec![typed(0, 0x12, 1), typed(320, 0x12, 0)],
        ] {
            assert_eq!(resolved(&types), reference);
        }
        let provider = |attribute: &'static str, types: &[Vec<u8>]| {
            let provider = E(
                "provider",
                vec![("name", V::S(".P")), (attribute, V::R(0x7f01_0000))],
                vec![],
            );
            let root = E(
                "manifest",
                vec![],
                vec![E("application", vec![], vec![provider])],
            );
            let mut manifest = parse(&compile(&root, "dev.app")).unwrap();
            manifest.declared.resolve_components(&table(types));
            let attributes = &manifest.declared.private_providers[0].attributes;
            attributes.last().unwrap().value.clone()
        };
        let text = [typed(0, 0x03, 0)];
        let name = Value::Str("dev.app.x".into());
        assert_eq!(provider("authorities", &text), name);
        let on = [typed(0, 0x12, 1)];
        assert_eq!(provider("enabled", &on), Value::Bool(true));
        let metadata = |types: &[Vec<u8>]| {
            let item = E(
                "meta-data",
                vec![("name", V::S("n")), ("value", V::R(0x7f01_0000))],
                vec![],
            );
            let application = E("application", vec![], vec![item]);
            let root = E("manifest", vec![], vec![application]);
            let mut manifest = parse(&compile(&root, "dev.app")).unwrap();
            manifest.declared.resolve_components(&table(types));
            let attributes = &manifest.declared.application_metadata[0];
            attributes.last().unwrap().value.clone()
        };
        for (types, value) in [
            (typed(0, 0x10, 12_451_000), Value::Int(12_451_000)),
            (typed(0, 0x12, 1), Value::Bool(true)),
            (typed(0, 0x04, 7), Value::FloatBits(7)),
            (typed(0, 0x03, 0), Value::Str("dev.app.x".into())),
            (typed(0, 0x05, 1), Value::Reference(0x7f01_0000)),
        ] {
            assert_eq!(metadata(&[types]), value);
        }
        // The name of a metadata is only ever a string.
        let named = |types: &[Vec<u8>]| {
            let item = E("meta-data", vec![("value", V::S("v")), ("name", V::R(0x7f01_0000))], vec![]);
            let root = E("manifest", vec![], vec![E("application", vec![], vec![item])]);
            let mut manifest = parse(&compile(&root, "dev.app")).unwrap();
            manifest.declared.resolve_components(&table(types));
            find(&manifest.declared.application_metadata[0], NAME).cloned()
        };
        assert_eq!(named(&text), Some(name.clone()));
        let reference = Value::Reference(0x7f01_0000);
        assert_eq!(named(&[typed(0, 0x10, 7)]), Some(reference.clone()));
        // The wrong type, a string outside the pool and a qualified one.
        for (attribute, types) in [
            ("authorities", vec![typed(0, 0x12, 1)]),
            ("enabled", text.to_vec()),
            ("authorities", vec![typed(0, 0x03, 9)]),
            ("authorities", vec![typed(320, 0x03, 0)]),
            ("authorities", vec![typed(0, 0x03, 0), typed(320, 0x03, 0)]),
            ("authorities", vec![]),
        ] {
            assert_eq!(provider(attribute, &types), reference);
        }
    }

    #[test]
    #[cfg(feature = "keystore")]
    fn direct_boot_is_aggregated_from_concrete_components_only() {
        let flags = |tag, value, app| {
            let root = E(
                "manifest",
                vec![],
                vec![
                    E("uses-sdk", vec![("targetSdkVersion", V::S("35"))], vec![]),
                    E(
                        "application",
                        vec![("directBootAware", V::B(app))],
                        vec![
                            E(
                                tag,
                                vec![("name", V::S(".First")), ("directBootAware", value)],
                                vec![],
                            ),
                            E(
                                "receiver",
                                vec![("name", V::S(".Last")), ("directBootAware", V::B(false))],
                                vec![],
                            ),
                        ],
                    ),
                ],
            );
            let m = parse(&compile(&root, "dev.calc")).unwrap();
            super::super::app_info::scan_info(&m)
                .map(|info| info.private_flags & ((1 << 8) | (1 << 6)))
        };
        for tag in ["activity", "receiver", "service", "provider"] {
            assert_eq!(flags(tag, V::B(true), false).unwrap(), 1 << 8);
            assert_eq!(flags(tag, V::B(false), true).unwrap(), 1 << 6);
            assert!(flags(tag, V::R(42), false).is_err());
        }
        assert_eq!(flags("activity-alias", V::B(true), false).unwrap(), 0);
    }

    #[test]
    fn only_unique_literal_service_names_can_establish_absence() {
        let service = |attrs| E("service", attrs, vec![]);
        let root = E(
            "manifest",
            vec![],
            vec![E(
                "application",
                vec![],
                vec![
                    service(vec![("name", V::S(".First"))]),
                    service(vec![("name", V::S("Second"))]),
                    service(vec![("name", V::S("external.Third"))]),
                    service(vec![("name", V::R(42))]),
                    service(vec![("name", V::S(".One")), ("name", V::S(".Two"))]),
                ],
            )],
        );
        let manifest = parse(&compile(&root, "dev.calc")).unwrap();
        assert_eq!(manifest.services, 5);
        assert_eq!(
            manifest.declared.service_names,
            ["dev.calc.First", "dev.calc.Second", "external.Third"]
        );
    }

    #[test]
    fn private_provider_only_projects_requested_metadata() {
        use crate::android::binder::wire::{Reader, Writer};
        use crate::android::package::{
            app_info::{GET_META_DATA, GET_URI_PERMISSION_PATTERNS, provider_info},
            parcel_info::{ApplicationInfo, ItemInfo, ProviderInfo},
        };
        let item = || {
            E(
                "meta-data",
                vec![("name", V::S("dev.calc.Init")), ("value", V::S("init"))],
                vec![],
            )
        };
        let provider = |exported, children| {
            E(
                "provider",
                vec![
                    ("name", V::S(".Startup")),
                    ("authorities", V::S("dev.calc.init")),
                    ("exported", V::B(exported)),
                ],
                children,
            )
        };
        let manifest = |children| {
            parse(&compile(
                &E("manifest", vec![], vec![E("application", vec![], children)]),
                "dev.calc",
            ))
            .unwrap()
        };
        let app = ApplicationInfo {
            enabled: true,
            item: ItemInfo {
                package_name: Some("dev.calc".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let lookup = |manifest: &Manifest, flags| {
            provider_info(manifest, app.clone(), "dev.calc.Startup", flags)
        };
        let single = manifest(vec![provider(false, vec![item()])]);
        let bind = lookup(&single, GET_URI_PERMISSION_PATTERNS)
            .unwrap()
            .unwrap();
        assert_eq!(bind.component.item.metadata, None);
        assert_eq!(bind.uri_permission_patterns, Some(vec![]));
        assert!(!bind.component.exported);
        assert_eq!(bind.authority.as_deref(), Some("dev.calc.init"));
        let info = lookup(&single, GET_META_DATA).unwrap().unwrap();
        assert_eq!(info.uri_permission_patterns, None);
        assert_eq!(
            info.component.item.metadata.as_deref().unwrap(),
            [("dev.calc.Init".into(), "init".into())]
        );
        let mut writer = Writer::default();
        info.write_to(&mut writer);
        let mut reader = Reader::new(&writer.bytes);
        assert_eq!(ProviderInfo::read_from(&mut reader).unwrap(), info);
        assert!(reader.is_empty());
        assert_eq!(lookup(&single, 0x80000).unwrap(), None);
        assert!(provider_info(&single, app.clone(), "other", 0).is_err());
        for entries in [
            // Same class and authority twice.
            vec![provider(false, vec![]), provider(false, vec![])],
            // r1 rejects a declaration without a name.
            vec![provider(false, vec![E("meta-data", vec![], vec![])])],
            vec![provider(
                false,
                vec![E("grant-uri-permission", vec![], vec![])],
            )],
        ] {
            assert!(lookup(&manifest(entries), GET_META_DATA).is_err());
        }
    }

    #[test]
    fn several_private_providers_follow_the_resolver_order_and_share_the_application() {
        use crate::android::binder::wire::{Reader, Writer};
        use crate::android::package::{
            app_info::{binding_providers, provider_info},
            parcel_info::{ApplicationInfo, ItemInfo, ProviderInfo},
        };
        const GRANT: &str = "grantUriPermissions";
        let provider = |name: &str, authority: &str, extra: Vec<(&'static str, V)>, children| {
            let mut attributes = vec![
                ("name", V::S(name.to_owned().leak())),
                ("authorities", V::S(authority.to_owned().leak())),
                ("exported", V::B(false)),
            ];
            attributes.extend(extra);
            E("provider", attributes, children)
        };
        let manifest = |children| {
            parse(&compile(
                &E("manifest", vec![], vec![E("application", vec![], children)]),
                "dev.calc",
            ))
            .unwrap()
        };
        let app = ApplicationInfo {
            enabled: true,
            item: ItemInfo {
                package_name: Some("dev.calc".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let paths = || {
            E(
                "meta-data",
                vec![("name", V::S("paths")), ("resource", V::R(7))],
                vec![],
            )
        };
        let declared = manifest(vec![
            provider(".A", "dev.calc.a", vec![(GRANT, V::B(true))], vec![paths()]),
            provider(".C", "dev.calc.c", vec![], vec![]),
            provider(".B", "dev.calc.b", vec![], vec![]),
        ]);
        let list = binding_providers(&declared, &app).unwrap();
        // ArrayMap order is ascending by hash and the resolver walks it back.
        let names = |list: &[ProviderInfo]| -> Vec<String> {
            list.iter()
                .map(|p| p.component.item.name.clone().unwrap())
                .collect()
        };
        assert_eq!(names(&list), ["dev.calc.C", "dev.calc.B", "dev.calc.A"]);
        assert!(list[2].grant_uri_permissions && !list[0].grant_uri_permissions);
        // Metadata, here a resource, only answers a request for it.
        assert!(list[2].component.item.metadata.is_none());
        let requested = provider_info(&declared, app.clone(), "dev.calc.A", 0x80)
            .unwrap()
            .unwrap();
        assert_eq!(
            requested.component.item.metadata.as_deref().unwrap(),
            [(
                "paths".to_owned(),
                crate::android::package::parcel_info::MetaValue::Integer(7)
            )]
        );
        let mixed = manifest(vec![
            provider(".A", "dev.calc.a", vec![("enabled", V::B(true))], vec![]),
            provider(".B", "dev.calc.b", vec![("enabled", V::B(false))], vec![]),
        ]);
        let enabled = binding_providers(&mixed, &app).unwrap();
        assert_eq!(names(&enabled), ["dev.calc.A"]);
        assert!(provider_info(&declared, app.clone(), "dev.calc.B", 0x80).is_ok());
        let mut writer = Writer::default();
        ProviderInfo::write_list(&list, &mut writer);
        let mut reader = Reader::new(&writer.bytes);
        assert_eq!(ProviderInfo::read_list(&mut reader).unwrap(), list);
        assert!(reader.is_empty());
        // Only the first entry carries the application.
        let mut single = Writer::default();
        ProviderInfo::write_list(&list[..1], &mut single);
        assert!(writer.bytes.len() < 2 * single.bytes.len());
        for entries in [
            // One refused declaration refuses the whole process binding.
            vec![
                provider(".A", "dev.calc.a", vec![], vec![]),
                provider(".B", "dev.calc.b", vec![("theme", V::R(1))], vec![]),
            ],
            vec![
                provider(".A", "dev.calc.a;dev.calc.b", vec![], vec![]),
                provider(".B", "dev.calc.b;dev.calc.c", vec![], vec![]),
            ],
            vec![
                provider(".A", "dev.calc.a", vec![], vec![]),
                provider(".B", "dev.calc.a", vec![], vec![]),
            ],
            vec![
                provider(".A", "dev.calc.a", vec![], vec![]),
                provider(".A", "dev.calc.b", vec![], vec![]),
            ],
            vec![
                provider(
                    ".A",
                    "dev.calc.a",
                    vec![],
                    vec![E("grant-uri-permission", vec![], vec![])],
                ),
                provider(".B", "dev.calc.b", vec![], vec![]),
            ],
        ] {
            assert!(binding_providers(&manifest(entries), &app).is_err());
        }
    }

    #[test]
    fn a_provider_for_other_apps_keeps_what_each_path_asks_for() {
        use crate::android::binder::wire::{Reader, Writer};
        use crate::android::package::{
            app_info::binding_providers,
            parcel_info::{ApplicationInfo, ItemInfo, PathPattern, PathPermission, ProviderInfo},
        };
        let manifest = |children| {
            let first = E(
                "provider",
                vec![
                    ("name", V::S(".First")),
                    ("authorities", V::S("dev.calc.first")),
                    ("initOrder", V::I(5)),
                ],
                vec![],
            );
            let open = E(
                "provider",
                vec![
                    ("name", V::S(".Open")),
                    ("authorities", V::S("dev.calc.open;dev.calc.other")),
                    ("exported", V::B(true)),
                    ("permission", V::S("dev.calc.ALL")),
                    ("writePermission", V::S("")),
                ],
                children,
            );
            parse(&compile(
                &E(
                    "manifest",
                    vec![],
                    vec![E("application", vec![], vec![open, first])],
                ),
                "dev.calc",
            ))
            .unwrap()
        };
        let app = ApplicationInfo {
            enabled: true,
            item: ItemInfo {
                package_name: Some("dev.calc".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let search = || {
            E(
                "path-permission",
                vec![
                    ("pathPrefix", V::S("/search")),
                    ("readPermission", V::S("android.permission.GLOBAL_SEARCH")),
                ],
                vec![],
            )
        };
        let grant = E("grant-uri-permission", vec![("path", V::S("/one"))], vec![]);
        let action = E("action", vec![("name", V::S("dev.calc.FIND"))], vec![]);
        let filter = E("intent-filter", vec![], vec![action]);
        let list = binding_providers(&manifest(vec![search(), grant, filter]), &app).unwrap();
        // The first to start is the one with the highest order.
        assert_eq!(list[0].authority.as_deref(), Some("dev.calc.first"));
        assert!(!list[0].component.exported && list[0].read_permission.is_none());
        let open = &list[1];
        assert!(open.component.exported && open.grant_uri_permissions);
        assert_eq!(open.read_permission.as_deref(), Some("dev.calc.ALL"));
        assert_eq!(open.write_permission, None);
        let path = |path: &str, kind| PathPattern {
            path: path.into(),
            kind,
        };
        assert_eq!(
            open.uri_permission_patterns,
            Some(vec![path("/one", PathPattern::LITERAL)])
        );
        assert_eq!(
            open.path_permissions,
            Some(vec![PathPermission {
                pattern: path("/search", PathPattern::PREFIX),
                read: Some("android.permission.GLOBAL_SEARCH".into()),
                write: None,
            }])
        );
        let mut writer = Writer::default();
        ProviderInfo::write_list(&list, &mut writer);
        let mut reader = Reader::new(&writer.bytes);
        assert_eq!(ProviderInfo::read_list(&mut reader).unwrap(), list);
        assert!(reader.is_empty());
        for refused in [
            E("path-permission", vec![("path", V::S("/x"))], vec![]),
            E("path-permission", vec![("permission", V::S("p"))], vec![]),
            E("property", vec![], vec![]),
        ] {
            assert!(binding_providers(&manifest(vec![search(), refused]), &app).is_err());
        }
    }

    #[test]
    fn exported_alias_keeps_intent_identity_and_inherits_the_private_target_theme() {
        use crate::android::{
            intent::Intent,
            package::{app_info::launcher_info, parcel_info::ApplicationInfo},
        };
        let target = || {
            E(
                "activity",
                vec![
                    ("name", V::S(".Splash")),
                    ("exported", V::B(false)),
                    ("theme", V::R(42)),
                ],
                vec![],
            )
        };
        let alias = |exported| {
            launcher(
                "activity-alias",
                vec![
                    ("name", V::S(".Green")),
                    ("targetActivity", V::S("dev.calc.Splash")),
                    ("exported", V::B(exported)),
                    ("icon", V::R(31)),
                ],
            )
        };
        let app = ApplicationInfo {
            enabled: true,
            private_flags: 1 << 12,
            permission: Some("dev.calc.PRIVATE".into()),
            item: crate::android::package::parcel_info::ItemInfo {
                package_name: Some("dev.calc".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let project = |entries| {
            let root = E("manifest", vec![], vec![E("application", vec![], entries)]);
            let manifest = parse(&compile(&root, "dev.calc")).unwrap();
            launcher_info(&manifest, &app, false)
        };
        let mut single = target();
        single.1.push(("launchMode", V::I(2)));
        let inherited = project(vec![single, alias(true)]).unwrap();
        assert_eq!(inherited.launch_mode, 2);
        let intent = Intent::launcher(&inherited).unwrap();
        assert_eq!(intent.flags, 0x1000_0000);
        assert_eq!(intent.component.unwrap().1, "dev.calc.Green");
        let mut duplicate = target();
        duplicate
            .1
            .extend([("launchMode", V::I(2)), ("launchMode", V::I(0))]);
        assert!(project(vec![duplicate, alias(true)]).is_err());
        // r1 never reads the mode of an alias: the target decides.
        let mut ignored = alias(true);
        ignored.1.push(("launchMode", V::I(2)));
        let ignored = project(vec![target(), ignored]).unwrap();
        assert_eq!(ignored.launch_mode, 0);
        let info = project(vec![target(), alias(true)]).unwrap();
        assert_eq!(info.target_activity.as_deref(), Some("dev.calc.Splash"));
        assert_eq!((info.theme, info.component.item.icon), (42, 31));
        assert_eq!(info.permission, None);
        assert_eq!(
            Intent::launcher(&info).unwrap().component,
            Some(("dev.calc".into(), "dev.calc.Green".into()))
        );
        let root = E(
            "manifest",
            vec![],
            vec![E("application", vec![], vec![target(), alias(true)])],
        );
        let manifest = parse(&compile(&root, "dev.calc")).unwrap();
        let lookup = |class| {
            crate::android::package::app_info::activity_info(&manifest, &app, false, class, 0)
                .unwrap()
                .unwrap()
        };
        assert_eq!(lookup("dev.calc.Green"), info);
        let private = lookup("dev.calc.Splash");
        assert!(!private.component.exported);
        assert_eq!(
            private.component.item.name.as_deref(),
            Some("dev.calc.Splash")
        );
        assert_eq!(private.target_activity, None);
        assert_eq!((private.theme, private.component.item.icon), (42, 0));
        assert_eq!(private.permission, app.permission);
        // The filters of the target are not inherited, and the launcher
        // filter can declare more categories.
        let filter = |children| E("intent-filter", vec![], children);
        let named = |tag, name| E(tag, vec![("name", V::S(name))], vec![]);
        let mut public = target();
        public.2.push(filter(vec![
            named("action", "android.intent.action.SET_TIMER"),
            E("data", vec![("scheme", V::S("id"))], vec![]),
        ]));
        let mut calendar = alias(true);
        calendar.2[0]
            .2
            .push(named("category", "android.intent.category.APP_CALENDAR"));
        assert_eq!(project(vec![public, calendar]).unwrap(), info);
        let mut with_data = alias(true);
        with_data.2[0]
            .2
            .push(E("data", vec![("scheme", V::S("id"))], vec![]));
        let mut complex = target();
        complex.2.push(E("layout", vec![], vec![]));
        for entries in [
            vec![target(), with_data],
            vec![alias(true)],
            vec![target(), alias(false)],
            vec![alias(true), target()],
            vec![target(), target(), alias(true)],
            vec![target(), alias(true), alias(true)],
            vec![complex, alias(true)],
        ] {
            assert!(project(entries).is_err());
        }
    }

    #[test]
    fn private_leaf_after_launcher_never_inherits_launcher_overrides() {
        use crate::android::package::{app_info::activity_info, parcel_info::ApplicationInfo};
        let mut app = ApplicationInfo {
            enabled: true,
            private_flags: 1 << 12,
            permission: Some("dev.calc.PRIVATE".into()),
            ..Default::default()
        };
        app.item.package_name = Some("dev.calc".into());
        let project = |entries: Vec<E>| {
            let mut children = vec![launcher(
                "activity",
                vec![
                    ("name", V::S(".Home")),
                    ("exported", V::B(true)),
                    ("theme", V::R(42)),
                ],
            )];
            children.extend(entries);
            let root = E("manifest", vec![], vec![E("application", vec![], children)]);
            let manifest = parse(&compile(&root, "dev.calc")).unwrap();
            activity_info(&manifest, &app, false, "dev.calc.Main", 0)
        };
        let leaf = || {
            E(
                "activity",
                vec![("name", V::S(".Main")), ("exported", V::B(false))],
                vec![],
            )
        };
        let info = project(vec![leaf()]).unwrap().unwrap();
        assert!(!info.component.exported);
        assert_eq!(info.theme, 0);
        assert_eq!(info.permission, app.permission);
        assert!(info.target_activity.is_none());
        assert!(project(vec![leaf(), leaf()]).is_err());
        let mut disabled = leaf();
        disabled.1.push(("enabled", V::B(false)));
        let mut complex = leaf();
        complex.2.push(E("layout", vec![], vec![]));
        for entry in [disabled, complex] {
            assert!(project(vec![entry]).is_err());
        }
        let direct = || {
            E(
                "activity",
                vec![
                    ("name", V::S(".Main")),
                    ("exported", V::B(true)),
                    ("label", V::R(7)),
                    ("parentActivityName", V::S(".Home")),
                    ("configChanges", V::I(0x80)),
                ],
                vec![E(
                    "intent-filter",
                    vec![],
                    vec![
                        E(
                            "action",
                            vec![(
                                "name",
                                V::S("android.intent.action.APPLICATION_PREFERENCES"),
                            )],
                            vec![],
                        ),
                        E(
                            "category",
                            vec![("name", V::S("android.intent.category.DEFAULT"))],
                            vec![],
                        ),
                    ],
                )],
            )
        };
        let info = project(vec![direct()]).unwrap().unwrap();
        assert!(info.component.exported);
        assert_eq!(info.component.item.label_res, 7);
        assert_eq!(info.parent_activity_name.as_deref(), Some("dev.calc.Home"));
        assert_eq!(info.config_changes, 0x83);
        let mut filtered = direct();
        filtered.1.push(("launchMode", V::I(2)));
        for action in ["android.intent.action.SEND", "android.intent.action.VIEW"] {
            filtered.2.push(E(
                "intent-filter",
                vec![],
                vec![
                    E("action", vec![("name", V::S(action))], vec![]),
                    E("data", vec![("mimeType", V::S("text/*"))], vec![]),
                ],
            ));
        }
        assert_eq!(project(vec![filtered]).unwrap().unwrap().launch_mode, 2);
        let mut attributes = direct();
        attributes
            .1
            .extend([("launchMode", V::I(1)), ("windowSoftInputMode", V::I(0x12))]);
        // A scheme or host changes no field of an explicit component.
        attributes.2[0]
            .2
            .push(E("data", vec![("scheme", V::S("content"))], vec![]));
        let info = project(vec![attributes]).unwrap().unwrap();
        assert_eq!((info.launch_mode, info.soft_input_mode), (1, 0x12));
        let mut foreign_process = direct();
        foreign_process.1.push(("process", V::S(":other")));
        // Android 15 permits android:process on activities (e.g. microG :ui);
        // PackageAuthority::direct_activity enforces the bound-process check.
        assert_eq!(
            project(vec![foreign_process])
                .unwrap()
                .unwrap()
                .component
                .process_name
                .as_deref(),
            Some("dev.calc:other")
        );
        let mut custom = direct();
        custom.2.push(E("layout", vec![], vec![]));
        let mut multi_filter = direct();
        multi_filter.2.push(E("intent-filter", vec![], vec![]));
        // One without actions changes nothing, as in r1.
        assert!(project(vec![multi_filter]).unwrap().is_some());
        let mut uri = direct();
        uri.2[0].2.push(E("data", vec![], vec![]));
        for entry in [custom, uri] {
            assert!(project(vec![entry]).is_err());
        }
    }

    #[test]
    fn a_flutter_launcher_and_its_services_keep_what_the_parser_reads() {
        use crate::android::package::{
            app_info::{GET_META_DATA, activity_info, launcher_info, service_info},
            parcel_info::{self, ApplicationInfo, MetaValue},
        };
        let meta = |name, value| E("meta-data", vec![("name", V::S(name)), value], vec![]);
        let mut main = launcher(
            "activity",
            vec![
                ("name", V::S(".Main")),
                ("exported", V::B(true)),
                ("launchMode", V::I(1)),
                ("taskAffinity", V::S("")),
                ("clearTaskOnLaunch", V::B(true)),
                ("allowTaskReparenting", V::B(true)),
                ("label", V::S("Plain")),
            ],
        );
        main.2.push(meta("theme", ("resource", V::R(9))));
        let service = |attributes, children| E("service", attributes, children);
        let holder = service(
            vec![
                ("name", V::S(".Holder")),
                ("enabled", V::B(false)),
                ("exported", V::B(false)),
            ],
            vec![meta("store", ("value", V::B(true)))],
        );
        let filtered = service(
            vec![("name", V::S(".Filtered"))],
            vec![E("intent-filter", vec![], vec![])],
        );
        let remote = service(
            vec![("name", V::S(".Remote")), ("process", V::S(":remote"))],
            vec![],
        );
        let children = vec![main, holder, filtered, remote];
        let root = E("manifest", vec![], vec![E("application", vec![], children)]);
        let manifest = parse(&compile(&root, "dev.calc")).unwrap();
        let mut app = ApplicationInfo {
            enabled: true,
            private_flags: 1 << 12,
            task_affinity: Some("dev.calc".into()),
            ..Default::default()
        };
        app.item.package_name = Some("dev.calc".into());
        let info = launcher_info(&manifest, &app, false).unwrap();
        assert_eq!(info.component.item.metadata, None);
        assert_eq!(info.task_affinity, None);
        assert_eq!(info.flags & 0x44, 0x44);
        let label = info.component.item.non_localized_label.as_deref();
        assert_eq!(label, Some("Plain"));
        let info = activity_info(&manifest, &app, false, "dev.calc.Main", GET_META_DATA)
            .unwrap()
            .unwrap();
        assert_eq!(
            info.component.item.metadata.as_deref().unwrap(),
            [("theme".to_owned(), MetaValue::Integer(9))]
        );
        let lookup = |class, flags| service_info(&manifest, app.clone(), class, flags);
        assert_eq!(lookup("dev.calc.Holder", GET_META_DATA).unwrap(), None);
        assert_eq!(lookup("dev.calc.Absent", 0).unwrap(), None);
        let info = lookup("dev.calc.Holder", GET_META_DATA | 0x200)
            .unwrap()
            .unwrap();
        assert!(!info.component.enabled && !info.component.exported);
        assert_eq!(
            info.component.item.metadata.as_deref().unwrap(),
            [("store".to_owned(), MetaValue::Boolean(true))]
        );
        let reply = parcel_info::service_reply(Some(&info));
        assert_eq!(parcel_info::read_service_reply(&reply).unwrap(), Some(info));
        assert!(
            lookup("dev.calc.Filtered", 0)
                .unwrap()
                .unwrap()
                .component
                .exported
        );
        let remote = lookup("dev.calc.Remote", 0).unwrap().unwrap().component;
        assert_eq!(remote.process_name.as_deref(), Some("dev.calc:remote"));
    }

    #[test]
    fn an_alias_has_its_own_export_policy_and_permission() {
        use crate::android::package::app_info::offered_activity;
        let alias = |name, target, extra: Vec<(&'static str, V)>| {
            let mut attributes = vec![("name", V::S(name)), ("targetActivity", V::S(target))];
            attributes.extend(extra);
            E("activity-alias", attributes, vec![])
        };
        let open = || ("exported", V::B(true));
        let children = vec![
            launcher("activity", vec![("name", V::S(".Main")), open()]),
            E(
                "activity",
                vec![
                    ("name", V::S(".Inside")),
                    ("exported", V::B(false)),
                    ("permission", V::S("dev.app.INSIDE")),
                ],
                vec![],
            ),
            alias(".Open", ".Inside", vec![open()]),
            alias(
                ".Guarded",
                ".Inside",
                vec![open(), ("permission", V::S("dev.app.OPEN"))],
            ),
            alias(".Closed", ".Inside", vec![]),
            alias(".Off", ".Inside", vec![open(), ("enabled", V::B(false))]),
            alias(".Twice", ".Open", vec![open()]),
        ];
        let sdk = E("uses-sdk", vec![("targetSdkVersion", V::I(35))], vec![]);
        let root = E(
            "manifest",
            vec![],
            vec![sdk, E("application", vec![], children)],
        );
        let manifest = parse(&compile(&root, "dev.app")).unwrap();
        let offer = |class: &str| {
            offered_activity(&manifest, &format!("dev.app.{class}"), None)
                .map(|found| found.map(|offer| (offer.exported, offer.permission)))
        };
        assert_eq!(offer("Open").unwrap(), Some((true, None)));
        let guarded = Some((true, Some("dev.app.OPEN".into())));
        assert_eq!(offer("Guarded").unwrap(), guarded);
        assert_eq!(offer("Closed").unwrap(), Some((false, None)));
        let inside = Some((false, Some("dev.app.INSIDE".into())));
        assert_eq!(offer("Inside").unwrap(), inside);
        assert_eq!(offer("Off").unwrap(), None);
        assert_eq!(offer("Absent").unwrap(), None);
        // The target of an alias is an Activity, never another alias.
        assert!(offer("Twice").is_err());
    }

    #[test]
    fn a_disabled_alias_is_never_the_launcher() {
        let app = E(
            "application",
            vec![],
            vec![
                E("activity", vec![("name", V::S(".Splash"))], vec![]),
                launcher(
                    "activity-alias",
                    vec![
                        ("name", V::S(".Splash.Grey")),
                        ("enabled", V::B(false)),
                        ("targetActivity", V::S(".Splash")),
                    ],
                ),
                launcher(
                    "activity-alias",
                    vec![
                        ("name", V::S(".Splash.Green")),
                        ("enabled", V::B(true)),
                        ("targetActivity", V::S(".Splash")),
                    ],
                ),
            ],
        );
        let root = E("manifest", vec![], vec![app]);
        let manifest = parse(&compile(&root, "dev.calc")).unwrap();
        assert_eq!(
            manifest.launcher_activity.as_deref(),
            Some("dev.calc.Splash.Green")
        );
        assert!(manifest.declared.launcher.is_none());
        assert_eq!(manifest.activities, 3);
        let grey = &manifest.activity_declarations[1];
        assert!(grey.is_alias && !grey.enabled);
        assert_eq!(grey.target_activity.as_deref(), Some("dev.calc.Splash"));
        assert!(manifest.activity_declarations[0].enabled);
        assert!(manifest.shared_user_id.is_none() && manifest.processes.is_empty());
    }

    #[test]
    fn records_permissions_processes_shared_user_and_components() {
        let app = E(
            "application",
            vec![("process", V::S(":app"))],
            vec![
                launcher(
                    "activity",
                    vec![("name", V::S(".Main")), ("process", V::S(":ui"))],
                ),
                E(
                    "service",
                    vec![("name", V::S(".Sync")), ("process", V::S(":sync"))],
                    vec![],
                ),
                E("provider", vec![("name", V::S(".Init"))], vec![]),
                E("receiver", vec![("name", V::S(".Boot"))], vec![]),
                E("receiver", vec![("name", V::S(".Locale")), ("process", V::S(""))], vec![]),
            ],
        );
        let root = E(
            "manifest",
            vec![("sharedUserId", V::S("android.uid.system"))],
            vec![
                E(
                    "uses-permission",
                    vec![("name", V::S("android.permission.INTERNET"))],
                    vec![],
                ),
                E("permission", vec![("name", V::S("dev.app.OWN"))], vec![]),
                app,
            ],
        );
        let manifest = parse(&compile(&root, "dev.app")).unwrap();
        assert_eq!(manifest.permissions, ["android.permission.INTERNET"]);
        assert_eq!(
            manifest.shared_user_id.as_deref(),
            Some("android.uid.system")
        );
        assert_eq!(manifest.processes, [":app", ":ui", ":sync"]);
        assert_eq!(
            (manifest.services, manifest.providers, manifest.receivers),
            (1, 1, 2)
        );
        assert_eq!(manifest.launcher_activity.as_deref(), Some("dev.app.Main"));
    }

    #[test]
    fn only_the_platform_entry_accepts_the_android_package() {
        let root = |package: &str| {
            compile(
                &E("manifest", vec![], vec![E("application", vec![], vec![])]),
                package,
            )
        };
        assert!(parse(&root("android")).is_err());
        assert_eq!(parse_platform(&root("android")).unwrap().package, "android");
        assert!(parse_platform(&root("dev.aether.probe")).is_err());
        assert!(parse_platform(&root("other")).is_err());
    }

    #[test]
    fn validates_package_names() {
        assert!(is_package_name("dev.aether.probe"));
        assert!(!is_package_name("probe"));
        assert!(!is_package_name("dev..probe"));
        assert!(!is_package_name("dev.1probe"));
        assert!(!is_package_name("dev.pro be"));
    }

    #[test]
    #[cfg(feature = "keystore")]
    fn has_provider_references_ignores_service_and_metadata_refs() {
        let root = E(
            "manifest",
            vec![],
            vec![E(
                "application",
                vec![],
                vec![
                    E(
                        "meta-data",
                        vec![("name", V::S("k")), ("value", V::R(0x7f01_0001))],
                        vec![],
                    ),
                    E(
                        "service",
                        vec![
                            ("name", V::S(".Svc")),
                            ("enabled", V::R(0x7f02_0001)),
                        ],
                        vec![],
                    ),
                    E(
                        "provider",
                        vec![
                            ("name", V::S(".PlainProvider")),
                            ("authorities", V::S("dev.app.plain")),
                        ],
                        vec![],
                    ),
                ],
            )],
        );
        let mut plain = parse(&compile(&root, "dev.app")).unwrap();
        assert!(!plain.declared.has_provider_references());
        assert!(plain.declared.has_component_references());

        let with_auth_ref = E(
            "manifest",
            vec![],
            vec![E(
                "application",
                vec![],
                vec![E(
                    "provider",
                    vec![
                        ("name", V::S(".RefProvider")),
                        ("authorities", V::R(0x7f03_0001)),
                    ],
                    vec![],
                )],
            )],
        );
        let ref_manifest = parse(&compile(&with_auth_ref, "dev.app")).unwrap();
        assert!(ref_manifest.declared.has_provider_references());
    }
}
