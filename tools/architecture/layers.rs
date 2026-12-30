//! Enforce ownership inside the runtime crate. Cargo's package graph cannot
//! see a dependency from one of its modules back into another.
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    UseTree,
    ext::IdentExt,
    spanned::Spanned,
    visit::{self, Visit},
};
mod conditions;
mod resolution;
pub(crate) use conditions::site_selection;

pub(crate) type Edges = BTreeSet<(String, String)>;

#[derive(Default)]
pub(crate) struct Graph {
    modules: BTreeSet<String>,
    // Only the site visitor gathers value declarations. Layer policy keeps
    // its conservative lookup even if a module has a same-named import.
    site_functions: Option<BTreeSet<String>>,
    // Enum constructors do not create modules or dependency graph nodes.
    site_variants: BTreeMap<String, BTreeSet<String>>,
    pub(crate) children: Vec<(String, Option<String>)>,
    aliases: BTreeMap<String, BTreeSet<(String, String)>>,
    blocks: usize,
    names: BTreeMap<String, BTreeMap<String, String>>,
    globs: Vec<resolution::Glob>,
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

struct Collector<'a> {
    graph: &'a mut Graph,
    module: String,
    file: &'a str,
    features: &'a [&'a str],
}

fn join(prefix: &str, tail: &str) -> String {
    if prefix == "::" {
        format!("::{tail}")
    } else if prefix.is_empty() {
        tail.into()
    } else {
        format!("{prefix}::{tail}")
    }
}

impl Collector<'_> {
    fn import(&mut self, tree: &UseTree, prefix: &str, line: usize, visibility: &str) {
        let (path, alias) = match tree {
            UseTree::Path(p) => {
                return self.import(
                    &p.tree,
                    &join(prefix, &p.ident.unraw().to_string()),
                    line,
                    visibility,
                );
            }
            UseTree::Group(g) => {
                return g
                    .items
                    .iter()
                    .for_each(|t| self.import(t, prefix, line, visibility));
            }
            UseTree::Name(n) if n.ident == "self" => (
                prefix.to_owned(),
                prefix.rsplit("::").next().map(str::to_owned),
            ),
            UseTree::Name(n) => (
                join(prefix, &n.ident.unraw().to_string()),
                Some(n.ident.unraw().to_string()),
            ),
            UseTree::Rename(n) => (
                if n.ident == "self" {
                    prefix.to_owned()
                } else {
                    join(prefix, &n.ident.unraw().to_string())
                },
                Some(n.rename.unraw().to_string()),
            ),
            UseTree::Glob(_) => {
                self.graph.globs.push(resolution::Glob {
                    scope: self.module.clone(),
                    path: prefix.into(),
                    site: format!("{}:{line}", self.file),
                    visible: visibility.into(),
                });
                (prefix.to_owned(), None)
            }
        };
        let canonical = normalize(resolution::module(&self.module), &path);
        if let Some(name) = alias.filter(|n| n != "_") {
            self.graph
                .names
                .entry(self.module.clone())
                .or_default()
                .insert(name.clone(), visibility.into());
            let key = join(&self.module, &name);
            if canonical != key {
                self.graph
                    .aliases
                    .entry(key)
                    .or_default()
                    .insert((self.module.clone(), path.clone()));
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
    // Attributes also occur on expressions and parameters. Report uncertainty
    // there even when syn does not expose a common item with an attrs field.
    fn visit_attribute(&mut self, a: &'ast syn::Attribute) {
        self.selected(std::slice::from_ref(a));
    }
    fn visit_impl_item_fn(&mut self, method: &'ast syn::ImplItemFn) {
        if self.enabled(&method.attrs) {
            visit::visit_impl_item_fn(self, method);
        }
    }
    fn visit_trait_item_fn(&mut self, method: &'ast syn::TraitItemFn) {
        if self.enabled(&method.attrs) {
            visit::visit_trait_item_fn(self, method);
        }
    }
    fn visit_field(&mut self, field: &'ast syn::Field) {
        if self.enabled(&field.attrs) {
            visit::visit_field(self, field);
        }
    }
    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        if self.enabled(&variant.attrs) {
            visit::visit_variant(self, variant);
        }
    }
    fn visit_local(&mut self, local: &'ast syn::Local) {
        if self.enabled(&local.attrs) {
            visit::visit_local(self, local);
        }
    }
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
            self.graph.declare(&self.module, item);
            visit::visit_item(self, item);
        }
    }
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        let parent = self.module.clone();
        self.module = join(&parent, &m.ident.unraw().to_string());
        self.graph.modules.insert(self.module.clone());
        if m.content.is_none() {
            let explicit = self.selected(&m.attrs).path;
            self.graph.children.push((self.module.clone(), explicit));
        }
        visit::visit_item_mod(self, m);
        self.module = parent;
    }
    // A block import shadows a module import only in this block and its descendants.
    fn visit_block(&mut self, block: &'ast syn::Block) {
        let parent = self.module.len();
        self.graph.blocks += 1;
        self.module.push_str(&format!("::#{}", self.graph.blocks));
        visit::visit_block(self, block);
        self.module.truncate(parent);
    }
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let prefix = if item.leading_colon.is_some() {
            "::"
        } else {
            ""
        };
        self.import(
            &item.tree,
            prefix,
            item.span().start().line,
            &resolution::visibility(&self.module, &item.vis),
        );
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        if path.leading_colon.is_none() && path.segments.len() > 1 {
            let name = path
                .segments
                .iter()
                .map(|s| s.ident.unraw().to_string())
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
    // Sites use the same alias rules without adding binary or interface
    // modules to the runtime dependency graph. Resolve only after the walk.
    pub(crate) fn site_enum(&mut self, scope: &str, name: &str, variants: BTreeSet<String>) {
        self.site_variants.insert(join(scope, name), variants);
    }

    pub(crate) fn site_item(&mut self, scope: &str, file: &str, item: &syn::Item) {
        self.declare(scope, item);
        let functions = self.site_functions.get_or_insert_with(BTreeSet::new);
        if let syn::Item::Fn(f) = item {
            functions.insert(join(scope, &f.sig.ident.unraw().to_string()));
        }
        if let syn::Item::Mod(m) = item {
            self.modules
                .insert(join(scope, &m.ident.unraw().to_string()));
        }
        if let syn::Item::Use(u) = item {
            Collector {
                graph: self,
                module: scope.into(),
                file,
                features: &[],
            }
            .visit_item_use(u);
        }
    }

    pub(crate) fn site_imports(&mut self) -> impl Iterator<Item = &str> {
        self.modules.insert(String::new());
        self.expand_globs();
        self.gaps.iter().map(String::as_str)
    }

    pub(crate) fn site_target(&self, scope: &str, path: &str) -> Option<String> {
        self.resolve(scope, path)
    }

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

    pub(crate) fn finish(mut self) -> (Edges, Vec<String>) {
        self.expand_globs();
        let mut edges = Edges::new();
        let mut issues = self.gaps.clone();
        for (module, path, site) in &self.uses {
            let Some(resolved) = self.resolve(module, path) else {
                issues.insert(format!("unresolved alias {site} {path}"));
                continue;
            };
            if self.missing(module, path, &resolved) {
                issues.insert(format!("unresolved import {site} {path}"));
            }
            let Some(source) = owner(resolution::module(module)) else {
                continue;
            };
            if !self
                .modules
                .contains(resolved.split("::").next().unwrap_or_default())
            {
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
    fn core_policy_keeps_services_and_domain_within_rules() {
        assert!(allowed("core/services", "core/contracts"));
        assert!(allowed("core/domain", "core/constants"));
        assert!(!allowed("core/services", "core/domain"));
        assert!(!allowed("core/services", "core/constants"));
        assert!(!allowed("core/domain", "core/contracts"));
    }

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
