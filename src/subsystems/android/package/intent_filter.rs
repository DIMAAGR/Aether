//! `IntentFilter.match` of r1 over the activities of one package, for an
//! implicit `startActivity`. Hosts, paths and priorities are not compared: a
//! filter that narrows its data with them is never claimed as a match.
use super::{
    axml::{Attribute, Value},
    manifest::{AndroidAttr, find},
};

const MIME_TYPE: AndroidAttr = AndroidAttr {
    name: "mimeType",
    id: 0x0101_0026,
};
const SCHEME: AndroidAttr = AndroidAttr {
    name: "scheme",
    id: 0x0101_0027,
};
const HOST: AndroidAttr = AndroidAttr {
    name: "host",
    id: 0x0101_0028,
};
const PORT: AndroidAttr = AndroidAttr {
    name: "port",
    id: 0x0101_0029,
};
const PATH: AndroidAttr = AndroidAttr {
    name: "path",
    id: 0x0101_002a,
};
const PATH_PREFIX: AndroidAttr = AndroidAttr {
    name: "pathPrefix",
    id: 0x0101_002b,
};
const PATH_PATTERN: AndroidAttr = AndroidAttr {
    name: "pathPattern",
    id: 0x0101_002c,
};
const CATEGORY_DEFAULT: &str = "android.intent.category.DEFAULT";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ActivityFilter {
    /// Its activity or alias, by declaration index.
    pub(super) activity: usize,
    pub(super) exported: bool,
    pub(super) actions: Vec<String>,
    pub(super) categories: Vec<String>,
    pub(super) types: Vec<String>,
    pub(super) schemes: Vec<String>,
    /// Something that is not compared: a host, a path or a resource.
    pub(super) narrowed: bool,
    /// Part of that is not a host, a port or a path in the manifest itself.
    pub(super) unread: bool,
}

/// What an Intent asks for, besides who sent it.
pub(crate) struct Wanted<'a> {
    pub(crate) action: &'a str,
    pub(crate) categories: &'a [String],
    pub(crate) mime_type: Option<&'a str>,
    pub(crate) scheme: Option<&'a str>,
}

impl ActivityFilter {
    /// All `<data>` of a filter add up.
    pub(super) fn add_data(&mut self, attributes: &[Attribute]) {
        for attribute in attributes {
            let one = std::slice::from_ref(attribute);
            if let Some(Value::Str(text)) = find(one, MIME_TYPE) {
                self.types.push(text.clone());
                continue;
            }
            match find(one, SCHEME) {
                Some(Value::Str(text)) => self.schemes.push(text.clone()),
                _ => {
                    self.narrowed = true;
                    self.unread |= ![HOST, PORT, PATH, PATH_PREFIX, PATH_PATTERN]
                        .into_iter()
                        .any(|place| {
                            matches!(find(one, place), Some(Value::Str(_) | Value::Int(_)))
                        });
                }
            }
        }
    }

    /// With `MATCH_DEFAULT_ONLY`, as every start of an activity asks.
    pub(super) fn accepts(&self, wanted: &Wanted<'_>) -> bool {
        self.actions.iter().any(|action| action == wanted.action)
            && self.categories.iter().any(|c| c == CATEGORY_DEFAULT)
            && (wanted.categories.iter()).all(|c| self.categories.contains(c))
            && self.accepts_data(wanted)
    }

    /// `matchData` up to the authorities.
    pub(super) fn accepts_data(&self, wanted: &Wanted<'_>) -> bool {
        if self.types.is_empty() && self.schemes.is_empty() {
            return wanted.mime_type.is_none() && wanted.scheme.is_none();
        }
        let scheme = wanted.scheme.unwrap_or_default();
        let scheme = if self.schemes.is_empty() {
            // A type alone takes the data that has one by its nature.
            matches!(scheme, "" | "content" | "file")
        } else {
            self.schemes.iter().any(|s| s == scheme)
        };
        scheme
            && match wanted.mime_type {
                Some(kind) => self.types.iter().any(|t| same_type(t, kind)),
                None => self.types.is_empty(),
            }
    }
}

/// `findMimeType`: either side may leave the subtype, or everything, open.
fn same_type(declared: &str, wanted: &str) -> bool {
    if declared == wanted || declared == "*/*" || wanted == "*/*" {
        return true;
    }
    let (Some((base, sub)), Some((asked, asked_sub))) =
        (declared.split_once('/'), wanted.split_once('/'))
    else {
        return false;
    };
    base == asked && (sub == "*" || asked_sub == "*")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(types: &[&str], schemes: &[&str]) -> ActivityFilter {
        let own = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
        ActivityFilter {
            actions: own(&["android.intent.action.EDIT"]),
            categories: own(&[CATEGORY_DEFAULT]),
            types: own(types),
            schemes: own(schemes),
            ..Default::default()
        }
    }

    #[test]
    fn a_filter_matches_types_and_schemes_like_r1() {
        let ask = |filter: &ActivityFilter, mime_type, scheme| {
            filter.accepts(&Wanted {
                action: "android.intent.action.EDIT",
                categories: &[],
                mime_type,
                scheme,
            })
        };
        let image = filter(&["image/*"], &[]);
        assert!(ask(&image, Some("image/jpeg"), Some("content")));
        assert!(ask(&image, Some("image/*"), None));
        assert!(ask(&image, Some("*/*"), Some("file")));
        assert!(!ask(&image, Some("video/mp4"), Some("content")));
        assert!(!ask(&image, Some("image/jpeg"), Some("https")));
        assert!(!ask(&image, None, Some("content")));

        assert!(ask(&filter(&["*/*"], &[]), Some("text/plain"), None));
        let exact = filter(&["image/png"], &["content"]);
        assert!(ask(&exact, Some("image/*"), Some("content")));
        assert!(!ask(&exact, Some("image/png"), Some("file")));
        assert!(!ask(&exact, Some("image/png"), None));

        let bare = filter(&[], &[]);
        assert!(ask(&bare, None, None));
        assert!(!ask(&bare, Some("image/png"), None));
        assert!(!ask(&bare, None, Some("content")));
        assert!(ask(&filter(&[], &["geo"]), None, Some("geo")));
        assert!(!ask(&filter(&[], &["geo"]), Some("a/b"), Some("geo")));
    }

    #[test]
    fn every_start_needs_the_default_category() {
        let mut filter = filter(&[], &[]);
        let wanted = |action, categories| Wanted {
            action,
            categories,
            mime_type: None,
            scheme: None,
        };
        assert!(filter.accepts(&wanted("android.intent.action.EDIT", &[])));
        assert!(!filter.accepts(&wanted("android.intent.action.CROP", &[])));
        let other = ["other".to_string()];
        assert!(!filter.accepts(&wanted("android.intent.action.EDIT", &other)));
        filter.categories.clear();
        assert!(!filter.accepts(&wanted("android.intent.action.EDIT", &[])));
    }
}
