//! Static review signals for AET-242. Inputs are the driver's parsed Rust files.

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::BTreeMap;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Block, Expr, Meta, Signature, UseTree, Visibility};

#[derive(Default)]
struct Body {
    decisions: usize,
    level: usize,
    depth: usize,
}

impl<'ast> Visit<'ast> for Body {
    // A local function has its own row and must not inflate its enclosing body.
    fn visit_item(&mut self, _: &'ast syn::Item) {}

    fn visit_block(&mut self, block: &'ast Block) {
        self.level += 1;
        self.depth = self.depth.max(self.level);
        visit::visit_block(self, block);
        self.level -= 1;
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.decisions += match expr {
            Expr::If(_) | Expr::ForLoop(_) | Expr::While(_) | Expr::Loop(_) | Expr::Try(_) => 1,
            Expr::Binary(b) if matches!(b.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) => 1,
            Expr::Match(m) => m.arms.len().saturating_sub(1),
            _ => 0,
        };
        visit::visit_expr(self, expr);
    }
}

// Exclude a conditional item only when every possible build requires test.
// Unknown features and negated predicates are kept for review.
fn requires_test(meta: &Meta) -> bool {
    if meta.path().is_ident("test") {
        return true;
    }
    let Meta::List(list) = meta else { return false };
    let Ok(items) =
        list.parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
    else {
        return false;
    };
    (list.path.is_ident("all") && items.iter().any(requires_test))
        || (list.path.is_ident("any") && !items.is_empty() && items.iter().all(requires_test))
}

pub(crate) fn test_only(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test")
            || (attr.path().is_ident("cfg")
                && attr.parse_args::<Meta>().is_ok_and(|m| requires_test(&m)))
    })
}

#[derive(Default)]
struct Summary {
    count: usize,
    max_score: usize,
    max_depth: usize,
    max_lines: usize,
}

// Group by the complete keys rather than trusting hash equality. Literal values
// participate in the textual comparison but never appear in the report.
type Clones = BTreeMap<String, BTreeMap<String, Vec<String>>>;
// Match the phase-one Rust review threshold. A candidate is never a CI failure.
const MIN_BODY_BYTES: usize = 150;

fn shape(tokens: TokenStream, out: &mut String) {
    for token in tokens {
        match token {
            TokenTree::Group(g) => {
                let (open, close) = match g.delimiter() {
                    Delimiter::Brace => ('{', '}'),
                    Delimiter::Bracket => ('[', ']'),
                    Delimiter::Parenthesis => ('(', ')'),
                    Delimiter::None => ('«', '»'),
                };
                out.push(open);
                shape(g.stream(), out);
                out.push(close);
            }
            TokenTree::Punct(p) => out.push(p.as_char()),
            TokenTree::Literal(_) => out.push('#'),
            TokenTree::Ident(i) => match i.to_string().as_str() {
                word @ ("if" | "else" | "for" | "while" | "loop" | "in" | "match" | "break"
                | "continue" | "return" | "let" | "move" | "async" | "await" | "unsafe"
                | "mut" | "ref" | "as" | "const" | "fn") => out.push_str(word),
                "true" | "false" => out.push('#'),
                _ => out.push('@'),
            },
        }
    }
}

fn emit_clones(rows: &mut Vec<String>, groups: Clones) {
    let mut emit = |kind: &str, mut sites: Vec<&str>| {
        sites.sort_unstable();
        rows.push(format!(
            "clone\t{kind}\t{}\t{}",
            sites.len(),
            sites.join("\t")
        ));
    };
    for bodies in groups.into_values() {
        // An exact pair can also have a renamed sibling. Preserve both groups.
        if bodies.len() > 1 {
            emit(
                "structural",
                bodies.values().flatten().map(String::as_str).collect(),
            );
        }
        for sites in bodies.values().filter(|v| v.len() > 1) {
            emit("textual", sites.iter().map(String::as_str).collect());
        }
    }
}

struct Inventory<'a> {
    path: &'a str,
    rows: &'a mut Vec<String>,
    summary: Summary,
    groups: &'a mut Clones,
}

impl Inventory<'_> {
    fn named(&mut self, vis: &Visibility, kind: &str, id: &syn::Ident) {
        self.api(vis, kind, id, id.span().start().line);
    }

    fn api(&mut self, vis: &Visibility, kind: &str, name: impl std::fmt::Display, line: usize) {
        if !matches!(vis, Visibility::Inherited) {
            let visibility = vis.to_token_stream().to_string().replace("pub ", "pub");
            self.rows.push(format!(
                "api\t{}\t{line}\t{kind}\t{name}\t{visibility}",
                self.path
            ));
        }
    }

    fn exports(&mut self, vis: &Visibility, tree: &UseTree, parent: Option<&syn::Ident>) {
        match tree {
            UseTree::Path(p) => self.exports(vis, &p.tree, Some(&p.ident)),
            UseTree::Group(g) => {
                for t in &g.items {
                    self.exports(vis, t, parent)
                }
            }
            UseTree::Rename(r) => self.named(vis, "use", &r.rename),
            UseTree::Name(n) if n.ident == "self" => self.api(
                vis,
                "use",
                parent.unwrap_or(&n.ident),
                n.ident.span().start().line,
            ),
            UseTree::Name(n) => self.named(vis, "use", &n.ident),
            UseTree::Glob(g) => self.api(vis, "use", "*", g.span().start().line),
        }
    }

    fn function(&mut self, sig: &Signature, block: &Block) {
        let mut body = Body::default();
        body.visit_block(block);
        let name = &sig.ident;
        let start = name.span().start().line;
        let end = block.brace_token.span.close().end().line;
        let score = 1 + body.decisions;
        let tokens = block.to_token_stream();
        let text = tokens.to_string();
        if text.len() >= MIN_BODY_BYTES {
            let mut key = String::new();
            shape(tokens, &mut key);
            self.groups
                .entry(key)
                .or_default()
                .entry(text)
                .or_default()
                .push(format!("{}:{start}:{name}", self.path));
        }
        let summary = &mut self.summary;
        summary.count += 1;
        summary.max_score = summary.max_score.max(score);
        summary.max_depth = summary.max_depth.max(body.depth);
        summary.max_lines = summary.max_lines.max(end.saturating_sub(start) + 1);
        self.rows.push(format!(
            "function\t{}\t{start}\t{end}\t{name}\t{score}\t{}",
            self.path, body.depth
        ));
        self.visit_block(block);
    }
}

impl<'ast> Visit<'ast> for Inventory<'_> {
    fn visit_item(&mut self, node: &'ast syn::Item) {
        use syn::Item;
        let decl = match node {
            Item::Struct(s) => Some((&s.attrs, &s.vis, "struct", &s.ident)),
            Item::Enum(s) => Some((&s.attrs, &s.vis, "enum", &s.ident)),
            Item::Union(s) => Some((&s.attrs, &s.vis, "union", &s.ident)),
            Item::Mod(s) => Some((&s.attrs, &s.vis, "mod", &s.ident)),
            Item::Const(s) => Some((&s.attrs, &s.vis, "const", &s.ident)),
            Item::Static(s) => Some((&s.attrs, &s.vis, "static", &s.ident)),
            Item::Type(s) => Some((&s.attrs, &s.vis, "type", &s.ident)),
            Item::Trait(s) => Some((&s.attrs, &s.vis, "trait", &s.ident)),
            Item::TraitAlias(s) => Some((&s.attrs, &s.vis, "trait_alias", &s.ident)),
            Item::Fn(s) => Some((&s.attrs, &s.vis, "fn", &s.sig.ident)),
            Item::Impl(s) if test_only(&s.attrs) => return,
            Item::ForeignMod(s) if test_only(&s.attrs) => return,
            Item::ExternCrate(s) => Some((
                &s.attrs,
                &s.vis,
                "extern_crate",
                s.rename.as_ref().map_or(&s.ident, |(_, id)| id),
            )),
            _ => None,
        };
        if let Some((attrs, vis, kind, name)) = decl {
            if test_only(attrs) {
                return;
            }
            self.named(vis, kind, name);
        }
        visit::visit_item(self, node);
    }

    // macro_rules! does not carry a Visibility. Its export is explicit in the
    // attribute and the expansion itself is outside this syntax-only report.
    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        if let Some(id) = &node.ident
            && !test_only(&node.attrs)
            && node.attrs.iter().any(|a| a.path().is_ident("macro_export"))
        {
            self.named(&Visibility::Public(Default::default()), "macro", id);
        }
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if !matches!(node.vis, Visibility::Inherited) && !test_only(&node.attrs) {
            self.exports(&node.vis, &node.tree, None);
        }
    }

    fn visit_foreign_item(&mut self, node: &'ast syn::ForeignItem) {
        use syn::ForeignItem;
        let (attrs, vis, kind, name) = match node {
            ForeignItem::Fn(s) => (&s.attrs, &s.vis, "foreign_fn", &s.sig.ident),
            ForeignItem::Static(s) => (&s.attrs, &s.vis, "foreign_static", &s.ident),
            ForeignItem::Type(s) => (&s.attrs, &s.vis, "foreign_type", &s.ident),
            _ => return,
        };
        if !test_only(attrs) {
            self.named(vis, kind, name);
        }
    }

    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        if !test_only(&node.attrs) {
            self.named(&node.vis, "const", &node.ident);
            visit::visit_impl_item_const(self, node);
        }
    }

    fn visit_impl_item_type(&mut self, node: &'ast syn::ImplItemType) {
        if !test_only(&node.attrs) {
            self.named(&node.vis, "type", &node.ident);
        }
    }

    fn visit_field(&mut self, field: &'ast syn::Field) {
        if !test_only(&field.attrs) {
            match &field.ident {
                Some(id) => self.named(&field.vis, "field", id),
                None => self.api(&field.vis, "field", "_", field.span().start().line),
            }
        }
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.function(&node.sig, &node.block);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !test_only(&node.attrs) {
            self.named(&node.vis, "method", &node.sig.ident);
            self.function(&node.sig, &node.block);
        }
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if !test_only(&node.attrs)
            && let Some(block) = &node.default
        {
            self.function(&node.sig, block);
        }
    }
}

/// Function rows give identifier/closing lines, decision estimate and maximum
/// block depth. File rows give count and maxima for score, depth and body lines.
/// API rows describe written visibility, not reachability outside the crate.
/// Clone rows list candidate sites for review without printing source text.
pub(crate) fn report(files: &[(String, syn::File)]) -> Vec<String> {
    let mut rows = Vec::new();
    let mut groups = Clones::new();
    for (path, file) in files {
        if test_only(&file.attrs) {
            continue;
        }
        let mut inventory = Inventory {
            path,
            rows: &mut rows,
            summary: Summary::default(),
            groups: &mut groups,
        };
        inventory.visit_file(file);
        let Summary {
            count,
            max_score,
            max_depth,
            max_lines,
        } = inventory.summary;
        rows.push(format!(
            "file\t{path}\t{count}\t{max_score}\t{max_depth}\t{max_lines}"
        ));
    }
    emit_clones(&mut rows, groups);
    rows.sort_unstable();
    rows
}

#[cfg(test)]
mod tests {
    use super::report;

    #[test]
    fn includes_associated_and_foreign_exports_with_cfg_controls() {
        let file = source(
            "abi.rs",
            r#"
impl Mode { pub const WIDTH: usize = 12; const PRIVATE: bool = false; }
unsafe extern "C" { pub fn foreign(); pub static STATUS: i32; fn internal(); }
#[cfg(test)] unsafe extern "C" { pub fn mock(); }
#[macro_export] macro_rules! entry { () => {} }
pub use helper::{self, sub::{self, Thing as Name}};
pub extern crate driver as host;
"#,
        );
        let rows = report(&[file]);
        let api: Vec<_> = rows
            .iter()
            .filter(|r| r.starts_with("api\t"))
            .map(String::as_str)
            .collect();
        assert_eq!(
            api,
            [
                "api\tabi.rs\t2\tconst\tWIDTH\tpub",
                "api\tabi.rs\t3\tforeign_fn\tforeign\tpub",
                "api\tabi.rs\t3\tforeign_static\tSTATUS\tpub",
                "api\tabi.rs\t5\tmacro\tentry\tpub",
                "api\tabi.rs\t6\tuse\tName\tpub",
                "api\tabi.rs\t6\tuse\thelper\tpub",
                "api\tabi.rs\t6\tuse\tsub\tpub",
                "api\tabi.rs\t7\textern_crate\thost\tpub",
            ]
        );
    }

    #[test]
    fn reports_declared_api_and_excludes_only_proven_test_items() {
        let file = source(
            "api.rs",
            r#"
pub struct Data { pub id: usize, secret: String }
impl Data { pub(crate) fn make() {} }
#[cfg(all(test, feature = "local"))] impl Data { pub fn test_data() {} }
#[cfg(any(test, feature = "local"))] pub fn shared() {}
#[cfg(not(test))] pub fn prod() {}
pub use hidden::{Item as Public, Other};
pub trait Job { fn run(); }
#[cfg(any(test, all(test, feature = "local")))] pub struct Test;
mod hidden { fn private() {} }
"#,
        );
        let rows = report(&[file]);
        let api: Vec<_> = rows
            .iter()
            .filter(|r| r.starts_with("api\t"))
            .map(String::as_str)
            .collect();
        assert_eq!(
            api,
            [
                "api\tapi.rs\t2\tfield\tid\tpub",
                "api\tapi.rs\t2\tstruct\tData\tpub",
                "api\tapi.rs\t3\tmethod\tmake\tpub(crate)",
                "api\tapi.rs\t5\tfn\tshared\tpub",
                "api\tapi.rs\t6\tfn\tprod\tpub",
                "api\tapi.rs\t7\tuse\tOther\tpub",
                "api\tapi.rs\t7\tuse\tPublic\tpub",
                "api\tapi.rs\t8\ttrait\tJob\tpub",
            ]
        );
        assert!(!rows.iter().any(|r| r.contains("test_data")));
    }

    #[test]
    fn groups_equal_and_renamed_bodies_without_losing_operators() {
        let body = "let first_value = parse(input, 41)?; let second_value = parse(input, 42)?; if first_value > second_value { return Err(Limit::Exceeded); } record(first_value, second_value); Ok(first_value + second_value)";
        let make = |p: &str, b: &str| source(p, &format!("fn read() {{ {b} }} fn tiny() {{ 0 }}"));
        let mut files = [
            make("b.rs", &format!("/* layout */ {body}")),
            make("a.rs", body),
            make(
                "c.rs",
                &body.replace("first_value", "value").replace("41", "11"),
            ),
            make("d.rs", &body.replace(">", "<")),
            make("e.rs", &body.replace("if ", "while ")),
        ];
        let rows = report(&files);
        files.reverse();
        assert_eq!(rows, report(&files));
        let clones: Vec<_> = rows
            .iter()
            .filter(|r| r.starts_with("clone\t"))
            .map(String::as_str)
            .collect();
        assert_eq!(
            clones,
            [
                "clone\tstructural\t3\ta.rs:1:read\tb.rs:1:read\tc.rs:1:read",
                "clone\ttextual\t2\ta.rs:1:read\tb.rs:1:read",
            ]
        );
    }

    fn source(path: &str, code: &str) -> (String, syn::File) {
        (path.into(), syn::parse_file(code).unwrap())
    }

    #[test]
    fn counts_decisions_and_nested_items_once() {
        let file = source(
            "src/count.rs",
            r#"
fn outer() {
    fn local() { if ready() {} }
    if good() && other()? || retry() { while yes() {} }
    for item in items { loop { break; } }
    match result { A => true, B => true, _ => false }
}
trait Task { fn required(); fn defaulted() {} }
impl Worker { fn work() {} }
#[cfg(test)] mod checks { fn helper() {} }
#[test] fn excluded() {}
"#,
        );
        let rows = report(&[file]);
        let functions: Vec<_> = rows
            .iter()
            .filter(|r| r.starts_with("function\t"))
            .collect();
        assert_eq!(functions.len(), 4);
        assert!(rows.contains(&"function\tsrc/count.rs\t2\t7\touter\t10\t3".into()));
        assert!(rows.contains(&"function\tsrc/count.rs\t3\t3\tlocal\t2\t2".into()));
        assert!(rows.contains(&"file\tsrc/count.rs\t4\t10\t3\t6".into()));
    }
}
