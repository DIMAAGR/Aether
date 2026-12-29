//! ResolveInfo discriminants, intent filters and provider path projections.
//! The package authority has already selected the visible components.
use super::super::{axml::Value, manifest::ServiceFilter};
use super::{ActivityInfo, ComponentInfo, ServiceInfo, primitives::Out};
use crate::subsystems::android::binder::wire::Writer;
#[cfg(test)]
use {
    super::primitives::{In, bad},
    crate::subsystems::android::binder::wire::Reader,
    std::io,
};

impl ActivityInfo {
    pub(in super::super) fn resolve_info(&self, matched: &Matched<'_>, writer: &mut Writer) {
        resolve_info(1, |writer| self.write_to(writer), matched, writer);
    }
}

impl ServiceInfo {
    pub(in super::super) fn resolve_info(&self, matched: &Matched<'_>, writer: &mut Writer) {
        resolve_info(2, |writer| self.write_to(writer), matched, writer);
    }
}

/// How an Intent found a component: `ResolveInfo.match`, and the filter with
/// what the answer copies from it. A named component has neither.
#[derive(Default)]
pub(in super::super) struct Matched<'a> {
    pub(in super::super) code: i32,
    pub(in super::super) filter: Option<&'a ServiceFilter>,
    /// `GET_RESOLVED_FILTER`.
    pub(in super::super) whole: bool,
}

impl<'a> Matched<'a> {
    /// MATCH_CATEGORY_EMPTY with the normal adjustment, or none when the
    /// Intent names its component.
    pub(in super::super) fn new(filter: Option<&'a ServiceFilter>, whole: bool) -> Self {
        Self {
            code: if filter.is_some() { 0x0010_8000 } else { 0 },
            filter,
            whole,
        }
    }
}

/// `IntentFilter.writeToParcel` of a filter without data.
fn write_filter(filter: &ServiceFilter, writer: &mut Writer) {
    fn list(values: &[impl AsRef<str>], writer: &mut Writer) {
        writer.i32(values.len() as i32);
        for value in values {
            writer.string(value.as_ref());
        }
    }
    list(&filter.actions, writer);
    writer.i32(i32::from(!filter.categories.is_empty()));
    if !filter.categories.is_empty() {
        // addCategory keeps only the first occurrence, in declaration order.
        let mut categories = Vec::with_capacity(filter.categories.len());
        for category in &filter.categories {
            if !categories.contains(&category) {
                categories.push(category);
            }
        }
        list(&categories, writer);
    }
    // Schemes, static types, types, groups, specific parts, authorities, paths.
    for _ in 0..7 {
        writer.i32(0);
    }
    // Partial types twice, verification and instant apps, then the order.
    writer.i32(filter.priority).i32(0).i32(0).i32(0).i32(0);
    // Neither extras nor relative groups.
    writer.i32(filter.order).i32(0).i32(0);
}

/// `ResolveInfo` of an activity or receiver (1) or of a service (2).
fn resolve_info(
    kind: i32,
    info: impl FnOnce(&mut Writer),
    matched: &Matched<'_>,
    writer: &mut Writer,
) {
    let filter = matched.filter;
    writer.i32(kind);
    info(writer);
    match filter.filter(|_| matched.whole) {
        Some(filter) => {
            writer.i32(1);
            write_filter(filter, writer);
        }
        None => {
            writer.i32(0);
        }
    }
    // Priority and no preferred order, then the match and no specific index.
    writer.i32(filter.map_or(0, |f| f.priority)).i32(0);
    writer.i32(matched.code).i32(-1);
    // The label as a resource or a plain CharSequence, icon and package.
    let (resource, text) = match filter.and_then(|f| f.label.as_ref()) {
        Some(Value::Reference(id)) => (*id, None),
        Some(Value::Str(text)) => (0, Some(text.as_str())),
        _ => (0, None),
    };
    writer.i32(resource as i32).i32(1).string8(text);
    writer
        .i32(filter.map_or(0, |f| f.icon) as i32)
        .string8(None);
    // UserHandle.USER_CURRENT, system, noResourceId, iconResourceId,
    // handleAllWebDataURI, auto resolution, instant app and the user.
    writer.i32(-2);
    for _ in 0..7 {
        writer.i32(0);
    }
}

/// `PatternMatcher` without a parsed pattern, which only the advanced glob
/// has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathPattern {
    pub(crate) path: String,
    pub(crate) kind: i32,
}

impl PathPattern {
    pub(crate) const LITERAL: i32 = 0;
    pub(crate) const PREFIX: i32 = 1;
    pub(crate) const SIMPLE_GLOB: i32 = 2;

    /// `PatternMatcher.match`.
    pub(crate) fn accepts(&self, path: &str) -> bool {
        match self.kind {
            Self::LITERAL => path == self.path,
            Self::PREFIX => path.starts_with(&self.path),
            _ => {
                let (pattern, path): (Vec<_>, Vec<_>) =
                    (self.path.chars().collect(), path.chars().collect());
                glob(&pattern, &path)
            }
        }
    }

    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let pattern = Self {
            path: r.s16()?.ok_or_else(bad)?,
            kind: r.int()?,
        };
        r.absent()?;
        Ok(pattern)
    }

    fn write(&self, w: &mut Out<'_>) {
        w.s16(Some(&self.path));
        w.int(self.kind);
        w.absent();
    }
}

/// `PatternMatcher.PATTERN_SIMPLE_GLOB`: `*` repeats the character before
/// it, `.*` takes anything and a backslash keeps the next one as it is.
fn glob(pattern: &[char], text: &[char]) -> bool {
    let (one, rest, any) = match pattern {
        [] => return text.is_empty(),
        ['\\', next, rest @ ..] => (*next, rest, false),
        ['.', rest @ ..] => ('.', rest, true),
        [next, rest @ ..] => (*next, rest, false),
    };
    let same = |found: &char| any || *found == one;
    if let ['*', rest @ ..] = rest {
        let run = text.iter().take_while(|found| same(found)).count();
        return (0..=run).any(|taken| glob(rest, &text[taken..]));
    }
    text.first().is_some_and(same) && glob(rest, &text[1..])
}

/// `PathPermission`: what a part of a provider asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PathPermission {
    pub(crate) pattern: PathPattern,
    pub(crate) read: Option<String>,
    pub(crate) write: Option<String>,
}

/// Android 15 r1 `ProviderInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProviderInfo {
    pub(crate) component: ComponentInfo,
    pub(crate) authority: Option<String>,
    pub(crate) read_permission: Option<String>,
    pub(crate) write_permission: Option<String>,
    pub(crate) grant_uri_permissions: bool,
    pub(crate) force_uri_permissions: bool,
    /// Null, not empty, when nobody asked for them.
    pub(crate) uri_permission_patterns: Option<Vec<PathPattern>>,
    pub(crate) path_permissions: Option<Vec<PathPermission>>,
    pub(crate) multiprocess: bool,
    pub(crate) init_order: i32,
    pub(crate) flags: i32,
    pub(crate) syncable: bool,
}

impl ProviderInfo {
    #[cfg(test)]
    fn read(r: &mut In<'_, '_>) -> io::Result<Self> {
        let component = ComponentInfo::read(r)?;
        Self::read_tail(r, component)
    }

    #[cfg(test)]
    fn read_tail(r: &mut In<'_, '_>, component: ComponentInfo) -> io::Result<Self> {
        let authority = r.s8()?;
        let read_permission = r.s8()?;
        let write_permission = r.s8()?;
        let grant_uri_permissions = r.flag()?;
        let force_uri_permissions = r.flag()?;
        let uri_permission_patterns = r.typed_array(PathPattern::read)?;
        let path_permissions = r.typed_array(|r| {
            Ok(PathPermission {
                pattern: PathPattern::read(r)?,
                read: r.s16()?,
                write: r.s16()?,
            })
        })?;
        Ok(Self {
            component,
            authority,
            read_permission,
            write_permission,
            grant_uri_permissions,
            force_uri_permissions,
            uri_permission_patterns,
            path_permissions,
            multiprocess: r.flag()?,
            init_order: r.int()?,
            flags: r.int()?,
            syncable: r.flag()?,
        })
    }

    fn write(&self, w: &mut Out<'_>) {
        self.write_squashed(w, &mut None);
    }

    pub(super) fn write_squashed(&self, w: &mut Out<'_>, first: &mut Option<usize>) {
        self.component.write_squashed(w, first);
        w.s8(self.authority.as_deref());
        w.s8(self.read_permission.as_deref());
        w.s8(self.write_permission.as_deref());
        w.flag(self.grant_uri_permissions);
        w.flag(self.force_uri_permissions);
        w.typed(self.uri_permission_patterns.as_deref(), |w, pattern| {
            pattern.write(w);
        });
        w.typed(self.path_permissions.as_deref(), |w, permission| {
            permission.pattern.write(w);
            w.s16(permission.read.as_deref());
            w.s16(permission.write.as_deref());
        });
        w.flag(self.multiprocess);
        w.int(self.init_order);
        w.int(self.flags);
        w.flag(self.syncable);
    }

    /// `ProviderInfoList.writeToParcel`, a typed list that allows squashing.
    pub(crate) fn write_list(providers: &[Self], writer: &mut Writer) {
        let mut first = None;
        Out(writer).typed(Some(providers), |w, provider| {
            provider.write_squashed(w, &mut first);
        });
    }

    #[cfg(test)]
    pub(crate) fn read_list(reader: &mut Reader<'_>) -> io::Result<Vec<Self>> {
        let mut r = In(reader);
        let mut first = None;
        (0..r.int()?)
            .map(|_| {
                if r.int()? != 1 {
                    return Err(bad());
                }
                let component = ComponentInfo::read_squashed(&mut r, &mut first)?;
                Self::read_tail(&mut r, component)
            })
            .collect()
    }

    /// `ProviderInfo.writeToParcel` inside a larger parcel.
    #[cfg(test)]
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> io::Result<Self> {
        Self::read(&mut In(reader))
    }

    pub(crate) fn write_to(&self, writer: &mut Writer) {
        self.write(&mut Out(writer));
    }
}
