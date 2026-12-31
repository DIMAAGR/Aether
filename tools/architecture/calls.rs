//! Syntactic call inventory for method-by-method review.
//! Sites are syntax, not execution counts. Equal tokens never establish
//! purity, binding identity, or that two branches run together.
use crate::metrics::test_only;
use proc_macro2::{Group, Ident, Span, TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::BTreeMap;
use syn::spanned::Spanned;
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
    macro_depth: u8,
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
    fn call(&mut self, mode: Mode, expr: &Expr, name: &str, span: Span) {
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
        if self.context.macro_depth > 0 {
            classes.push("macro-arg");
        }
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
        // Ordinary sites participate in cross-boundary comparisons, but
        // only the candidate sites themselves belong in the second report.
        if mode == Mode::Calls || self.context.macro_depth > 0 {
            self.edges
                .push(format!("{at}\t{name}\t{display}\t{}", classes.join(",")));
        }
    }

    fn finish(self, mode: Mode, id: &str, name: &Ident, rows: &mut Vec<String>) {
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
            if positions.len() < 2 || (mode == Mode::Arguments && !classes.contains("macro-arg")) {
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
                "{}-repeat\t{id}\t{}\t{}\t{display}\t{classes}",
                mode.prefix(),
                positions.len(),
                positions.join(",")
            ));
        }
        if mode == Mode::Arguments {
            rows.extend(
                self.edges
                    .into_iter()
                    .map(|s| format!("argument-edge\t{id}\t{s}")),
            );
            return;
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

/// The auxiliary report may identify a macro by name only. It never feeds
/// hypothetical calls into the counters used to validate the normal queue.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Calls,
    WithSpans,
    Arguments,
}

impl Mode {
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            Self::Calls | Self::WithSpans => "call",
            Self::Arguments => "argument",
        }
    }
}

pub(crate) fn arguments(mac: &syn::Macro) -> Option<Vec<Expr>> {
    use syn::{Token, parse::ParseStream, punctuated::Punctuated};

    let segments = &mac.path.segments;
    let name = segments.last()?.ident.to_string();
    if segments.len() != 1
        && !(segments.len() == 2
            && matches!(
                segments.first()?.ident.to_string().as_str(),
                "std" | "core" | "alloc"
            ))
    {
        return None;
    }
    match name.as_str() {
        "matches" => mac
            .parse_body_with(|input: ParseStream| {
                // The rest is pattern syntax, possibly with a guard. Do not
                // mistake pattern constructors for function calls.
                let value: Expr = input.parse()?;
                input.parse::<Token![,]>()?;
                input.parse::<TokenStream>()?;
                Ok(vec![value])
            })
            .ok(),
        "vec" => mac
            .parse_body_with(|input: ParseStream| {
                if input.is_empty() {
                    return Ok(vec![]);
                }
                let mut args = vec![input.parse::<Expr>()?];
                if input.peek(Token![;]) {
                    input.parse::<Token![;]>()?;
                    args.push(input.parse()?);
                } else {
                    while !input.is_empty() {
                        input.parse::<Token![,]>()?;
                        if !input.is_empty() {
                            args.push(input.parse()?);
                        }
                    }
                }
                Ok(args)
            })
            .ok(),
        "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "write"
        | "writeln" | "panic" | "assert" | "assert_eq" | "assert_ne" | "debug_assert"
        | "debug_assert_eq" | "debug_assert_ne" | "dbg" => mac
            .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            .ok()
            .map(|args| args.into_iter().collect()),
        _ => None,
    }
}

struct Inventory<'a> {
    mode: Mode,
    spans: bool,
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
        if self.spans {
            let start = position(sig.span());
            let close = position(body.brace_token.span.close());
            self.rows.push(format!("call-span\t{id}\t{start}\t{close}"));
        }
        self.body
            .take()
            .unwrap()
            .finish(self.mode, &id, &sig.ident, &mut self.rows);
        self.body = outer;
    }
}

impl<'ast> Visit<'ast> for Inventory<'_> {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let Some(segment) = mac.path.segments.last() else {
            return;
        };
        let label = || format!("{}\t{}", position(segment.ident.span()), segment.ident);
        if let Some(body) = &mut self.body {
            if self.mode == Mode::Calls {
                body.opaque.push(label());
            }
            body.effects += 1;
            if self.mode == Mode::Arguments && body.context.macro_depth < 16 {
                if let Some(args) = arguments(mac) {
                    self.scoped(
                        |ctx| ctx.macro_depth += 1,
                        |scan| {
                            for arg in &args {
                                scan.visit_expr(arg);
                            }
                        },
                    );
                }
            }
        } else if self.mode == Mode::Calls {
            self.rows
                .push(format!("call-opaque\t{}\t-\t{}", self.path, label()));
        }
    }

    fn visit_item(&mut self, item: &'ast syn::Item) {
        // An item declared inside a candidate block is not an argument
        // evaluated by the caller. Its expansion is outside this pass.
        if !self
            .body
            .as_ref()
            .is_some_and(|b| b.context.macro_depth > 0)
        {
            visit::visit_item(self, item);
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
                    body.call(self.mode, expr, &ident.to_string(), ident.span());
                } else {
                    body.call(self.mode, expr, "<indirect>", c.paren_token.span.open());
                }
            }
            Expr::MethodCall(c) => {
                body.call(self.mode, expr, &c.method.to_string(), c.method.span())
            }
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
pub(crate) fn report(path: &str, file: &syn::File, mode: Mode) -> Vec<String> {
    let mut scan = Inventory {
        mode: match mode {
            Mode::WithSpans => Mode::Calls,
            other => other,
        },
        spans: mode == Mode::WithSpans,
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
    fn method_bounds_are_opt_in_and_exclude_the_next_item() {
        let source = "fn a(){ if true {} } fn b() {\n}\n#[cfg(test)] fn ignored() {}";
        let file = syn::parse_file(source).unwrap();
        let rows = super::report("demo.rs", &file, super::Mode::WithSpans);
        let (bounds, plain): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .partition(|row| row.starts_with("call-span\t"));
        assert_eq!(plain, super::report("demo.rs", &file, super::Mode::Calls));
        assert_eq!(
            bounds,
            [
                "call-span\tdemo.rs\t1:4\t1:1\t1:20",
                "call-span\tdemo.rs\t1:25\t1:22\t2:1",
            ]
        );
    }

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
    #[test]
    fn finds_repeated_macro_arguments_without_changing_plain_sites() {
        let input = r#"
        fn run() {
            value("hidden");
            for _ in items() {
                println!("{} {}", value("hidden"), format!("{}", value("other")));
                write!(sink(), "{v}", v = value("hidden"));
            }
        }
        "#;
        let plain = rows(input);
        assert_eq!(
            plain
                .iter()
                .filter(|r| r.starts_with("call-edge\t"))
                .count(),
            2
        );
        let candidates = argument_rows(input);
        assert!(
            candidates
                .iter()
                .all(|r| !r.contains("hidden") && !r.contains("other"))
        );
        let hits: Vec<_> = candidates
            .iter()
            .filter(|r| r.starts_with("argument-edge\t"))
            .collect();
        assert_eq!(hits.len(), 4, "{candidates:?}");
        assert!(
            hits.iter()
                .all(|r| r.contains("loop") && r.contains("macro-arg"))
        );
        assert_eq!(hits.iter().filter(|r| r.contains("\tvalue\t")).count(), 3);
        let repeated: Vec<_> = candidates
            .iter()
            .filter(|r| r.starts_with("argument-repeat\t"))
            .collect();
        assert_eq!(repeated.len(), 1);
        assert!(repeated[0].contains("\t3\t") && repeated[0].contains("value"));
        assert!(candidates.iter().all(|r| !r.starts_with("call-")));
    }

    #[test]
    fn separates_opaque_syntax_and_handles_vector_repeat() {
        let input = r#"
        fn read() {
            #[cfg(test)] println!("{}", skipped());
            custom!(skip());
            foreign::format!("{}", skip());
            vec![init(); count()];
            vec![box_it(), other(),];
            matches!(fetch(), Some(x) if guard(x));
            println!("bad" => malformed());
            let _ = format_args!("{}", { fn local() { ignored(); } measured() });
        }
        "#;
        let report = argument_rows(input);
        let mut names: Vec<_> = report
            .iter()
            .filter_map(|r| r.strip_prefix("argument-edge\t")?.split('\t').nth(3))
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["box_it", "count", "fetch", "init", "measured", "other"]
        );
        for word in ["skip", "guard", "ignored", "malformed"] {
            assert!(report.iter().all(|r| !r.contains(word)));
        }
    }

    fn argument_rows(input: &str) -> Vec<String> {
        super::report(
            "demo.rs",
            &syn::parse_file(input).unwrap(),
            super::Mode::Arguments,
        )
    }

    fn rows(input: &str) -> Vec<String> {
        super::report(
            "demo.rs",
            &syn::parse_file(input).unwrap(),
            super::Mode::Calls,
        )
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
