//! Syntactic call inventory for method-by-method review.
//! Sites are syntax, not execution counts. Equal tokens never establish
//! purity, binding identity, or that two branches run together.
use crate::metrics::test_only;
use proc_macro2::{Group, Ident, Span, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::BTreeMap;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Signature};

// Identifiers and punctuation remain visible. Distinct literals
// retain separate local labels, including those inside nested macro arguments.
fn placeholder(value: String, labels: &mut BTreeMap<String, usize>) -> TokenTree {
    let next = labels.len() + 1;
    let index = labels.entry(value).or_insert(next);
    TokenTree::Ident(Ident::new(&format!("__lit_{index}"), Span::call_site()))
}

fn masked(tokens: TokenStream, labels: &mut BTreeMap<String, usize>) -> TokenStream {
    tokens
        .into_iter()
        .map(|token| match token {
            TokenTree::Group(g) => {
                TokenTree::Group(Group::new(g.delimiter(), masked(g.stream(), labels)))
            }
            TokenTree::Literal(value) => placeholder(value.to_string(), labels),
            TokenTree::Ident(id) if id == "true" || id == "false" => {
                placeholder(id.to_string(), labels)
            }
            token => token,
        })
        .collect()
}

fn position(span: Span) -> String {
    let start = span.start();
    format!("{}:{}", start.line, start.column + 1)
}

#[derive(Clone, Copy, Default)]
struct Context {
    block: usize,
    branch: bool,
    looping: bool,
    closure: bool,
}

#[derive(Default)]
struct Repeated {
    display: String,
    positions: Vec<String>,
    blocks: std::collections::BTreeSet<usize>,
    classes: std::collections::BTreeSet<&'static str>,
    previous: Option<(usize, usize)>,
}

#[derive(Default)]
struct Body {
    labels: BTreeMap<String, usize>,
    groups: BTreeMap<String, Repeated>,
    edges: Vec<String>,
    opaque: Vec<String>,
    context: Context,
    blocks: usize,
    effects: usize,
    waits: usize,
}

impl Body {
    fn call(&mut self, expr: &Expr, name: &str, span: Span) {
        let at = position(span);
        let tokens = expr.to_token_stream();
        let display = masked(tokens.clone(), &mut self.labels).to_string();
        let group = self.groups.entry(tokens.to_string()).or_default();
        if group.positions.is_empty() {
            group.display = display.clone();
        }
        group.positions.push(at.clone());
        group.blocks.insert(self.context.block);
        let mut classes = Vec::new();
        if self.context.branch {
            classes.push("branch");
        }
        if self.context.looping {
            classes.push("loop");
        }
        if self.context.closure {
            classes.push("closure");
        }
        if matches!(
            name,
            "wait"
                | "wait_timeout"
                | "recv"
                | "recv_timeout"
                | "join"
                | "sleep"
                | "park"
                | "lock"
                | "poll"
                | "block_on"
        ) {
            self.waits += 1;
            classes.push("wait");
        }
        group.classes.extend(classes.iter().copied());
        // A crossed call is a potential effect. This is traversal order,
        // including alternatives, not a control-flow or purity proof.
        if let Some((effects, waits)) = group.previous {
            if effects != self.effects {
                group.classes.insert("effect");
            }
            if waits != self.waits {
                group.classes.insert("wait");
            }
        }
        self.effects += 1;
        group.previous = Some((self.effects, self.waits));
        if classes.is_empty() {
            classes.push("block");
        }
        self.edges
            .push(format!("{at}\t{name}\t{display}\t{}", classes.join(",")));
    }

    fn finish(self, id: &str, name: &Ident, rows: &mut Vec<String>) {
        let mut repeats = 0;
        let mut occurrences = 0;
        for Repeated {
            display,
            positions,
            blocks,
            mut classes,
            ..
        } in self.groups.into_values()
        {
            if positions.len() < 2 {
                continue;
            }
            repeats += 1;
            occurrences += positions.len();
            classes.insert(if blocks.len() == 1 {
                "same-block"
            } else {
                "different-blocks"
            });
            let classes = classes.into_iter().collect::<Vec<_>>().join(",");
            rows.push(format!(
                "call-repeat\t{id}\t{}\t{}\t{display}\t{classes}",
                positions.len(),
                positions.join(",")
            ));
        }
        rows.push(format!(
            "call-function\t{id}\t{name}\t{}\t{repeats}\t{occurrences}\t{}",
            self.edges.len(),
            self.opaque.len()
        ));
        rows.extend(
            self.opaque
                .into_iter()
                .map(|s| format!("call-opaque\t{id}\t{s}")),
        );
        rows.extend(
            self.edges
                .into_iter()
                .map(|s| format!("call-edge\t{id}\t{s}")),
        );
    }
}

struct Inventory<'a> {
    path: &'a str,
    body: Option<Body>,
    rows: Vec<String>,
}

impl Inventory<'_> {
    fn scoped(&mut self, update: impl FnOnce(&mut Context), visit: impl FnOnce(&mut Self)) {
        let Some(body) = &mut self.body else {
            return visit(self);
        };
        let saved = body.context;
        update(&mut body.context);
        visit(self);
        self.body.as_mut().unwrap().context = saved;
    }

    fn function(&mut self, sig: &Signature, body: &Block) {
        let outer = self.body.replace(Body::default());
        self.visit_block(body);
        let id = format!("{}\t{}", self.path, position(sig.ident.span()));
        self.body
            .take()
            .unwrap()
            .finish(&id, &sig.ident, &mut self.rows);
        self.body = outer;
    }
}

impl<'ast> Visit<'ast> for Inventory<'_> {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let Some(segment) = mac.path.segments.last() else {
            return;
        };
        let label = format!("{}\t{}", position(segment.ident.span()), segment.ident);
        if let Some(body) = &mut self.body {
            body.opaque.push(label);
            body.effects += 1;
        } else {
            self.rows
                .push(format!("call-opaque\t{}\t-\t{label}", self.path));
        }
    }

    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        if !test_only(&node.attrs) {
            self.visit_macro(&node.mac);
        }
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        match stmt {
            syn::Stmt::Local(local) if test_only(&local.attrs) => return,
            syn::Stmt::Macro(mac) if test_only(&mac.attrs) => return,
            _ => visit::visit_stmt(self, stmt),
        }
    }

    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if !test_only(&m.attrs) {
            visit::visit_item_mod(self, m);
        }
    }
    fn visit_item_impl(&mut self, m: &'ast syn::ItemImpl) {
        if !test_only(&m.attrs) {
            visit::visit_item_impl(self, m);
        }
    }
    fn visit_item_trait(&mut self, m: &'ast syn::ItemTrait) {
        if !test_only(&m.attrs) {
            visit::visit_item_trait(self, m);
        }
    }
    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if !test_only(&f.attrs) {
            self.function(&f.sig, &f.block);
        }
    }
    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if !test_only(&f.attrs) {
            self.function(&f.sig, &f.block);
        }
    }
    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if !test_only(&f.attrs) {
            if let Some(block) = &f.default {
                self.function(&f.sig, block);
            }
        }
    }
    fn visit_block(&mut self, block: &'ast Block) {
        if let Some(body) = &mut self.body {
            body.blocks += 1;
            let n = body.blocks;
            self.scoped(|ctx| ctx.block = n, |s| visit::visit_block(s, block));
        } else {
            visit::visit_block(self, block);
        }
    }
    fn visit_expr_for_loop(&mut self, expr: &'ast syn::ExprForLoop) {
        // The iterator is evaluated once, before entering the loop.
        self.visit_expr(&expr.expr);
        self.scoped(|ctx| ctx.looping = true, |s| s.visit_block(&expr.body));
    }
    fn visit_expr_if(&mut self, expr: &'ast syn::ExprIf) {
        self.visit_expr(&expr.cond);
        self.scoped(
            |ctx| ctx.branch = true,
            |s| s.visit_block(&expr.then_branch),
        );
        if let Some((_, other)) = &expr.else_branch {
            self.scoped(|ctx| ctx.branch = true, |s| s.visit_expr(other));
        }
    }
    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(|ctx| ctx.branch = true, |s| visit::visit_arm(s, arm));
    }
    fn visit_expr_binary(&mut self, expr: &'ast syn::ExprBinary) {
        self.visit_expr(&expr.left);
        if matches!(expr.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
            self.scoped(|ctx| ctx.branch = true, |s| s.visit_expr(&expr.right));
        } else {
            self.visit_expr(&expr.right);
        }
    }
    fn visit_expr(&mut self, expr: &'ast Expr) {
        let attrs: &[syn::Attribute] = match expr {
            Expr::Call(e) => &e.attrs,
            Expr::MethodCall(e) => &e.attrs,
            Expr::Macro(e) => &e.attrs,
            Expr::Block(e) => &e.attrs,
            Expr::If(e) => &e.attrs,
            Expr::Match(e) => &e.attrs,
            _ => &[],
        };
        if test_only(attrs) {
            return;
        }
        match expr {
            Expr::Loop(_) | Expr::While(_) => {
                self.scoped(|ctx| ctx.looping = true, |s| visit::visit_expr(s, expr))
            }
            Expr::Closure(_) | Expr::Async(_) => {
                self.scoped(|ctx| ctx.closure = true, |s| visit::visit_expr(s, expr))
            }
            _ => visit::visit_expr(self, expr),
        }
        let Some(body) = &mut self.body else { return };
        match expr {
            Expr::Call(c) => {
                if let Expr::Path(p) = c.func.as_ref() {
                    let ident = &p.path.segments.last().unwrap().ident;
                    body.call(expr, &ident.to_string(), ident.span());
                } else {
                    body.call(expr, "<indirect>", c.paren_token.span.open());
                }
            }
            Expr::MethodCall(c) => body.call(expr, &c.method.to_string(), c.method.span()),
            Expr::Await(_) => body.waits += 1,
            Expr::Assign(_) | Expr::Try(_) | Expr::Yield(_) | Expr::Return(_) => body.effects += 1,
            Expr::Binary(b)
                if matches!(
                    b.op,
                    syn::BinOp::AddAssign(_)
                        | syn::BinOp::SubAssign(_)
                        | syn::BinOp::MulAssign(_)
                        | syn::BinOp::DivAssign(_)
                        | syn::BinOp::RemAssign(_)
                        | syn::BinOp::BitXorAssign(_)
                        | syn::BinOp::BitAndAssign(_)
                        | syn::BinOp::BitOrAssign(_)
                        | syn::BinOp::ShlAssign(_)
                        | syn::BinOp::ShrAssign(_)
                ) =>
            {
                body.effects += 1
            }
            _ => {}
        }
    }
}

/// Emit per-body totals, individual sites, groups and opaque macros.
/// Paths come from the architecture driver. The function identifier's
/// 1-based position disambiguates trait implementations and local functions.
/// No file I/O, expansion, binding resolution or runtime sampling occurs.
pub(crate) fn report(path: &str, file: &syn::File) -> Vec<String> {
    let mut scan = Inventory {
        path,
        body: None,
        rows: vec![],
    };
    if !test_only(&file.attrs) {
        scan.visit_file(file);
    }
    scan.rows
}

#[cfg(test)]
mod tests {
    #[test]
    fn marks_control_flow_and_intervening_operations() {
        let r = rows(
            r#"async fn choose() {
            same(); same();
            if condition { a(); } else { a(); }
            match x { 1 => b(), _ => b() }
            while running { c(); c(); }
            let callback = || { d(); d(); };
            e(); mutate(); e();
            f(); generation = next; f();
            g(); future.await; g();
            h(); guard.lock(); h();
            let task = async { later(); later(); };
            let value = ok && check() || check();
        }"#,
        );
        for (name, class) in [
            ("same", "same-block"),
            ("a", "branch"),
            ("b", "branch"),
            ("c", "loop"),
            ("d", "closure"),
            ("e", "effect"),
            ("f", "effect"),
            ("g", "wait"),
            ("h", "wait"),
            ("later", "closure"),
            ("check", "branch"),
        ] {
            assert!(
                r.iter().any(|s| s.starts_with("call-repeat\t")
                    && s.contains(&format!("\t{name} ("))
                    && s.split('\t').last().unwrap().split(',').any(|x| x == class)),
                "{name}: {r:?}"
            );
        }
    }
    #[test]
    fn exposes_opaque_macros_without_counting_tokens_as_calls() {
        let r = rows(
            r##"macro_rules! wrap { () => { fake_call("never") } }
        generate! { fn mock() {} }
        fn audit() {
            #[cfg(test)] let mock = test_only();
            #[cfg(test)] probe!();
            log!("hidden {}", secret());
            send(format!(r#"private"#), true);
            send(format!(r#"private"#), true);
        }"##,
        );
        assert!(
            r.iter().any(|s| s.ends_with("\taudit\t2\t1\t2\t3")),
            "{r:?}"
        );
        assert_eq!(
            r.iter().filter(|s| s.starts_with("call-opaque\t")).count(),
            5
        );
        for word in [
            "fake_call",
            "mock",
            "hidden",
            "private",
            "secret",
            "true",
            "test_only",
            "probe",
        ] {
            assert!(r.iter().all(|s| !s.contains(word)), "{word}: {r:?}");
        }
    }
    fn rows(input: &str) -> Vec<String> {
        super::report("demo.rs", &syn::parse_file(input).unwrap())
    }

    #[test]
    fn separates_receivers_arguments_and_nested_bodies() {
        let report = rows(
            r#"fn empty() {}
impl X { fn pick(&self) {
    one.fetch("hidden"); two.fetch("hidden");
    one.fetch("other"); one . fetch ( "hidden" );
    fn inner() { helper(); }
    call(make());
} }
trait A { fn supplied() { Self::run() } fn declaration(); }
#[cfg(test)] mod ignored { fn never() { test_call(); } }
#[test] fn test_only() {}
"#,
        );
        assert!(
            report
                .iter()
                .any(|r| r == "call-function\tdemo.rs\t1:4\tempty\t0\t0\t0\t0")
        );
        assert!(report.iter().any(|r| r.contains("\tpick\t6\t1\t2\t0")));
        assert!(report.iter().any(|r| r.contains("\tinner\t1\t0\t0\t0")));
        assert!(report.iter().any(|r| r.contains("\tsupplied\t1\t0\t0\t0")));
        assert_eq!(
            report
                .iter()
                .filter(|r| r.starts_with("call-function\t"))
                .count(),
            4
        );
        assert_eq!(
            report
                .iter()
                .filter(|r| r.starts_with("call-edge\t"))
                .count(),
            8
        );
        let repeated: Vec<_> = report
            .iter()
            .filter(|r| r.starts_with("call-repeat\t"))
            .collect();
        assert_eq!(repeated.len(), 1);
        assert!(repeated[0].contains("one") && repeated[0].contains("fetch"));
        assert!(repeated[0].contains("3:9,4:31"), "{repeated:?}");
        assert!(
            report
                .iter()
                .all(|r| !r.contains("hidden") && !r.contains("other"))
        );
    }
}
