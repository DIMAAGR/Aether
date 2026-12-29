//! Which installed apps another app may see (AET-200): `<queries>` as r1
//! `ParsingPackageUtils.parseQueries` reads it, and the decision of
//! `AppsFilterBase.shouldFilterApplicationInternal` for two ordinary apps.
//!
//! What the inventory does not hold, such as the host of a filter, is an
//! error and never a grant.
use super::{
    app_info,
    axml::{Attribute, Value},
    intent_filter::Wanted,
    manifest::{AndroidAttr, EXPORTED, Manifest, NAME, find},
};
use std::io;

const AUTHORITIES: AndroidAttr = AndroidAttr {
    name: "authorities",
    id: 0x0101_0018,
};
const MIME_TYPE: AndroidAttr = AndroidAttr {
    name: "mimeType",
    id: 0x0101_0026,
};
const SCHEME: AndroidAttr = AndroidAttr {
    name: "scheme",
    id: 0x0101_0027,
};
const QUERY_ALL_PACKAGES: &str = "android.permission.QUERY_ALL_PACKAGES";
/// `PackageManager.FILTER_APPLICATION_QUERY` is enabled since this target.
const FILTERED_SINCE: i32 = 30;
const WILDCARD: &str = "*";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Queries {
    packages: Vec<String>,
    authorities: Vec<String>,
    intents: Vec<QueryIntent>,
    /// A name kept in a resource, which this reader does not resolve.
    unread: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct QueryIntent {
    action: Option<String>,
    categories: Vec<String>,
    scheme: Option<String>,
    mime_type: Option<String>,
    /// A host, a path or a resource, which no filter is compared with yet.
    narrowed: bool,
}

/// One optional value of an `<intent>`, which r1 allows once.
fn once(slot: &mut Option<String>, text: &str) -> Result<(), String> {
    if slot.as_deref().is_some_and(|known| known != text) {
        return Err("<queries>/<intent> com mais de uma ação, tipo ou esquema".into());
    }
    *slot = Some(text.into());
    Ok(())
}

/// A required name, or `None` for one that is not a literal.
fn text(attributes: &[Attribute], attr: AndroidAttr) -> Result<Option<&str>, String> {
    match find(attributes, attr) {
        Some(Value::Str(text)) if !text.is_empty() => Ok(Some(text)),
        None | Some(Value::Str(_)) => Err(format!("<queries> sem android:{}", attr.name)),
        Some(_) => Ok(None),
    }
}

impl Queries {
    /// An element below `<queries>`, whose open parents are `inside`.
    pub(super) fn read(
        &mut self,
        inside: &[String],
        tag: &str,
        attributes: &[Attribute],
    ) -> Result<(), String> {
        match (inside, tag) {
            ([], "package") => match text(attributes, NAME)? {
                Some(name) => self.packages.push(name.into()),
                None => self.unread = true,
            },
            ([], "provider") => match text(attributes, AUTHORITIES)? {
                Some(names) => self.authorities.extend(
                    (names.split(';'))
                        .filter(|name| !name.is_empty())
                        .map(Into::into),
                ),
                None => self.unread = true,
            },
            ([], "intent") => self.intents.push(QueryIntent::default()),
            ([parent], child) if parent == "intent" => {
                let intent = self.intents.last_mut().ok_or("<queries> fora de ordem")?;
                match child {
                    "action" => match text(attributes, NAME)? {
                        Some(name) => once(&mut intent.action, name)?,
                        None => intent.narrowed = true,
                    },
                    "category" => match text(attributes, NAME)? {
                        Some(name) => intent.categories.push(name.into()),
                        None => intent.narrowed = true,
                    },
                    "data" => intent.add_data(attributes)?,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl QueryIntent {
    fn add_data(&mut self, attributes: &[Attribute]) -> Result<(), String> {
        for attribute in attributes {
            let one = std::slice::from_ref(attribute);
            match (find(one, MIME_TYPE), find(one, SCHEME)) {
                (Some(Value::Str(kind)), _) if kind.contains('/') => {
                    once(&mut self.mime_type, kind)?;
                }
                // The filter dropped the open subtype. r1 puts it back.
                (Some(Value::Str(kind)), _) => once(&mut self.mime_type, &format!("{kind}/*"))?,
                (_, Some(Value::Str(scheme))) => once(&mut self.scheme, scheme)?,
                _ => self.narrowed = true,
            }
        }
        Ok(())
    }

    fn has_data(&self) -> bool {
        self.scheme.is_some() || self.mime_type.is_some()
    }

    /// `IntentFilter.match` up to the data, which needs no default category.
    fn reaches(&self, actions: &[String], categories: &[String]) -> bool {
        (self.action.as_ref())
            .is_none_or(|action| action == WILDCARD || actions.iter().any(|a| a == action))
            && self.categories.iter().all(|c| categories.contains(c))
    }

    /// `AppsFilterUtils.matchesPackage`, or `None` when the inventory of the
    /// target cannot tell.
    fn matches(&self, target: &Manifest) -> Option<bool> {
        let declared = &target.declared;
        let mut certain = !declared.provider_filter;
        for filter in &declared.activity_filters {
            if !filter.exported || !self.reaches(&filter.actions, &filter.categories) {
                continue;
            }
            let wanted = Wanted {
                action: "",
                categories: &[],
                mime_type: self.mime_type.as_deref(),
                // A type alone stands for content of any provider.
                scheme: (self.scheme.as_deref()).or(self.mime_type.as_ref().map(|_| "content")),
            };
            // A bare filter never takes data, whatever else narrows it.
            let bare = filter.types.is_empty() && filter.schemes.is_empty();
            // r1 gives a type alone the wildcards of the host and of the path,
            // which every one of a filter takes.
            let anywhere = self.scheme.is_none() && self.mime_type.is_some() && !filter.unread;
            if self.narrowed
                || self.scheme.as_deref() == Some(WILDCARD)
                || filter.unread && (self.has_data() || !bare)
            {
                certain = false;
            } else if !filter.accepts_data(&wanted) {
                // Neither a host nor a path opens what the scheme or the type
                // already closed.
            } else if filter.narrowed && !anywhere && !bare {
                certain = false;
            } else {
                return Some(true);
            }
        }
        for (component, receiver) in (declared.private_services.iter().map(|c| (c, false)))
            .chain(declared.private_receivers.iter().map(|c| (c, true)))
        {
            if matches!(
                find(&component.attributes, EXPORTED),
                Some(Value::Bool(false) | Value::Int(0))
            ) {
                continue;
            }
            for filter in &component.filters {
                if !self.reaches(&filter.actions, &filter.categories) {
                    continue;
                }
                // A protected broadcast does not show who receives it, and
                // the list of the image is not read here.
                if receiver || filter.data || self.narrowed {
                    certain = false;
                } else if !self.has_data() {
                    return Some(true);
                }
            }
        }
        certain.then_some(false)
    }
}

/// The packages that `caller` could see, or `None` when any could be.
pub(crate) fn in_sight(caller: &Manifest) -> io::Result<Option<&[String]>> {
    let queries = &caller.declared.queries;
    let every = app_info::target_sdk(caller)? < FILTERED_SINCE
        || caller.permissions.iter().any(|p| p == QUERY_ALL_PACKAGES)
        || !queries.authorities.is_empty()
        || !queries.intents.is_empty()
        || queries.unread;
    Ok((!every).then_some(&queries.packages))
}

/// Whether `target` offers one of these authorities to other apps.
fn offers(target: &Manifest, authorities: &[String]) -> Option<bool> {
    let mut certain = true;
    for provider in &target.declared.private_providers {
        match find(&provider.attributes, EXPORTED) {
            Some(Value::Bool(true)) => {}
            // The default changed with the target SDK 17.
            None | Some(Value::Bool(false)) => continue,
            Some(_) => {
                certain = false;
                continue;
            }
        }
        match find(&provider.attributes, AUTHORITIES) {
            Some(Value::Str(own)) => {
                if own.split(';').any(|a| authorities.iter().any(|b| b == a)) {
                    return Some(true);
                }
            }
            None => {}
            Some(_) => certain = false,
        }
    }
    certain.then_some(false)
}

/// `<application android:forceQueryable>`, which r1 `AppsFilterImpl` reads
/// only from an app of the system.
const FORCE_QUERYABLE: AndroidAttr = AndroidAttr {
    name: "forceQueryable",
    id: 0x0101_0608,
};

/// Whether every app sees `target`: it asks for it, and it is the provider of
/// the Google services that the user switched on (ADR 104), which here stands
/// for the one of the system. Any other app that asks is an ordinary one.
pub(crate) fn seen_by_all(target: &Manifest, signer: &str, provider_enabled: bool) -> bool {
    super::microg::may_report_google_signature(provider_enabled, &target.package, signer)
        && (target.declared.application.as_deref())
            .and_then(|attributes| find(attributes, FORCE_QUERYABLE))
            .is_some_and(|value| matches!(value, Value::Bool(true)))
}

/// Whether an ordinary app may see another one that is installed. The apps
/// that already called it are the responsibility of the session.
pub(crate) fn sees(caller: &Manifest, target: &Manifest) -> io::Result<bool> {
    if caller.package == target.package
        || app_info::target_sdk(caller)? < FILTERED_SINCE
        || caller.permissions.iter().any(|p| p == QUERY_ALL_PACKAGES)
        || caller.declared.queries.packages.contains(&target.package)
    {
        return Ok(true);
    }
    let queries = &caller.declared.queries;
    let mut certain = !queries.unread;
    // An unknown match matters only if no later source grants visibility.
    // Scan exported providers only when the intent checks leave work to do.
    let mut grants = |answer: Option<bool>| {
        certain &= answer.is_some();
        answer == Some(true)
    };
    if queries.intents.iter().any(|intent| grants(intent.matches(target)))
        || (!queries.authorities.is_empty() && grants(offers(target, &queries.authorities)))
    {
        return Ok(true);
    }
    if !target.declared.provided_java_libraries.is_empty() {
        // Android 11+ AppsFilter: a caller sees a package whose dynamic shared
        // library (`<library android:name>`) it declares via `<uses-library>`.
        let provided = target.provided_java_library_names()?;
        let requested = caller.requested_java_libraries()?;
        if requested.iter().any(|req| provided.contains(&req.name)) {
            return Ok(true);
        }
    }
    if !certain {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("visibility of {} is not decided", target.package),
        ));
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::super::manifest::{
        parse,
        tests::{E, V, compile},
    };
    use super::*;

    const API: &str = "org.example.API";

    fn read(package: &str, children: Vec<E>) -> Result<Manifest, String> {
        parse(&compile(&E("manifest", vec![], children), package))
    }

    fn named(tag: &'static str, name: &'static str) -> E {
        E(tag, vec![("name", V::S(name))], vec![])
    }

    fn app(package: &'static str, sdk: u32, extra: Vec<E>, components: Vec<E>) -> Manifest {
        let mut children = vec![E("uses-sdk", vec![("targetSdkVersion", V::I(sdk))], vec![])];
        children.extend(extra);
        children.push(E("application", vec![], components));
        read(package, children).unwrap()
    }

    #[test]
    fn only_the_provider_that_the_user_switched_on_is_seen_by_all() {
        use super::super::microg::{GMS_PACKAGE, MICROG_SIGNER_SHA256};
        let of = |package, force| {
            let application = E("application", vec![("forceQueryable", V::B(force))], vec![]);
            read(package, vec![application]).unwrap()
        };
        let provider = of(GMS_PACKAGE, true);
        assert!(seen_by_all(&provider, MICROG_SIGNER_SHA256, true));
        assert!(!seen_by_all(&provider, MICROG_SIGNER_SHA256, false));
        assert!(!seen_by_all(&provider, &"0".repeat(64), true));
        assert!(!seen_by_all(&of(GMS_PACKAGE, false), MICROG_SIGNER_SHA256, true));
        assert!(!seen_by_all(&of("b.target", true), MICROG_SIGNER_SHA256, true));
    }

    fn caller(queries: Vec<E>) -> Manifest {
        app("a.caller", 35, vec![E("queries", vec![], queries)], vec![])
    }

    fn target(components: Vec<E>) -> Manifest {
        app("b.target", 35, vec![], components)
    }

    fn component(tag: &'static str, exported: Option<bool>, filter: Vec<E>) -> E {
        let mut attributes = vec![("name", V::S("b.target.C"))];
        attributes.extend(exported.map(|value| ("exported", V::B(value))));
        E(tag, attributes, vec![E("intent-filter", vec![], filter)])
    }

    #[test]
    fn an_app_sees_another_only_when_it_asks() {
        let other = target(vec![]);
        assert!(!sees(&caller(vec![]), &other).unwrap());
        assert!(sees(&caller(vec![named("package", "b.target")]), &other).unwrap());
        assert!(!sees(&caller(vec![named("package", "b.targets")]), &other).unwrap());
        assert!(sees(&app("a.old", 29, vec![], vec![]), &other).unwrap());
        assert!(!sees(&app("a.new", 30, vec![], vec![]), &other).unwrap());
        let all = vec![named("uses-permission", QUERY_ALL_PACKAGES)];
        assert!(sees(&app("a.all", 35, all, vec![]), &other).unwrap());
        // Being asked for does not show the one who asks.
        let asked = caller(vec![named("package", "b.target")]);
        assert!(!sees(&other, &asked).unwrap());
    }

    #[test]
    fn an_intent_shows_only_who_exports_a_match() {
        let ask = || caller(vec![E("intent", vec![], vec![named("action", API)])]);
        for tag in ["service", "activity"] {
            let shown = |exported, action| {
                let other = target(vec![component(
                    tag,
                    exported,
                    vec![named("action", action)],
                )]);
                sees(&ask(), &other).unwrap()
            };
            assert!(shown(Some(true), API) && shown(None, API), "{tag}");
            assert!(!shown(Some(false), API), "{tag}");
            assert!(!shown(Some(true), "org.example.OTHER"), "{tag}");
        }
        let view = || {
            E(
                "intent",
                vec![],
                vec![
                    named("action", "android.intent.action.VIEW"),
                    E("data", vec![("scheme", V::S("https"))], vec![]),
                ],
            )
        };
        let shown = |scheme| {
            let filter = vec![
                named("action", "android.intent.action.VIEW"),
                E("data", vec![("scheme", V::S(scheme))], vec![]),
            ];
            sees(
                &caller(vec![view()]),
                &target(vec![component("activity", None, filter)]),
            )
            .unwrap()
        };
        assert!(shown("https") && !shown("geo"));
    }

    #[test]
    fn a_host_or_a_path_only_counts_when_the_query_has_a_scheme() {
        const VIEW: &str = "android.intent.action.VIEW";
        let ask = |name, value| {
            let data = E("data", vec![(name, V::S(value))], vec![]);
            caller(vec![E("intent", vec![], vec![named("action", VIEW), data])])
        };
        let shown = |ask: &Manifest, data: Vec<(&'static str, &'static str)>| {
            let mut filter = vec![named("action", VIEW)];
            filter.extend((data.into_iter()).map(|(n, v)| E("data", vec![(n, V::S(v))], vec![])));
            sees(ask, &target(vec![component("activity", None, filter)])).ok()
        };
        let (kind, web) = (ask("mimeType", "*/*"), ask("scheme", "https"));
        let place = [("host", "*"), ("pathPattern", ".*.x")];
        let with = |more: &[(&'static str, &'static str)]| [more, &place].concat();
        let file = with(&[("mimeType", "*/*"), ("scheme", "content")]);
        assert_eq!(shown(&kind, file.clone()), Some(true));
        assert_eq!(shown(&web, file), Some(false));
        // A link takes no type, and another scheme is not content.
        assert_eq!(shown(&kind, with(&[("scheme", "https")])), Some(false));
        let typed = with(&[("mimeType", "a/b"), ("scheme", "https")]);
        assert_eq!(shown(&kind, typed), Some(false));
        // The host of a link is still not compared, nor is any other part.
        assert_eq!(shown(&web, with(&[("scheme", "https")])), None);
        let other = [("mimeType", "*/*"), ("scheme", "content"), ("ssp", "x")];
        assert_eq!(shown(&kind, other.to_vec()), None);
    }

    #[test]
    fn an_authority_shows_only_an_exported_provider() {
        let queries = || {
            E(
                "provider",
                vec![("authorities", V::S("x.one;x.two"))],
                vec![],
            )
        };
        let shown = |authorities, exported| {
            let provider = E(
                "provider",
                vec![
                    ("name", V::S("b.target.P")),
                    ("authorities", V::S(authorities)),
                    ("exported", V::B(exported)),
                ],
                vec![],
            );
            sees(&caller(vec![queries()]), &target(vec![provider])).unwrap()
        };
        assert!(shown("y;x.two", true));
        assert!(!shown("x.two", false) && !shown("x.three", true));
    }

    #[test]
    fn what_the_inventory_lacks_is_never_a_grant() {
        let ask = caller(vec![E("intent", vec![], vec![named("action", API)])]);
        let receiver = target(vec![component(
            "receiver",
            None,
            vec![named("action", API)],
        )]);
        assert_eq!(
            sees(&ask, &receiver).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
        // A name in a resource neither shows the app nor refuses the install.
        let resource = caller(vec![E(
            "package",
            vec![("name", V::R(0x7f11_0001))],
            vec![],
        )]);
        assert!(sees(&resource, &target(vec![])).is_err());
        let two = E(
            "intent",
            vec![],
            vec![named("action", API), named("action", "org.example.OTHER")],
        );
        assert!(read("a.caller", vec![E("queries", vec![], vec![two])]).is_err());
    }

    #[test]
    fn shared_library_provider_is_visible_only_to_callers_using_it() {
        let provider = target(vec![named("library", "com.example.shared")]);
        let unrelated = caller(vec![]);
        assert!(!sees(&unrelated, &provider).unwrap());
        let consumer = app(
            "a.consumer",
            35,
            vec![],
            vec![E(
                "uses-library",
                vec![("name", V::S("com.example.shared")), ("required", V::B(false))],
                vec![],
            )],
        );
        assert!(sees(&consumer, &provider).unwrap());
    }
}
