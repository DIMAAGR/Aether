//! Enforce ownership inside the runtime crate. Cargo's package graph cannot
//! see a dependency from one of its modules back into another.
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    Attribute, Meta, UseTree,
    spanned::Spanned,
    visit::{self, Visit},
};
pub(crate) type Edges = BTreeSet<(String, String)>;

#[derive(Default)]
pub(crate) struct Graph {
    modules: BTreeSet<String>,
    pub(crate) children: Vec<(String, Option<String>)>,
    aliases: BTreeMap<String, String>,
    uses: Vec<(String, String, String)>,
    gaps: BTreeSet<String>,
}

fn allowed(source: &str, target: &str) -> bool {
    include_str!("policy.tsv")
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once('\t'))
        .any(|(owner, deps)| owner == source && deps.split(',').any(|item| item == target))
}

fn owner(path: &str) -> Option<String> {
    let mut parts = path.split("::");
    match parts.next()? {
        head @ ("core" | "subsystems") => Some(format!("{head}/{}", parts.next()?)),
        head @ ("platforms" | "shared" | "cli") => Some(head.to_owned()),
        _ => None,
    }
}

/// Conditions are evaluated for the guest runtime's macOS ARM64 host. Unknown
/// predicates must stay visible as coverage gaps, even in an otherwise clean run.
fn condition(meta: &Meta, features: &[&str]) -> Option<bool> {
    let key = meta.path().get_ident()?.to_string();
    match meta {
        Meta::Path(_) => match key.as_str() {
            "test" | "windows" => Some(false),
            "unix" => Some(true),
            _ => None,
        },
        Meta::NameValue(pair) => {
            let syn::Expr::Lit(lit) = &pair.value else {
                return None;
            };
            let syn::Lit::Str(value) = &lit.lit else {
                return None;
            };
            let value = value.value();
            Some(match key.as_str() {
                "feature" => features.contains(&value.as_str()),
                "target_os" => value == "macos",
                "target_arch" => value == "aarch64",
                "target_family" => value == "unix",
                "target_pointer_width" => value == "64",
                "target_vendor" => value == "apple",
                "target_endian" => value == "little",
                _ => return None,
            })
        }
        Meta::List(list) => {
            let nested = list
                .parse_args_with(
                    syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
                )
                .ok()?;
            let states = nested
                .iter()
                .map(|m| condition(m, features))
                .collect::<Option<Vec<_>>>()?;
            match key.as_str() {
                "all" => Some(states.iter().all(|v| *v)),
                "any" => Some(states.iter().any(|v| *v)),
                "not" if states.len() == 1 => Some(!states[0]),
                _ => None,
            }
        }
    }
}

struct Collector<'a> {
    graph: &'a mut Graph,
    module: String,
    file: &'a str,
    features: &'a [&'a str],
}

fn join(prefix: &str, tail: &str) -> String {
    if prefix.is_empty() {
        tail.into()
    } else {
        format!("{prefix}::{tail}")
    }
}

impl Collector<'_> {
    fn enabled(&mut self, attrs: &[Attribute]) -> bool {
        for a in attrs.iter().filter(|a| a.path().is_ident("cfg")) {
            match a
                .parse_args()
                .ok()
                .and_then(|m| condition(&m, self.features))
            {
                Some(false) => return false,
                Some(true) => (),
                None => {
                    self.graph.gaps.insert(format!(
                        "unresolved cfg {}:{}",
                        self.file,
                        a.span().start().line
                    ));
                }
            }
        }
        true
    }

    fn import(&mut self, tree: &UseTree, prefix: &str, line: usize) {
        let (path, alias) = match tree {
            UseTree::Path(p) => {
                return self.import(&p.tree, &join(prefix, &p.ident.to_string()), line);
            }
            UseTree::Group(g) => return g.items.iter().for_each(|t| self.import(t, prefix, line)),
            UseTree::Name(n) if n.ident == "self" => (
                prefix.to_owned(),
                prefix.rsplit("::").next().map(str::to_owned),
            ),
            UseTree::Name(n) => (
                join(prefix, &n.ident.to_string()),
                Some(n.ident.to_string()),
            ),
            UseTree::Rename(n) => (
                if n.ident == "self" {
                    prefix.to_owned()
                } else {
                    join(prefix, &n.ident.to_string())
                },
                Some(n.rename.to_string()),
            ),
            UseTree::Glob(_) => {
                self.graph
                    .gaps
                    .insert(format!("unresolved glob {}:{line} {prefix}", self.file));
                (prefix.to_owned(), None)
            }
        };
        let canonical = normalize(&self.module, &path);
        if let Some(name) = alias.filter(|n| n != "_") {
            let key = join(&self.module, &name);
            if canonical != key {
                self.graph.aliases.insert(key, canonical);
            }
        }
        self.graph
            .uses
            .push((self.module.clone(), path, format!("{}:{line}", self.file)));
    }
}

fn normalize(scope: &str, path: &str) -> String {
    let mut parts = path.split("::").peekable();
    let mut base = scope;
    match parts.peek() {
        Some(&"crate") => {
            parts.next();
            base = "";
        }
        Some(&"self") => {
            parts.next();
        }
        Some(&"super") => {
            while parts.peek() == Some(&"super") {
                parts.next();
                base = base.rsplit_once("::").map_or("", |p| p.0);
            }
        }
        _ => return path.into(),
    }
    parts.fold(base.to_owned(), |p, n| join(&p, n))
}

impl<'ast> Visit<'ast> for Collector<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        use syn::Item::*;
        let attrs = match item {
            Const(i) => &i.attrs,
            Enum(i) => &i.attrs,
            ExternCrate(i) => &i.attrs,
            Fn(i) => &i.attrs,
            ForeignMod(i) => &i.attrs,
            Impl(i) => &i.attrs,
            Macro(i) => &i.attrs,
            Mod(i) => &i.attrs,
            Static(i) => &i.attrs,
            Struct(i) => &i.attrs,
            Trait(i) => &i.attrs,
            TraitAlias(i) => &i.attrs,
            Type(i) => &i.attrs,
            Union(i) => &i.attrs,
            Use(i) => &i.attrs,
            _ => return,
        };
        if self.enabled(attrs) {
            visit::visit_item(self, item);
        }
    }
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        let parent = self.module.clone();
        self.module = join(&parent, &m.ident.to_string());
        self.graph.modules.insert(self.module.clone());
        if m.content.is_none() {
            let explicit = m.attrs.iter().find_map(|a| {
                if !a.path().is_ident("path") {
                    return None;
                }
                let syn::Meta::NameValue(pair) = &a.meta else {
                    return None;
                };
                let syn::Expr::Lit(lit) = &pair.value else {
                    return None;
                };
                let syn::Lit::Str(value) = &lit.lit else {
                    return None;
                };
                Some(value.value())
            });
            self.graph.children.push((self.module.clone(), explicit));
        }
        visit::visit_item_mod(self, m);
        self.module = parent;
    }
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.import(&item.tree, "", item.span().start().line);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if path.segments.len() > 1 {
            let name = path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect::<Vec<_>>()
                .join("::");
            self.graph.uses.push((
                self.module.clone(),
                name,
                format!("{}:{}", self.file, path.span().start().line),
            ));
        }
        visit::visit_path(self, path);
    }
}

impl Graph {
    pub(crate) fn add(&mut self, module: &str, file: &str, ast: &syn::File, features: &[&str]) {
        self.modules.insert(module.into());
        let mut collector = Collector {
            graph: self,
            module: module.into(),
            file,
            features,
        };
        if collector.enabled(&ast.attrs) {
            collector.visit_file(ast);
        }
    }

    // Resolve the longest matching prefix, then repeat. A reexport may itself name
    // another alias. Bound expansion so malformed input cannot trap the checker.
    fn resolve(&self, scope: &str, path: &str) -> Option<String> {
        let head = path.split("::").next()?;
        let local = join(scope, head);
        let mut full = if self.modules.contains(&local) || self.aliases.contains_key(&local) {
            join(scope, path)
        } else {
            normalize(scope, path)
        };
        for _ in 0..64 {
            let mut prefix = full.as_str();
            loop {
                if let Some(target) = self.aliases.get(prefix) {
                    full = format!("{target}{}", &full[prefix.len()..]);
                    break;
                }
                if let Some((parent, _)) = prefix.rsplit_once("::") {
                    prefix = parent;
                } else {
                    return Some(full);
                }
            }
        }
        None
    }

    pub(crate) fn finish(self) -> (Edges, Vec<String>) {
        let mut edges = Edges::new();
        let mut issues = self.gaps.clone();
        for (module, path, site) in &self.uses {
            let Some(source) = owner(module) else {
                continue;
            };
            let Some(resolved) = self.resolve(module, path) else {
                issues.insert(format!("unresolved alias {site} {path}"));
                continue;
            };
            let root = resolved.split("::").next().unwrap_or_default();
            if !self.modules.contains(root) {
                if path.starts_with("crate::") {
                    issues.insert(format!("unresolved import {site} {path}"));
                }
                continue;
            }
            let Some(target) = owner(&resolved) else {
                continue;
            };
            if source == target {
                continue;
            }
            if !allowed(&source, &target) {
                issues.insert(format!("forbidden {site} {source} -> {target} via {path}"));
            }
            edges.insert((source, target));
        }
        // Close the graph on owners, not on individual call sites. Snapshot
        // only the incoming and outgoing sets so adding a route cannot change
        // the iteration in progress.
        let mut reach = edges.clone();
        for via in edges.iter().map(|p| &p.0).collect::<BTreeSet<_>>() {
            let before: Vec<_> = reach
                .iter()
                .filter(|p| &p.1 == via)
                .map(|p| p.0.clone())
                .collect();
            let after: Vec<_> = reach
                .iter()
                .filter(|p| &p.0 == via)
                .map(|p| p.1.clone())
                .collect();
            for a in before {
                for b in &after {
                    reach.insert((a.clone(), b.clone()));
                }
            }
        }
        for (a, b) in &edges {
            if reach.contains(&(b.clone(), a.clone())) {
                issues.insert(format!("cycle {a} -> {b}"));
            }
        }
        (edges, issues.into_iter().collect())
    }
}

#[cfg(test)]
fn inspect(file: &syn::File, features: &[&str]) -> (Edges, Vec<String>) {
    let mut graph = Graph::default();
    graph.add("", "fixture.rs", file, features);
    graph.finish()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_alias_and_reexport_without_importing_tests() {
        let file = syn::parse_file(
            r#"
            mod core { pub mod app { pub use crate::shared::Value; pub struct Handle; } }
            pub use crate::core::app as launcher;
            mod shared {
                pub struct Value;
                use crate::launcher as entry;
                fn take(_: entry::Handle) {}
                mod core { pub struct Local; }
                fn keep(_: core::Local) {}
                #[cfg(test)] use crate::platforms::memory;
            }
            mod platforms { pub struct memory; }
        "#,
        )
        .unwrap();
        let (edges, problems) = inspect(&file, &[]);
        assert_eq!(
            edges,
            Edges::from([
                ("shared".into(), "core/app".into()),
                ("core/app".into(), "shared".into()),
            ])
        );
        assert!(problems.iter().any(|p| p.contains("forbidden")
            && p.contains("shared")
            && p.contains("core/app")
            && p.contains(":6")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("cycle") && p.contains("shared") && p.contains("core/app"))
        );
    }

    #[test]
    fn selects_profile_and_detects_unresolved_aliases() {
        let file=syn::parse_file(r#"
            mod platforms { #[cfg(all(feature="keystore",not(test)))] use super::core::app::Config; }
            mod core { pub mod app { pub struct Config; } }
            mod shared { use crate::missing::item; }
        "#).unwrap();
        let (off, issues) = inspect(&file, &[]);
        assert!(
            issues
                .iter()
                .any(|p| p.contains("unresolved") && p.contains("missing"))
        );
        assert!(off.is_empty());
        let (on, issues) = inspect(&file, &["keystore"]);
        assert_eq!(on, Edges::from([("platforms".into(), "core/app".into())]));
        assert!(issues.iter().any(|p| p.contains("forbidden")));
    }
}
