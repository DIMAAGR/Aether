//! Resolve a name only after the full crate has been collected. Otherwise a
//! late declaration or a separate source file can hide an earlier dependency.
use super::{Graph, join, normalize};
use std::collections::BTreeSet;
use syn::ext::IdentExt;

/// Blocks are lexical scopes, but self and super always name modules.
pub(super) fn module(scope: &str) -> &str {
    scope.split_once("::#").map_or(scope, |(path, _)| path)
}

impl Graph {
    fn qualify(&self, mut scope: &str, path: &str) -> String {
        let head = path.split("::").next().unwrap_or_default();
        if matches!(head, "crate" | "self" | "super" | "") {
            return normalize(module(scope), path);
        }
        loop {
            let local = join(scope, head);
            if self.modules.contains(&local) || self.aliases.contains_key(&local) {
                return join(scope, path);
            }
            if scope == module(scope) {
                return path.into();
            }
            scope = scope.rsplit_once("::").unwrap().0;
        }
    }

    // A path through an external reexport can legitimately end outside the
    // crate. Validate its original local prefix as well as the resolved path.
    pub(super) fn missing(&self, scope: &str, path: &str, resolved: &str) -> bool {
        let local = matches!(path.split("::").next(), Some("crate" | "self" | "super"));
        if local && self.absent_member(&self.qualify(scope, path)) {
            return true;
        }
        let root = resolved.split("::").next().unwrap_or_default();
        self.modules.contains(root) && self.absent_member(resolved)
    }

    fn absent_member(&self, path: &str) -> bool {
        if path.is_empty() || path.starts_with("::") {
            return false;
        }
        let mut scope = String::new();
        for part in path.split("::") {
            let prefix = join(&scope, part);
            if self.modules.contains(&prefix) {
                scope = prefix;
                continue;
            }
            // Associated items and enum variants require type information.
            // Once a declared item is reached the module lookup is complete.
            return !self.aliases.contains_key(&prefix)
                && !self
                    .names
                    .get(&scope)
                    .is_some_and(|names| names.contains_key(part));
        }
        false
    }

    // Replace only the matched prefix. Its target is relative to the scope
    // that introduced the name, even if the caller lives in another layer.
    pub(super) fn resolve(&self, scope: &str, path: &str) -> Option<String> {
        self.resolve_path(scope, path, false)
    }

    fn resolve_path(&self, scope: &str, path: &str, glob: bool) -> Option<String> {
        let mut full = self.qualify(scope, path);
        let mut seen = BTreeSet::new();
        loop {
            let mut prefix = full.as_str();
            loop {
                if let Some(bindings) = self.aliases.get(prefix) {
                    if bindings.len() != 1 {
                        return None;
                    }
                    let (declared, target) = bindings.first()?;
                    let next = self.qualify(declared, target);
                    // In `mod foo; use foo::foo;`, foo() is a value but
                    // foo::bar() and foo::* use the declared module. Only
                    // separate the two after witnessing a function target.
                    if let Some(functions) = &self.site_functions
                        && (glob || prefix != full)
                        && self.modules.contains(prefix)
                    {
                        return functions.contains(&next).then_some(full);
                    }
                    if !seen.insert(prefix.to_owned()) {
                        return None;
                    }
                    // An alias for the crate root consumes the separator too.
                    full = match full[prefix.len()..].strip_prefix("::") {
                        Some(tail) => join(&next, tail),
                        None => next,
                    };
                    break;
                }
                let Some((parent, _)) = prefix.rsplit_once("::") else {
                    return Some(full);
                };
                prefix = parent;
            }
        }
    }
}

pub(super) struct Glob {
    pub scope: String,
    pub path: String,
    pub site: String,
    pub visible: String,
}

// A private item is still visible to a nested module importing super::*.
// Use a complete component boundary so foo never grants access to foobar.
pub(super) fn visibility(scope: &str, vis: &syn::Visibility) -> String {
    match vis {
        syn::Visibility::Public(_) => String::new(),
        syn::Visibility::Inherited => scope.to_owned(),
        syn::Visibility::Restricted(v) => {
            let path = v
                .path
                .segments
                .iter()
                .map(|s| s.ident.unraw().to_string())
                .collect::<Vec<_>>()
                .join("::");
            normalize(module(scope), &path)
        }
    }
}

fn visible(scope: &str, from: &str) -> bool {
    from.is_empty()
        || scope == from
        || scope
            .strip_prefix(from)
            .is_some_and(|tail| tail.starts_with("::"))
}

impl Graph {
    pub(super) fn declare(&mut self, scope: &str, item: &syn::Item) {
        use syn::Item::*;
        let (name, vis) = match item {
            Const(i) => (&i.ident, &i.vis),
            Enum(i) => (&i.ident, &i.vis),
            Fn(i) => (&i.sig.ident, &i.vis),
            Mod(i) => (&i.ident, &i.vis),
            Static(i) => (&i.ident, &i.vis),
            Struct(i) => (&i.ident, &i.vis),
            Trait(i) => (&i.ident, &i.vis),
            TraitAlias(i) => (&i.ident, &i.vis),
            Type(i) => (&i.ident, &i.vis),
            Union(i) => (&i.ident, &i.vis),
            _ => return,
        };
        self.names
            .entry(scope.into())
            .or_default()
            .insert(name.unraw().to_string(), visibility(scope, vis));
    }

    // Proof for enum globs only. Check each reexport from its own declaring
    // scope so a private implementation module may expose a public enum,
    // without making a direct path into that private module accessible.
    fn enum_source(
        &self,
        scope: &str,
        path: &str,
        exposed: &str,
        budget: &mut usize,
    ) -> Option<String> {
        *budget = budget.checked_sub(1)?;
        let mut parts = path.split("::").peekable();
        let head = *parts.peek()?;
        let mut base = match head {
            "crate" => {
                parts.next();
                String::new()
            }
            "self" => {
                parts.next();
                module(scope).to_owned()
            }
            "super" => {
                let mut parent = module(scope);
                while parts.peek() == Some(&"super") {
                    if parent.is_empty() {
                        return None;
                    }
                    parent = parent.rsplit_once("::").map_or("", |(p, _)| p);
                    parts.next();
                }
                parent.to_owned()
            }
            _ => {
                let mut current = scope;
                while !self
                    .names
                    .get(current)
                    .is_some_and(|names| names.contains_key(head))
                {
                    if current == module(current) {
                        return None;
                    }
                    current = current.rsplit_once("::")?.0;
                }
                current.to_owned()
            }
        };
        while let Some(part) = parts.next() {
            let access = self.names.get(&base)?.get(part)?;
            // An alias can expose a public leaf through a private module,
            // but cannot widen the visibility of the leaf itself.
            if !visible(scope, access) || (parts.peek().is_none() && !visible(exposed, access)) {
                return None;
            }
            let key = join(&base, part);
            if let Some(bindings) = self.aliases.get(&key) {
                if bindings.len() != 1 {
                    return None;
                }
                let (_, next) = bindings.first()?;
                base = self.enum_source(&base, next, access, budget)?;
            } else {
                base = key;
            }
        }
        Some(base)
    }

    fn glob_target(&self, glob: &Glob) -> Option<String> {
        let target = self.resolve_path(&glob.scope, &glob.path, true)?;
        if target != glob.scope && self.modules.contains(&target) {
            return Some(target);
        }
        if self.site_variants.is_empty() {
            return None;
        }
        let source = self.enum_source(&glob.scope, &glob.path, &glob.visible, &mut 32)?;
        self.site_variants.contains_key(&source).then_some(source)
    }

    fn publish_glob(&mut self, glob: &Glob, target: &str, name: String) -> bool {
        let key = join(&glob.scope, &name);
        let path = join("crate", &join(target, &name));
        let bindings = self.aliases.entry(key.clone()).or_default();
        if !bindings.insert((String::new(), path.clone())) {
            return false;
        }
        if bindings.len() > 1 {
            self.gaps
                .insert(format!("ambiguous glob {} {key}", glob.site));
        }
        self.names
            .entry(glob.scope.clone())
            .or_default()
            .insert(name, glob.visible.clone());
        self.uses
            .push((glob.scope.clone(), path, glob.site.clone()));
        true
    }

    // Only explicit declarations shadow a glob. Iterate until no new binding
    // can be published, since a facade can glob a second facade in another file.
    pub(super) fn expand_globs(&mut self) {
        let globs = std::mem::take(&mut self.globs);
        let mut explicit = BTreeSet::new();
        for glob in &globs {
            if let Some(names) = self.names.get(&glob.scope) {
                explicit.extend(names.keys().map(|name| join(&glob.scope, name)));
            }
        }
        loop {
            let mut changed = false;
            for glob in &globs {
                let Some(target) = self.glob_target(glob) else {
                    continue;
                };
                let candidates: Vec<_> = if let Some(variants) = self.site_variants.get(&target) {
                    variants
                        .iter()
                        .filter(|name| !explicit.contains(&join(&glob.scope, name)))
                        .cloned()
                        .collect()
                } else if let Some(items) = self.names.get(&target) {
                    items
                        .iter()
                        .filter(|(name, access)| {
                            visible(&glob.scope, access)
                                && !explicit.contains(&join(&glob.scope, name))
                        })
                        .map(|(name, _)| name.clone())
                        .collect()
                } else {
                    continue;
                };
                for name in candidates {
                    changed |= self.publish_glob(glob, &target, name);
                }
            }
            if !changed {
                break;
            }
        }
        for glob in globs {
            if self.glob_target(&glob).is_none() {
                self.gaps
                    .insert(format!("unresolved glob {} {}", glob.site, glob.path));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod reconstrucao_resolucao;
}
