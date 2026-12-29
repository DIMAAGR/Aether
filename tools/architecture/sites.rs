//! Offline catalogue of lexical bodies and instrumentation candidates. Neither
//! an executed trace nor evidence that a marker covers its enclosing method.
use crate::{calls, layers};
use proc_macro2::Span;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};
use syn::{
    Attribute, Block, Expr, Item, Signature,
    ext::IdentExt,
    spanned::Spanned,
    visit::{self, Visit},
};

// The arguments of unrelated functions can contain private text. Only names
// reviewed for the stages transport may be written, never raw syntax.
fn label(expr: Option<&Expr>) -> Result<&'static str, &'static str> {
    let Some(Expr::Lit(syn::ExprLit {
        lit: syn::Lit::Str(s),
        ..
    })) = expr
    else {
        return Err("dynamic-label");
    };
    const NAMES: &[&str] = &[
        "bind.certificate",
        "bind.hash",
        "bind.identity",
        "bind.outline",
        "bind.read",
        "companion.spawn",
        "images.hash",
        "images.inspect",
        "images.read",
        "launch.admitted",
        "launch.resolve",
        "launch.room",
        "launch.select",
        "launch.verify_admitted",
        "open.allocator_ready",
        "open.app_projection",
        "open.installd_receipt",
        "open.installd_spawn",
        "open.worker_spawn",
        "process.main",
        "quickcore.installed_state",
        "quickcore.languages",
        "quickcore.libraries",
        "quickcore.planned",
        "quickcore.platform_manifest",
        "quickcore.settings",
        "quickcore.signing",
        "select.contents",
        "select.hash",
        "select.inspect",
        "select.outline",
        "select.signature",
        "session.apex",
        "session.boot_files",
        "session.policy",
        "session.properties",
        "session.servicemanager_ready",
        "session.snapshot",
        "worker.confine_and_wait",
        "worker.fonts_and_resources",
        "worker.framework_jar",
        "worker.hwui",
        "worker.mainline",
        "worker.native_code",
        "worker.ndk",
        "worker.published",
        "worker.runner",
        "worker.session_snapshot",
    ];
    let value = s.value();
    NAMES
        .iter()
        .copied()
        .find(|n| *n == value)
        .ok_or("unknown-label")
}

fn point(span: Span) -> String {
    let pos = span.start();
    format!("{}:{}", pos.line, pos.column + 1)
}
fn join(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.into()
    } else {
        format!("{module}::{name}")
    }
}
fn path(p: &syn::Path) -> String {
    p.segments
        .iter()
        .map(|s| s.ident.unraw().to_string())
        .collect::<Vec<_>>()
        .join("::")
}

/// The entries of `platforms::macos::stages` that record a stage.
const STAGES: [&str; 4] = ["timed", "timed_bytes", "timed_result", "mark"];

#[derive(Default)]
struct Report {
    imports: layers::Graph,
    rows: Vec<String>,
    candidates: Vec<Candidate>,
    pending: Vec<Source>,
}
struct Source {
    module: String,
    file: PathBuf,
    directory: PathBuf,
}
struct Candidate {
    location: String,
    scope: String,
    path: String,
    line: usize,
    file: String,
    label: Result<&'static str, &'static str>,
    shadow: bool,
    context: String,
}
impl Report {
    fn finish(mut self, target: &str) -> Vec<String> {
        // The existing resolver reports the file and line of unresolved globs.
        for gap in self.imports.site_imports() {
            self.rows.push(format!("site-gap\timports\t{gap}"));
        }
        let mut keys = BTreeSet::new();
        for call in self.candidates {
            let location = call.location;
            let Some(resolved) = self.imports.site_target(&call.scope, &call.path) else {
                self.rows
                    .push(format!("site-gap\t{location}\tambiguous-binding"));
                continue;
            };
            let Some((module, kind)) = resolved.rsplit_once("::") else {
                continue;
            };
            let local = target == "lib" && module == "platforms::macos::stages";
            let external = target == "bin" && module == "aether::stages";
            if !(local || external) || !STAGES.contains(&kind) {
                continue;
            }
            if call.shadow {
                self.rows.push(format!("site-gap\t{location}\tshadowed"));
                continue;
            }
            let name = match call.label {
                Ok(s) => s,
                Err(reason) => {
                    self.rows.push(format!("site-gap\t{location}\t{reason}"));
                    continue;
                }
            };
            // The wire identity does not contain the column. Never silently
            // merge same-line markers just because their owners differ.
            if !keys.insert((call.file, call.line, name)) {
                self.rows
                    .push(format!("site-gap\t{location}\ttransport-collision"));
            }
            let measure = if kind == "mark" { "point" } else { "span" };
            self.rows.push(format!(
                "site-call\t{location}\t{kind}\t{name}\t{measure}\t{}",
                call.context
            ));
        }
        self.rows.sort_unstable();
        self.rows
    }
}

#[derive(Default)]
struct Bindings(Vec<String>);
impl<'ast> Visit<'ast> for Bindings {
    fn visit_pat_ident(&mut self, id: &'ast syn::PatIdent) {
        self.0.push(id.ident.unraw().to_string());
        visit::visit_pat_ident(self, id);
    }
}

// Parse the whole invocation before visiting anything. The call inventory
// only needs its scrutinee, but a guard can contain additional site candidates.
// Syntax alone does not prove which macro expanded or what executed.
fn match_arguments(m: &syn::Macro) -> Option<(Expr, syn::Pat, Option<Expr>)> {
    use syn::{Pat, Token, parse::ParseStream};
    let seg = &m.path.segments;
    if !(seg.len() == 1 || (seg.len() == 2 && (seg[0].ident == "std" || seg[0].ident == "core"))) {
        return None;
    }
    m.parse_body_with(|input: ParseStream| {
        let value = input.parse::<Expr>()?;
        input.parse::<Token![,]>()?;
        let pat = Pat::parse_multi_with_leading_vert(input)?;
        let guard = if input.peek(Token![if]) {
            input.parse::<Token![if]>()?;
            Some(input.parse::<Expr>()?)
        } else {
            None
        };
        input.parse::<Option<Token![,]>>()?;
        Ok((value, pat, guard))
    })
    .ok()
}

// A lexical link to the one-arm formatter in the CLI, not proof of which
// writeln! expanded or how often it evaluated any expression. Compare whole
// token trees so an extra arm, group or second use cannot match a prefix.
fn format_forwarder(mac: &syn::Macro) -> bool {
    use proc_macro2::{TokenStream, TokenTree::*};
    fn same(lhs: TokenStream, rhs: TokenStream, outer_arm: bool) -> bool {
        let mut tokens = lhs.into_iter();
        for token in rhs {
            let equal = match (tokens.next(), token) {
                (Some(Group(a)), Group(b)) => {
                    a.delimiter() == b.delimiter() && same(a.stream(), b.stream(), false)
                }
                (Some(Ident(a)), Ident(b)) => a == b,
                (Some(Punct(a)), Punct(b)) => {
                    a.as_char() == b.as_char() && a.spacing() == b.spacing()
                }
                _ => false,
            };
            if !equal {
                return false;
            }
        }
        match tokens.next() {
            None => true,
            Some(Punct(p)) if outer_arm && p.as_char() == ';' => tokens.next().is_none(),
            _ => false,
        }
    }
    let expected = quote::quote! { ($($arg:tt)*) => { writeln!(out, $($arg)*).unwrap() } };
    same(mac.tokens.clone(), expected, true)
}

struct Walk<'a> {
    report: &'a mut Report,
    root: &'a Path,
    source_module: &'a str,
    features: &'a [&'a str],
    file: &'a str,
    module: String,
    directory: PathBuf,
    scope: String,
    owner: String,
    body: String,
    context: Vec<&'static str>,
    bindings: Bindings,
    local_macros: Vec<(String, Option<Span>)>,
    depth: usize,
    invalid_path: bool,
}
impl Walk<'_> {
    fn format_origin(&self, path: &syn::Path) -> Option<Span> {
        if self.local_macros.is_empty() {
            return None;
        }
        let name = path.get_ident()?.unraw();
        self.local_macros
            .iter()
            .rev()
            .find(|(key, _)| name == key)?
            .1
    }
    fn location(&self, span: Span) -> String {
        format!(
            "{}\t{}\t{}\t{}",
            self.file,
            self.body,
            self.owner,
            point(span)
        )
    }
    fn gap(&mut self, span: Span, reason: &str) {
        self.report
            .rows
            .push(format!("site-gap\t{}\t{reason}", self.location(span)));
    }
    fn active(&mut self, attrs: &[Attribute]) -> bool {
        self.selected(attrs) == Some(true)
    }
    fn selected(&mut self, attrs: &[Attribute]) -> Option<bool> {
        if attrs.is_empty() {
            return Some(true);
        }
        if crate::metrics::test_only(attrs) {
            self.report.rows.push(format!(
                "site-inactive\t{}\ttest",
                self.location(attrs[0].span())
            ));
            return Some(false);
        }
        match layers::site_selection(attrs, self.features) {
            Some((true, _)) => Some(true),
            Some((false, _)) => {
                self.report.rows.push(format!(
                    "site-inactive\t{}\tcfg",
                    self.location(attrs[0].span())
                ));
                Some(false)
            }
            None => {
                self.gap(attrs[0].span(), "unknown-cfg");
                None
            }
        }
    }
    fn function(&mut self, sig: &Signature, block: &Block) {
        let start = point(sig.ident.span());
        let end = point(block.brace_token.span.close());
        let name = join(&self.owner, &sig.ident.unraw().to_string());
        let kind = if sig.abi.is_some() {
            "ffi"
        } else if sig.asyncness.is_some() {
            "async"
        } else {
            "fn"
        };
        self.report.rows.push(format!(
            "site-body\t{}\t{start}\t{name}\t{end}\t{kind}\t{}",
            self.file, self.body
        ));
        let outer = std::mem::replace(&mut self.owner, name);
        let enclosing = std::mem::replace(&mut self.body, start);
        let bindings = std::mem::take(&mut self.bindings);
        let context = std::mem::take(&mut self.context);
        for arg in &sig.inputs {
            self.bindings.visit_fn_arg(arg)
        }
        self.visit_block(block);
        self.bindings = bindings;
        self.context = context;
        self.body = enclosing;
        self.owner = outer;
    }
    fn scoped(&mut self, kind: &'static str, f: impl FnOnce(&mut Self)) {
        let n = self.bindings.0.len();
        self.context.push(kind);
        f(self);
        self.context.pop();
        self.bindings.0.truncate(n);
    }
    fn call(&mut self, c: &syn::ExprCall) {
        let Expr::Path(p) = &*c.func else { return };
        if p.qself.is_some() {
            return;
        }
        let Some(last) = p.path.segments.last() else {
            return;
        };
        let simple = last.ident.unraw().to_string();
        let known = STAGES.contains(&simple.as_str());
        // Aliases may have arbitrary names, so do not filter by suffix alone.
        let name = label(c.args.first());
        if !known && name.is_err() && c.args.is_empty() {
            return;
        }
        let path = path(&p.path);
        let head = path.split("::").next().unwrap();
        let shadow = self.bindings.0.iter().any(|s| s == head);
        if known && shadow {
            self.gap(c.span(), "shadowed");
            return;
        }
        if self.file == "src/platforms/macos/stages.rs"
            && self.owner.ends_with("::timed")
            && path == "timed_bytes"
        {
            self.report
                .rows
                .push(format!("site-forwarder\t{}", self.location(c.span())));
            return;
        }
        let context = if self.context.is_empty() {
            "direct".into()
        } else {
            self.context.join(",")
        };
        self.report.candidates.push(Candidate {
            location: self.location(c.span()),
            scope: self.scope.clone(),
            path,
            line: c.span().start().line,
            file: self.file.into(),
            label: name,
            shadow,
            context,
        });
    }
    fn module(&mut self, m: &syn::ItemMod) {
        let name = m.ident.unraw().to_string();
        let module = join(&self.module, &name);
        let explicit = layers::site_selection(&m.attrs, self.features).and_then(|(_, p)| p);
        let inline = self.module != self.scope || self.body != "-";
        if inline {
            self.gap(m.span(), "local-module");
            return;
        }
        let normal = self.directory.join(&name);
        if let Some((_, items)) = &m.content {
            if explicit.is_some() {
                self.gap(m.span(), "inline-path");
                return;
            }
            let parent = std::mem::replace(&mut self.module, module.clone());
            let dir = std::mem::replace(&mut self.directory, normal);
            self.scope = module.clone();
            self.owner = module;
            for item in items {
                self.visit_item(item)
            }
            self.module = parent.clone();
            self.scope = parent.clone();
            self.owner = parent;
            self.directory = dir;
            return;
        }
        let file = if let Some(custom) = explicit {
            let parent = Path::new(self.file);
            // These mounts are directed edges. Never normalize arbitrary '..'
            // components or grant a directory just because one child is known.
            let mounted = match (self.file, module.as_str(), custom.as_str()) {
                (
                    "src/core/app/activity/binder_domain/mod.rs",
                    "core::app::activity::binder_domain::layout",
                    "../broker_layout.rs",
                ) => Some("src/core/app/activity/broker_layout.rs"),
                (
                    "src/core/app/activity/binder_domain/mod.rs",
                    "core::app::activity::binder_domain::session",
                    "../session_broker.rs",
                ) => Some("src/core/app/activity/session_broker.rs"),
                (
                    "src/subsystems/android/package/system_config/mod.rs",
                    "subsystems::android::package::system_config::compat_changes",
                    "../compat_changes.rs",
                ) => Some("src/subsystems/android/package/compat_changes.rs"),
                ("src/interfaces/cli/mod.rs", "interfaces::cli::release", "../../release.rs") => {
                    Some("src/release.rs")
                }
                ("interfaces/admin/src/lib.rs", "release_label", "../../../src/release.rs") => {
                    Some("src/release.rs")
                }
                ("src/hosted.rs", "hosted::m03", "../tests/differential/m03.rs") => {
                    Some("tests/differential/m03.rs")
                }
                (
                    "src/hosted.rs",
                    "hosted::bionic_resources",
                    "../tests/differential/bionic_resources.rs",
                ) => Some("tests/differential/bionic_resources.rs"),
                ("tests/differential/m03.rs", "hosted::m03::hwui_catalog", "hwui_catalog.rs") => {
                    Some("tests/differential/hwui_catalog.rs")
                }
                _ => None,
            };
            let file = if let Some(file) = mounted {
                PathBuf::from(file)
            } else if !self.file.starts_with("tests/") && safe(Path::new(&custom)) {
                let base = if self.module == self.source_module {
                    parent.parent().unwrap()
                } else {
                    &self.directory
                };
                base.join(custom)
            } else {
                self.invalid_path = true;
                return;
            };
            Source {
                module,
                directory: file.parent().unwrap().into(),
                file,
            }
        } else {
            if self.file.starts_with("tests/") {
                self.invalid_path = true;
                return;
            }
            let flat = normal.with_extension("rs");
            let nested = normal.join("mod.rs");
            let file = match (
                self.root.join(&flat).try_exists(),
                self.root.join(&nested).try_exists(),
            ) {
                (Ok(true), Ok(false)) => flat,
                (Ok(false), Ok(true)) => nested,
                _ => {
                    self.invalid_path = true;
                    return;
                }
            };
            Source {
                module,
                file,
                directory: normal,
            }
        };
        self.report.pending.push(file);
    }
}

impl<'ast> Visit<'ast> for Walk<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        use Item::*;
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
            _ => {
                self.gap(item.span(), "unknown-item");
                return;
            }
        };
        let selected = self.selected(attrs);
        if let Macro(m) = item {
            if self.body != "-" && selected != Some(false) && m.mac.path.is_ident("macro_rules") {
                if let Some(name) = &m.ident {
                    // Even an uncertain redefinition hides an earlier match.
                    let origin = (attrs.is_empty() && format_forwarder(&m.mac)).then(|| m.span());
                    self.local_macros.push((name.unraw().to_string(), origin));
                }
            }
        }
        if selected != Some(true) {
            return;
        }
        self.report.imports.site_item(&self.scope, self.file, item);
        match item {
            Mod(m) => self.module(m),
            Fn(f) => self.function(&f.sig, &f.block),
            Impl(i) => {
                let name = match &*i.self_ty {
                    syn::Type::Path(p) => path(&p.path),
                    _ => format!("<type@{}>", point(i.self_ty.span())),
                };
                let name = if let Some((_, t, _)) = &i.trait_ {
                    format!("<{name} as {}>", path(t))
                } else {
                    name
                };
                let parent = self.owner.clone();
                self.owner = join(&parent, &name);
                visit::visit_item_impl(self, i);
                self.owner = parent;
            }
            Trait(t) => {
                let parent = self.owner.clone();
                self.owner = join(&parent, &t.ident.to_string());
                visit::visit_item_trait(self, t);
                self.owner = parent;
            }
            Macro(m) => self.gap(m.span(), "macro-item"),
            _ => visit::visit_item(self, item),
        }
    }
    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        // Keep visiting known discriminants, but an unknown variant makes
        // the entire import uncertain. Never publish a partial namespace.
        let mut variants = Some(BTreeSet::new());
        self.visit_generics(&item.generics);
        for variant in &item.variants {
            match self.selected(&variant.attrs) {
                Some(true) => {
                    self.visit_variant(variant);
                    if let Some(names) = &mut variants {
                        names.insert(variant.ident.unraw().to_string());
                    }
                }
                Some(false) => {}
                None => variants = None,
            }
        }
        if let Some(names) = variants {
            self.report
                .imports
                .site_enum(&self.scope, &item.ident.unraw().to_string(), names);
        }
    }
    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        if self.active(&f.attrs) {
            self.function(&f.sig, &f.block)
        }
    }
    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        if self.active(&f.attrs) {
            if let Some(body) = &f.default {
                self.function(&f.sig, body)
            }
        }
    }
    fn visit_block(&mut self, block: &'ast Block) {
        let n = self.scope.len();
        let bindings = self.bindings.0.len();
        let macros = self.local_macros.len();
        self.scope
            .push_str(&format!("::#{}", point(block.brace_token.span.open())));
        for stmt in &block.stmts {
            match stmt {
                syn::Stmt::Local(l) => {
                    if self.active(&l.attrs) {
                        visit::visit_local(self, l);
                        self.bindings.visit_pat(&l.pat);
                    }
                }
                syn::Stmt::Macro(m) => {
                    if self.active(&m.attrs) {
                        self.visit_macro(&m.mac);
                    }
                }
                _ => self.visit_stmt(stmt),
            }
        }
        self.scope.truncate(n);
        self.bindings.0.truncate(bindings);
        self.local_macros.truncate(macros);
    }
    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if self.active(&arm.attrs) {
            self.scoped("branch", |s| {
                s.bindings.visit_pat(&arm.pat);
                visit::visit_arm(s, arm);
            })
        }
    }
    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if self.depth >= 16 {
            self.gap(m.span(), "macro-depth");
            return;
        }
        self.depth += 1;
        self.scoped("macro-arg", |s| {
            if let Some(span) = s.format_origin(&m.path) {
                use syn::{Token, punctuated::Punctuated};
                let Ok(args) = m.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
                else {
                    s.gap(m.span(), "opaque-macro");
                    return;
                };
                s.gap(m.span(), &format!("local-format-forwarder@{}", point(span)));
                for arg in args {
                    s.visit_expr(&arg);
                }
            } else if m.path.segments.last().is_some_and(|p| p.ident == "matches") {
                let Some((value, pat, guard)) = match_arguments(m) else {
                    s.gap(m.span(), "opaque-macro");
                    return;
                };
                s.visit_expr(&value);
                if let Some(expr) = guard {
                    s.scoped("branch", |s| {
                        s.bindings.visit_pat(&pat);
                        s.visit_expr(&expr);
                    });
                }
            } else if let Some(args) = calls::arguments(m) {
                for arg in &args {
                    s.visit_expr(arg);
                }
            } else {
                s.gap(m.span(), "opaque-macro");
            }
        });
        self.depth -= 1;
    }
    fn visit_expr(&mut self, e: &'ast Expr) {
        use Expr::*;
        let attrs: &[Attribute] = match e {
            Call(v) => &v.attrs,
            Block(v) => &v.attrs,
            If(v) => &v.attrs,
            Closure(v) => &v.attrs,
            Async(v) => &v.attrs,
            MethodCall(v) => &v.attrs,
            Macro(v) => &v.attrs,
            Match(v) => &v.attrs,
            ForLoop(v) => &v.attrs,
            While(v) => &v.attrs,
            Loop(v) => &v.attrs,
            Try(v) => &v.attrs,
            Return(v) => &v.attrs,
            _ => &[],
        };
        if !self.active(attrs) {
            return;
        }
        match e {
            Closure(c) => self.scoped("closure", |s| {
                for p in &c.inputs {
                    s.bindings.visit_pat(p)
                }
                s.visit_expr(&c.body)
            }),
            Async(_) => self.scoped("async", |s| visit::visit_expr(s, e)),
            If(_) => self.scoped("branch", |s| visit::visit_expr(s, e)),
            ForLoop(f) => {
                // Build the iterator before the pattern is bound. In a
                // nested for, only the enclosing loops apply at this point.
                self.visit_expr(&f.expr);
                self.scoped("loop", |s| {
                    s.bindings.visit_pat(&f.pat);
                    s.visit_block(&f.body)
                })
            }
            Loop(_) | While(_) => self.scoped("loop", |s| visit::visit_expr(s, e)),
            _ => {
                match e {
                    Call(c) => self.call(c),
                    MethodCall(c) if STAGES.contains(&c.method.to_string().as_str()) => {
                        self.gap(c.span(), "receiver")
                    }
                    _ => (),
                }
                visit::visit_expr(self, e)
            }
        }
    }
}

fn safe(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|p| matches!(p, Component::Normal(_)))
        && path
            .to_str()
            .is_some_and(|s| !s.contains(['\t', '\r', '\n']))
}

fn scan(root: &Path, target: &str, features: &[&str]) -> io::Result<Vec<String>> {
    let file = match target {
        "lib" => "src/lib.rs",
        "bin" => "src/main.rs",
        "admin" => "interfaces/admin/src/lib.rs",
        "settings" => "interfaces/settings/src/main.rs",
        "studio" => "interfaces/studio/src/main.rs",
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let mut features = features.to_vec();
    if features.iter().any(|s| {
        s.is_empty()
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    }) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    features.sort_unstable();
    features.dedup();
    let mut report = Report::default();
    let mut seen = BTreeSet::new();
    report.pending.push(Source {
        module: String::new(),
        file: file.into(),
        directory: Path::new(file).parent().unwrap().into(),
    });
    while let Some(src) = report.pending.pop() {
        if !safe(&src.file) || !seen.insert(src.file.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "repeated or invalid site source",
            ));
        }
        let mut full = root.to_owned();
        for part in src.file.components() {
            full.push(part);
            if fs::symlink_metadata(&full)?.is_symlink() {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        let file = src.file.to_str().unwrap();
        let s = fs::read_to_string(full)?;
        let ast = syn::parse_file(&s).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, format!("invalid syntax {file}"))
        })?;
        report
            .rows
            .push(format!("site-file\t{file}\t{}\t{}", s.len(), src.module));
        let mut walk = Walk {
            report: &mut report,
            root,
            source_module: &src.module,
            features: &features,
            file,
            module: src.module.clone(),
            directory: src.directory,
            scope: src.module.clone(),
            owner: src.module.clone(),
            body: "-".into(),
            context: Vec::new(),
            bindings: Bindings::default(),
            local_macros: Vec::new(),
            depth: 0,
            invalid_path: false,
        };
        if walk.active(&ast.attrs) {
            walk.visit_file(&ast)
        }
        if walk.invalid_path {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid site module path in {file}"),
            ));
        }
    }
    let mut rows = report.finish(target);
    rows.insert(0, format!("site-run\t1\t{target}\t{}", features.join(",")));
    rows.push(format!("site-end\t{}", rows.len()));
    Ok(rows)
}

pub(crate) fn run(root: &Path, target: &str, features: &[&str]) -> io::Result<()> {
    let rows = scan(root, target, features)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in rows {
        writeln!(out, "{line}")?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, symlink},
        path::PathBuf,
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let mut path = std::env::temp_dir();
            path.push(format!(
                "sites-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
        fn put(&self, path: &str, data: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        fn lib(&self, data: &str) -> String {
            self.put("src/lib.rs", data);
            scan(&self.0, "lib", &["telemetry"]).unwrap().join("\n")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn body_ownership() {
        let f = Fixture::new();
        let out=f.lib(r#"
            fn empty() {}
            trait T { fn run() {} fn required(); }
            impl T for A { fn run() { fn local() { crate::platforms::macos::stages::mark("process.main"); } } }
            impl T for B { fn run() { let f=|| crate::platforms::macos::stages::mark("process.main"); } }
            extern "C" fn callback() {}
        "#);
        assert_eq!(out.matches("site-body\t").count(), 6, "{out}");
        for name in [
            "empty",
            "T::run",
            "<A as T>::run::local",
            "<B as T>::run",
            "callback",
        ] {
            assert!(out.contains(name), "{out}");
        }
        let calls: Vec<_> = out
            .lines()
            .filter(|s| s.starts_with("site-call\t"))
            .collect();
        assert_eq!(calls.len(), 2);
        assert!(
            calls
                .iter()
                .any(|s| s.contains("::local") && !s.contains("closure"))
        );
        assert!(
            calls
                .iter()
                .any(|s| s.contains("<B as T>::run") && s.contains("closure"))
        );
    }

    #[test]
    fn namespace_prefix() {
        let out = Fixture::new().lib(
            r#"
            mod platforms { pub mod macos {pub mod stages {pub fn timed(){} pub fn mark(){} }} }
            mod session {
                pub fn session(_:usize){}
                pub fn other(_:usize){}
                pub use crate::platforms::macos::stages::timed as record;
                mod adapter { use super::*; fn start(){ record("images.read", work); } }
            }
            use session::{session, other};
            mod log { pub fn mark(){} }
            use crate::platforms::macos::stages::mark as log;
            fn run(){
                session(1); other(1); session::other(1);
                session::record("images.hash", work);
                log("process.main");
                log::mark("launch.room");
            }
        "#,
        );
        assert!(!out.contains("site-gap"), "{out}");
        assert_eq!(out.matches("site-call\t").count(), 3, "{out}");
        for label in ["images.read", "images.hash", "process.main"] {
            assert!(out.contains(label), "{out}");
        }
        assert!(!out.contains("launch.room"));
        let bad = Fixture::new().lib(r#"
            use b as a; use a as b;
            mod fork { pub fn mark(){} }
            use x as fork; use y as fork;
            mod missing { pub fn mark(){} }
            use unknown as missing;
            fn run(){ a("process.main"); fork::mark("process.main"); missing::mark("process.main"); }
        "#);
        assert_eq!(bad.matches("ambiguous-binding").count(), 3, "{bad}");
        assert!(!bad.contains("site-call"));
    }

    #[test]
    fn graph_policy_isolation() {
        let mut graph = crate::layers::Graph::default();
        let file = syn::parse_file(
            r#"
            mod selection { pub fn selection(){} pub fn installed(){} }
            use selection::{selection, installed};
            fn run() { selection::installed(); }
        "#,
        )
        .unwrap();
        graph.add("", "fixture.rs", &file, &[]);
        let (edges, issues) = graph.finish();
        assert!(edges.is_empty());
        assert!(
            issues
                .iter()
                .any(|s| s.contains("unresolved alias") && s.contains("selection::installed")),
            "{issues:?}"
        );
    }

    #[test]
    fn enum_local_glob() {
        let out = Fixture::new().lib(
            r#"
            mod client {
                use crate::facade::Role as Principal;
                use crate::platforms::macos::stages::mark;
                mod child {
                    use super::*;
                    fn launch() { use Principal::*; mark("launch.room"); }
                    fn other() { mark("process.main"); }
                }
            }
            mod facade {
                pub use self::policy::Role;
                mod policy { pub enum Role { Idle, mark(&'static str) } }
            }
            mod platforms { pub mod macos { pub mod stages { pub fn mark(_: &str){} } } }
            use crate::facade::Role as BinderFixturePrincipal;
            fn run() { use BinderFixturePrincipal::*; mark("images.hash"); }
        "#,
        );
        assert!(!out.contains("site-gap"), "{out}");
        assert_eq!(out.matches("site-call\t").count(), 1, "{out}");
        assert!(out.contains("process.main"));
    }

    #[test]
    fn enum_glob_limits() {
        let out = Fixture::new().lib(r#"
            mod platforms { pub mod macos { pub mod stages { pub fn mark(_: &str){} } } }
            use crate::platforms::macos::stages::mark;
            enum Disabled { #[cfg(test)] mark(&'static str) }
            enum Enabled { #[cfg(feature="telemetry")] mark(&'static str) }
            fn a() { use Disabled::*; mark("images.read"); }
            fn b() { use Enabled::*; mark("images.hash"); }
            fn c() { use Enabled::*; use crate::platforms::macos::stages::mark; mark("process.main"); }
        "#);
        assert!(!out.contains("site-gap"), "{out}");
        assert_eq!(out.matches("site-call\t").count(), 2, "{out}");
        assert!(out.contains("images.read") && out.contains("process.main"));
        assert!(!out.contains("images.hash"));
        let bad = Fixture::new().lib(
            r#"
            mod m {
                enum Private { One }
                mod hidden { pub enum Deep { Two } }
                pub enum Visible { Three }
                use self::Visible as Secret;
                pub use self::Private as Leaked;
            }
            enum Maybe { #[cfg(unsupported_platform)] Four }
            fn denied(){
                use crate::m::Private::*;
                use crate::m::hidden::Deep::*;
                use crate::m::Secret::*;
                use crate::m::Leaked::*;
                use Maybe::*;
                use io::ErrorKind::*;
            }
            enum First { Same }
            enum Second { Same }
            fn conflicts() { use First::*; use Second::*; }
        "#,
        );
        for name in [
            "Private",
            "Deep",
            "Secret",
            "Leaked",
            "Maybe",
            "io::ErrorKind",
        ] {
            assert!(
                bad.lines()
                    .any(|s| s.contains("unresolved glob") && s.ends_with(name)),
                "{bad}"
            );
        }
        assert!(
            bad.contains("ambiguous glob") && bad.contains("Same"),
            "{bad}"
        );
    }

    #[test]
    fn enum_glob_policy() {
        let mut graph = crate::layers::Graph::default();
        let file = syn::parse_file("enum Role { Server } fn run() { use Role::*; }").unwrap();
        graph.add("", "fixture.rs", &file, &[]);
        let (edges, issues) = graph.finish();
        assert!(edges.is_empty());
        assert!(
            issues
                .iter()
                .any(|s| s.contains("unresolved glob") && s.ends_with("Role"))
        );
    }

    #[test]
    fn resolve_stage() {
        let out=Fixture::new().lib(r#"
            mod platforms { pub mod macos {pub mod stages {pub fn timed(){} }} pub use self::macos::stages; }
            use crate::platforms::stages::{self, timed as region};
            mod child {
                use super::*;
                fn start() {
                    region("launch.select", work);
                    stages::timed("launch.room", work);
                    { use crate::platforms::stages::timed as read; read("images.read", work); }
                    let region=another;
                    region("images.hash", work);
                }
            }
            fn other(timed: F) {timed("images.inspect",work);}
            mod unrelated {fn mark(_: &str){} fn f(){mark("process.main");}}
        "#);
        assert_eq!(out.matches("site-call\t").count(), 3, "{out}");
        for label in ["launch.select", "launch.room", "images.read"] {
            assert!(out.contains(label));
        }
        assert!(
            !out.contains("images.hash")
                && !out.contains("images.inspect")
                && !out.contains("process.main")
        );
        assert!(out.contains("shadowed"));
    }

    #[test]
    fn variant_selection() {
        let f = Fixture::new();
        f.put("src/variant.rs", "fn selected(){}");
        f.put("src/inner.rs", "fn alternate(){}");
        let active = f.lib(
            r#"
            #[cfg_attr(feature="telemetry",path="variant.rs")] mod inner;
            #[cfg(test)] mod frozen;
            #[test] fn fixture() { crate::platforms::macos::stages::mark("images.read"); }
            #[cfg(unclassified)] fn unresolved() {}
            #[cfg(not(feature="telemetry"))] fn only_off(){}
            #[cfg(unclassified)] fn unknown(){}
            fn run(){
                #[cfg(feature="telemetry")] crate::platforms::macos::stages::mark("process.main");
                #[cfg(test)] crate::platforms::macos::stages::mark("quickcore.planned");
            }
        "#,
        );
        let off = scan(&f.0, "lib", &[]).unwrap().join("\n");
        assert!(
            active.contains("inner::selected") && active.contains("process.main"),
            "{active}"
        );
        assert!(!active.contains("only_off") && !active.contains("quickcore.planned"));
        assert!(
            off.contains("inner::alternate")
                && off.contains("only_off")
                && !off.contains("process.main")
        );
        assert!(active.contains("unknown-cfg") && active.contains("site-inactive\t"));
        assert!(
            !active.contains("unresolved")
                && !active.contains("fixture")
                && !active.contains("images.read")
        );
    }

    #[test]
    fn matches_guard() {
        let out = Fixture::new().lib(r#"
            use crate::platforms::macos::stages::{timed, mark};
            fn f() {
                matches!(timed("launch.room", work), | Some(v) | Other(v) if timed("images.hash", work),);
                std::matches!(value, mark(_),);
                core::matches!(value, Some(mark) if mark("images.read"));
                assert!(failed, "{}", matches!(v, Some(_) if timed("select.signature", work)));
                mark("process.main");
                matches!(value, Some(_) if timed("images.inspect", work), extra);
                alloc::matches!(timed("session.snapshot", work), _ if timed("images.inspect", work));
            }
            macro_rules! matches { ($x:expr, $($rest:tt)*) => { true }; }
            fn discarded() { matches!(x, _ if timed("launch.resolve", work)); }
            macro_rules! vec { ($x:expr) => { ($x,$x) }; }
            fn duplicated() { vec![timed("launch.select", work)]; }
        "#);
        let calls: Vec<_> = out
            .lines()
            .filter(|l| l.starts_with("site-call\t"))
            .collect();
        assert_eq!(calls.len(), 6, "{out}");
        for (label, context) in [
            ("launch.room", "macro-arg"),
            ("images.hash", "macro-arg,branch"),
            ("select.signature", "macro-arg,macro-arg,branch"),
            ("process.main", "direct"),
            ("launch.resolve", "macro-arg,branch"),
            ("launch.select", "macro-arg"),
        ] {
            assert!(
                calls
                    .iter()
                    .any(|c| c.contains(label) && c.ends_with(context)),
                "{out}"
            );
        }
        assert!(!out.contains("images.read") && !out.contains("images.inspect"));
        assert!(!out.contains("session.snapshot"));
        assert_eq!(out.matches("opaque-macro").count(), 2, "{out}");
        assert!(
            out.contains("shadowed") && out.contains("opaque-macro"),
            "{out}"
        );
    }

    #[test]
    fn for_iterable_context() {
        let out = Fixture::new().lib(r#"
            use crate::platforms::macos::stages::{timed, mark};
            fn run() {
                for value in timed("launch.room", iter).map(|x| timed("images.hash", || x)) {
                    mark("process.main");
                }
                while timed("images.inspect", ready) { mark("worker.runner"); }
                if enabled { for _ in timed("images.read", items) {} }
                mark("quickcore.planned");
            }
        "#);
        assert_eq!(out.matches("site-call\t").count(), 7, "{out}");
        for suffix in [
            "launch.room\tspan\tdirect",
            "images.hash\tspan\tclosure",
            "process.main\tpoint\tloop",
            "images.inspect\tspan\tloop",
            "worker.runner\tpoint\tloop",
            "images.read\tspan\tbranch",
            "quickcore.planned\tpoint\tdirect",
        ] {
            assert!(out.lines().any(|s| s.ends_with(suffix)), "{out}");
        }
    }

    #[test]
    fn for_nested_scope() {
        let out = Fixture::new().lib(r#"
            use crate::platforms::macos::stages::{timed, mark};
            fn run() {
                for _ in outer {
                    for timed in timed("select.signature", items) {
                        timed("images.read", work);
                        mark("process.main");
                    }
                    timed("launch.select", work);
                }
                mark("quickcore.planned");
            }
        "#);
        assert_eq!(out.matches("site-call\t").count(), 4, "{out}");
        assert_eq!(out.matches("shadowed").count(), 1, "{out}");
        assert!(!out.contains("images.read"));
        for suffix in [
            "select.signature\tspan\tloop",
            "process.main\tpoint\tloop,loop",
            "launch.select\tspan\tloop",
            "quickcore.planned\tpoint\tdirect",
        ] {
            assert!(out.lines().any(|s| s.ends_with(suffix)), "{out}");
        }
    }

    #[test]
    fn local_format_origin() {
        let out = Fixture::new().lib(
            r#"use crate::platforms::macos::stages::timed;
fn sample() {
    macro_rules! announce { ($($arg:tt)*) => { writeln!(out, $($arg)*).unwrap() }; }
    announce!("do-not-emit {}", timed("launch.room", work));
    if flag { announce!("{}", timed("images.hash", work),); }
    announce!("no operation");
}
fn other() { announce!("{}", timed("images.read", work)); }
"#,
        );
        assert_eq!(
            out.matches("local-format-forwarder@3:5").count(),
            3,
            "{out}"
        );
        assert_eq!(out.matches("site-gap\t").count(), 5, "{out}");
        assert_eq!(out.matches("site-call\t").count(), 2, "{out}");
        assert!(
            out.contains("\t4:33\ttimed\tlaunch.room\tspan\tmacro-arg"),
            "{out}"
        );
        assert!(out.contains("images.hash\tspan\tbranch,macro-arg"), "{out}");
        assert!(!out.contains("do-not-emit") && !out.contains("images.read"));
    }

    #[test]
    fn local_format_barriers() {
        let out = Fixture::new().lib(
            r#"use crate::platforms::macos::stages::timed;
fn sample() {
    line!(timed("images.read", work));
    macro_rules! line { ($($arg:tt)*) => { writeln!(out, $($arg)*).unwrap() } }
    other::line!(timed("images.read", work));
    line!(timed("images.read", work), @);
    {
        macro_rules! line { ($($arg:tt)*) => { () } }
        line!(timed("images.read", work));
    }
    #[cfg(test)] macro_rules! line { ($($arg:tt)*) => { () } }
    line!("{}", timed("images.hash", work));
    #[cfg(uncertain)] macro_rules! line { ($($arg:tt)*) => { () } }
    line!(timed("images.read", work));
    macro_rules! twice { ($($arg:tt)*) => { writeln!(out, $($arg)*, $($arg)*).unwrap() } }
    twice!(timed("images.read", work));
    macro_rules! extra { ($($arg:tt)*) => { writeln!(out, $($arg)*).unwrap() }; () => {} }
    extra!(timed("images.read", work));
}
"#,
        );
        assert_eq!(
            out.matches("local-format-forwarder@4:5").count(),
            1,
            "{out}"
        );
        assert_eq!(out.matches("site-call\t").count(), 1, "{out}");
        assert!(out.contains("images.hash\tspan\tmacro-arg"), "{out}");
        assert_eq!(out.matches("opaque-macro").count(), 7, "{out}");
        assert!(out.contains("unknown-cfg") && !out.contains("images.read"));
    }

    #[test]
    fn macro_boundary() {
        let f = Fixture::new();
        let mut nested = "crate::platforms::macos::stages::mark(\"quickcore.planned\")".to_owned();
        for _ in 0..18 {
            nested = format!("vec![{nested}]");
        }
        let out = f.lib(
            &(r#"
            generate_methods!(sensitive_name);
            fn f(name:&'static str){
                assert!(crate::platforms::macos::stages::timed("launch.room", work));
                crate::platforms::macos::stages::mark("synthetic_confidential");
                crate::platforms::macos::stages::mark(name);
                "#
            .to_owned()
                + &nested
                + "; }"),
        );
        assert!(
            out.contains("macro-arg") && out.contains("launch.room"),
            "{out}"
        );
        for reason in [
            "macro-item",
            "macro-depth",
            "unknown-label",
            "dynamic-label",
        ] {
            assert!(out.contains(reason));
        }
        assert!(!out.contains("synthetic_confidential") && !out.contains("sensitive_name"));
        assert!(!out.contains("quickcore.planned"));
    }

    #[test]
    fn transport_collision() {
        let out = Fixture::new().lib(
            r#"
            use crate::platforms::macos::stages as s;
            fn x() {
                s::mark("process.main"); s::mark("process.main");
                s::mark("process.main");
                s::timed_bytes("images.read",size,work);
            }
        "#,
        );
        assert_eq!(out.matches("transport-collision").count(), 1, "{out}");
        assert_eq!(out.matches("site-call\t").count(), 4);
        assert!(out.contains("timed_bytes"));
        assert!(out.contains("point"));
        let f = Fixture::new();
        f.put(
            "src/platforms/macos/stages.rs",
            "fn timed(){timed_bytes(stage,0,work)} fn timed_bytes(){}",
        );
        let local = f.lib("mod platforms {pub mod macos {pub mod stages;}}");
        assert!(local.contains("forwarder") && !local.contains("site-call\t"));
    }

    #[test]
    fn verdict_entry() {
        let out = Fixture::new().lib(
            r#"
            mod platforms { pub mod macos { pub mod stages { pub fn timed_result(){} } } }
            use crate::platforms::macos::stages::{self, timed_result as settled};
            fn open() -> R {
                stages::timed_result("launch.admitted", 0, || work())?;
                settled("images.read", 7, work)
            }
            fn method(p: P) { p.timed_result("images.hash", 0, work); }
            mod other { fn timed_result(){} fn f(){ timed_result("process.main", 0, work); } }
        "#,
        );
        assert_eq!(out.matches("site-call\t").count(), 2, "{out}");
        for label in ["launch.admitted", "images.read"] {
            assert!(out.contains(&format!("\ttimed_result\t{label}\tspan\tdirect")), "{out}");
        }
        assert_eq!(out.matches("\treceiver").count(), 1, "{out}");
        assert!(!out.contains("images.hash") && !out.contains("process.main"));
    }

    #[test]
    fn source_roots() {
        let f = Fixture::new();
        f.put("src/main.rs", "#[cfg(feature=\"keystore\")] mod hosted;");
        f.put(
            "src/hosted.rs",
            r#"#[path="../tests/differential/m03.rs"] mod m03;"#,
        );
        f.put(
            "tests/differential/m03.rs",
            r#"#[path="hwui_catalog.rs"] mod hwui_catalog;
            fn child(){aether::stages::mark("worker.runner");}"#,
        );
        f.put("tests/differential/hwui_catalog.rs", "fn sample(){}");
        let out = scan(&f.0, "bin", &["keystore"]).unwrap().join("\n");
        assert!(
            out.contains("hosted::m03::hwui_catalog::sample") && out.contains("worker.runner"),
            "{out}"
        );
        assert!(
            !scan(&f.0, "bin", &[])
                .unwrap()
                .join("\n")
                .contains("worker.runner")
        );
        for (scope, file) in [("admin", "lib"), ("studio", "main"), ("settings", "main")] {
            f.put(
                &format!("interfaces/{scope}/src/{file}.rs"),
                "fn sample(){}",
            );
            let out = scan(&f.0, scope, &[]).unwrap().join("\n");
            assert!(out.contains(&format!("interfaces/{scope}/src/{file}.rs")));
        }
        f.put("src/release.rs", "fn label() {}");
        f.put(
            "interfaces/admin/src/lib.rs",
            r#"#[path="../../../src/release.rs"] mod release_label;"#,
        );
        let admin = scan(&f.0, "admin", &[]).unwrap().join("\n");
        assert!(admin.contains("release_label::label"));
        f.put(
            "interfaces/admin/src/lib.rs",
            r#"#[path="../../../src/release.rs"] mod renamed;"#,
        );
        assert!(scan(&f.0, "admin", &[]).is_err());
        f.put("tests/differential/other.rs", "fn forbidden(){}");
        f.put(
            "src/hosted.rs",
            r#"#[path="../tests/differential/other.rs"] mod m03;"#,
        );
        assert!(scan(&f.0, "bin", &["keystore"]).is_err());
        f.put("src/lib.rs", "mod ghost;");
        symlink(
            f.0.join("tests/differential/other.rs"),
            f.0.join("src/ghost.rs"),
        )
        .unwrap();
        assert!(scan(&f.0, "lib", &[]).is_err());
        f.put("src/lib.rs", "#[path=\"lib.rs\"] mod again;");
        assert!(scan(&f.0, "lib", &[]).is_err());
    }
}
