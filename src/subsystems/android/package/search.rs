//! The own-package subset of Android 15 r1 Searchables.getSearchableInfo.
//! Only absence is modeled. A searchable declaration or an unresolved
//! metadata value needs a separate, supported SearchableInfo projection.
use super::{
    ActivityDeclaration, Manifest,
    axml::{Attribute, Value},
    manifest::{AndroidAttr, NAME, find},
};

const SEARCHABLE: &str = "android.app.searchable";
const DEFAULT_SEARCHABLE: &str = "android.app.default_searchable";
const VALUE: AndroidAttr = AndroidAttr {
    name: "value",
    id: 0x0101_0024,
};
const RESOURCE: AndroidAttr = AndroidAttr {
    name: "resource",
    id: 0x0101_0025,
};

/// The parser may establish the exact key, or be unable to resolve it.
/// Declared does not establish a valid SearchableInfo or a searchable intent.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Metadata<T> {
    Absent,
    Declared(T),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SearchMetadata {
    searchable: Metadata<()>,
    default: Metadata<String>,
}

fn unique(attributes: &[Attribute], attribute: AndroidAttr) -> Result<Option<&Value>, ()> {
    let mut values = attributes
        .iter()
        .filter_map(|value| find(std::slice::from_ref(value), attribute));
    let first = values.next();
    if values.next().is_some() {
        return Err(());
    }
    Ok(first)
}

impl SearchMetadata {
    /// Only the complete parsing of an application or activity establishes
    /// this initial absence, including any meta-data children encountered.
    pub(super) fn empty() -> Self {
        Self {
            searchable: Metadata::Absent,
            default: Metadata::Absent,
        }
    }

    pub(super) fn observe(&mut self, attributes: &[Attribute]) {
        let Ok(Some(Value::Str(name))) = unique(attributes, NAME) else {
            // A resource-valued, duplicated or absent name may stand for
            // either relevant key. Never infer that it was unrelated.
            self.searchable = Metadata::Unknown;
            self.default = Metadata::Unknown;
            return;
        };
        match name.as_str() {
            SEARCHABLE => {
                self.searchable = match self.searchable {
                    Metadata::Absent => Metadata::Declared(()),
                    _ => Metadata::Unknown,
                };
            }
            DEFAULT_SEARCHABLE => {
                self.default = match (
                    &self.default,
                    unique(attributes, RESOURCE),
                    unique(attributes, VALUE),
                ) {
                    (Metadata::Absent, Ok(None), Ok(Some(Value::Str(value))))
                        if !value.is_empty() && !value.contains('\0') =>
                    {
                        Metadata::Declared(value.clone())
                    }
                    // A repeated declaration, a resource-valued reference,
                    // or a malformed value requires further parsing.
                    _ => Metadata::Unknown,
                };
            }
            _ => {}
        }
    }
}

/// Snapshots from the same complete manifest parse as the Activity names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SearchDeclarations {
    pub(super) application: SearchMetadata,
    pub(super) activities: Vec<SearchMetadata>,
}

/// Keep a missing component distinct from an existing component with no
/// search information. The latter is the ordinary QueueActivity contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchLookup {
    MissingComponent,
    NoSearchable,
    RequiresMetadata,
    Unknown,
}

/// Resolve by the explicit component name. An alias has its own metadata and
/// intent filters in r1: makeAlias does not copy those fields from the target.
fn activity_index(activities: &[ActivityDeclaration], class: &str) -> Result<Option<usize>, ()> {
    let mut matches = activities
        .iter()
        .enumerate()
        .filter(|(_, a)| a.name == class);
    let Some((index, activity)) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(());
    }
    if activity.is_alias {
        let target = activity.target_activity.as_deref().ok_or(())?;
        let mut targets = activities
            .iter()
            .enumerate()
            .filter(|(_, a)| a.name == target);
        let Some((earlier, direct)) = targets.next() else {
            return Err(());
        };
        if targets.next().is_some() || earlier >= index || direct.is_alias {
            return Err(());
        }
    }
    Ok(activity.enabled.then_some(index))
}

impl SearchDeclarations {
    pub(super) fn lookup(&self, manifest: &Manifest, class: &str) -> SearchLookup {
        let activities = &manifest.activity_declarations;
        if class.is_empty()
            || class.contains('\0')
            || self.activities.len() != manifest.activities
            || activities.len() != manifest.activities
        {
            return SearchLookup::Unknown;
        }
        let index = match activity_index(activities, class) {
            Ok(Some(index)) => index,
            Ok(None) => return SearchLookup::MissingComponent,
            Err(()) => return SearchLookup::Unknown,
        };
        let scope = &self.activities[index];
        match scope.searchable {
            Metadata::Declared(()) => return SearchLookup::RequiresMetadata,
            Metadata::Unknown => return SearchLookup::Unknown,
            Metadata::Absent => {}
        }
        let default = match &scope.default {
            Metadata::Absent => &self.application.default,
            present => present,
        };
        let relative;
        let target = match default {
            Metadata::Absent => return SearchLookup::NoSearchable,
            Metadata::Unknown => return SearchLookup::Unknown,
            Metadata::Declared(reference) if reference == "*" => {
                return SearchLookup::NoSearchable;
            }
            Metadata::Declared(reference) if reference.starts_with('.') => {
                relative = format!("{}{reference}", manifest.package);
                relative.as_str()
            }
            Metadata::Declared(reference) => reference.as_str(),
        };
        // Searchables only consults the map of search activities for a
        // referred component, without following another default reference.
        // The first lookup already proved this class unique and enabled
        // and ruled out searchable metadata. Defaults are followed once.
        if target == class {
            return SearchLookup::NoSearchable;
        }
        match activity_index(activities, target) {
            Ok(Some(index)) => match self.activities[index].searchable {
                Metadata::Absent => SearchLookup::NoSearchable,
                Metadata::Declared(()) => SearchLookup::RequiresMetadata,
                Metadata::Unknown => SearchLookup::Unknown,
            },
            Ok(None) => SearchLookup::NoSearchable,
            Err(()) => SearchLookup::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attribute(id: AndroidAttr, value: Value) -> Attribute {
        Attribute {
            namespace: None,
            name: id.name.into(),
            resource_id: Some(id.id),
            value,
        }
    }

    fn metadata(name: &str, value: Value) -> SearchMetadata {
        let mut scope = SearchMetadata::empty();
        scope.observe(&[
            attribute(NAME, Value::Str(name.into())),
            attribute(VALUE, value),
        ]);
        scope
    }

    fn default_to(component: &str) -> SearchMetadata {
        metadata(DEFAULT_SEARCHABLE, Value::Str(component.into()))
    }

    fn declared_searchable() -> SearchMetadata {
        let mut scope = SearchMetadata::empty();
        scope.observe(&[
            attribute(NAME, Value::Str(SEARCHABLE.into())),
            attribute(RESOURCE, Value::Reference(0x7f02_0000)),
        ]);
        scope
    }

    fn declaration(name: &str, target: Option<&str>, enabled: bool) -> ActivityDeclaration {
        ActivityDeclaration {
            name: name.into(),
            is_alias: target.is_some(),
            enabled,
            target_activity: target.map(str::to_owned),
        }
    }

    fn manifest(activities: Vec<ActivityDeclaration>) -> Manifest {
        Manifest {
            package: "dev.example".into(),
            activities: activities.len(),
            activity_declarations: activities,
            ..Manifest::default()
        }
    }

    #[test]
    fn own_absence_is_distinct_from_unknown_or_a_real_metadata_declaration() {
        let manifest = manifest(vec![
            declaration("dev.example.Plain", None, true),
            declaration("dev.example.Searchable", None, true),
            declaration("dev.example.Reference", None, true),
            declaration("dev.example.Disabled", None, false),
        ]);
        let scopes = SearchDeclarations {
            application: SearchMetadata::empty(),
            activities: vec![
                SearchMetadata::empty(),
                declared_searchable(),
                default_to(".Searchable"),
                SearchMetadata::empty(),
            ],
        };
        for (component, expected) in [
            ("dev.example.Plain", SearchLookup::NoSearchable),
            ("dev.example.Missing", SearchLookup::MissingComponent),
            ("dev.example.Disabled", SearchLookup::MissingComponent),
            ("dev.example.Searchable", SearchLookup::RequiresMetadata),
            ("dev.example.Reference", SearchLookup::RequiresMetadata),
        ] {
            assert_eq!(scopes.lookup(&manifest, component), expected, "{component}");
        }
        let incomplete = SearchDeclarations {
            activities: vec![],
            ..scopes
        };
        assert_eq!(
            incomplete.lookup(&manifest, "dev.example.Missing"),
            SearchLookup::Unknown
        );
    }

    #[test]
    fn defaults_follow_only_one_reference_and_respect_direct_metadata() {
        let manifest = manifest(vec![
            declaration("dev.example.Plain", None, true),
            declaration("dev.example.Searchable", None, true),
            declaration("dev.example.Chain", None, true),
            declaration("dev.example.Literal", None, true),
            declaration("dev.example.GlobalDeprecated", None, true),
        ]);
        let mut scopes = SearchDeclarations {
            application: default_to(".Searchable"),
            activities: vec![
                SearchMetadata::empty(),
                declared_searchable(),
                default_to(".Plain"),
                default_to("Searchable"),
                default_to("*"),
            ],
        };
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::RequiresMetadata
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Chain"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Literal"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.GlobalDeprecated"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Absent"),
            SearchLookup::MissingComponent
        );
        scopes.activities[1].observe(&[
            attribute(NAME, Value::Str(DEFAULT_SEARCHABLE.into())),
            attribute(VALUE, Value::Str("*".into())),
        ]);
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Searchable"),
            SearchLookup::RequiresMetadata
        );
        scopes.activities[2] = default_to("dev.example.Searchable");
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Chain"),
            SearchLookup::RequiresMetadata
        );
    }

    #[test]
    fn aliases_do_not_inherit_the_targets_metadata_and_ambiguous_names_are_unknown() {
        let manifest = manifest(vec![
            declaration("dev.example.Target", None, true),
            declaration("dev.example.Alias", Some("dev.example.Target"), true),
            declaration(
                "dev.example.ReferenceAlias",
                Some("dev.example.Target"),
                true,
            ),
            declaration("dev.example.BadAlias", Some("dev.example.Absent"), true),
            declaration("dev.example.Duplicate", None, true),
            declaration("dev.example.Duplicate", None, true),
        ]);
        let scopes = SearchDeclarations {
            application: SearchMetadata::empty(),
            activities: vec![
                declared_searchable(),
                SearchMetadata::empty(),
                default_to(".Target"),
                SearchMetadata::empty(),
                SearchMetadata::empty(),
                SearchMetadata::empty(),
            ],
        };
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Alias"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.ReferenceAlias"),
            SearchLookup::RequiresMetadata
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.BadAlias"),
            SearchLookup::Unknown
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Duplicate"),
            SearchLookup::Unknown
        );
    }

    #[test]
    fn alias_target_must_be_prior_unique_and_direct() {
        let manifest = manifest(vec![
            declaration("dev.example.Forward", Some("dev.example.Target"), true),
            declaration("dev.example.Target", None, false),
            declaration("dev.example.Alias", Some("dev.example.Target"), true),
            declaration("dev.example.Chain", Some("dev.example.Alias"), true),
        ]);
        let scopes = SearchDeclarations {
            application: SearchMetadata::empty(),
            activities: vec![SearchMetadata::empty(); 4],
        };
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Forward"),
            SearchLookup::Unknown
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Target"),
            SearchLookup::MissingComponent
        );
        // makeAlias does not inherit the target's enabled flag.
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Alias"),
            SearchLookup::NoSearchable
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Chain"),
            SearchLookup::Unknown
        );
    }

    #[test]
    fn exact_metadata_names_and_unresolved_values() {
        let manifest = manifest(vec![declaration("dev.example.Plain", None, true)]);
        let mut scopes = SearchDeclarations {
            application: metadata("android.app.searchable.unrelated", Value::Int(1)),
            activities: vec![metadata(
                "android.app.default_searchable.unrelated",
                Value::Int(2),
            )],
        };
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::NoSearchable
        );
        // Application-level searchable metadata is not the default reference.
        scopes.application = declared_searchable();
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::NoSearchable
        );
        scopes.activities[0].observe(&[attribute(NAME, Value::Reference(0x7f01_0000))]);
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::Unknown
        );
        for value in [
            Value::Reference(0x7f01_0000),
            Value::Int(0),
            Value::Str(String::new()),
        ] {
            scopes.activities[0] = metadata(DEFAULT_SEARCHABLE, value);
            assert_eq!(
                scopes.lookup(&manifest, "dev.example.Plain"),
                SearchLookup::Unknown
            );
        }
        scopes.activities[0] = default_to(".Missing");
        scopes.activities[0].observe(&[
            attribute(NAME, Value::Str(DEFAULT_SEARCHABLE.into())),
            attribute(VALUE, Value::Str(".Missing".into())),
        ]);
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::Unknown
        );
    }

    #[test]
    fn application_fallback_never_overrides_local_unknown_or_known_direct_search() {
        let manifest = manifest(vec![
            declaration("dev.example.Plain", None, true),
            declaration("dev.example.Searchable", None, true),
        ]);
        let mut application = SearchMetadata::empty();
        application.observe(&[
            attribute(NAME, Value::Reference(0x7f01_0010)),
            attribute(VALUE, Value::Str(".Searchable".into())),
        ]);
        let mut scopes = SearchDeclarations {
            application,
            activities: vec![SearchMetadata::empty(), declared_searchable()],
        };
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::Unknown
        );
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Searchable"),
            SearchLookup::RequiresMetadata
        );
        scopes.application = default_to(".Searchable");
        scopes.activities[0].observe(&[
            attribute(NAME, Value::Str(DEFAULT_SEARCHABLE.into())),
            attribute(RESOURCE, Value::Reference(0x7f01_0001)),
            attribute(VALUE, Value::Str(".Missing".into())),
        ]);
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::Unknown
        );
        let mut local = SearchMetadata::empty();
        local.observe(&[
            attribute(NAME, Value::Str("unrelated".into())),
            attribute(NAME, Value::Str(DEFAULT_SEARCHABLE.into())),
        ]);
        scopes.activities[0] = local;
        assert_eq!(
            scopes.lookup(&manifest, "dev.example.Plain"),
            SearchLookup::Unknown
        );
    }
}
