//! Follow Rust module declarations instead of scanning every file on disk.
//! Otherwise an inactive backend, a test fixture or an obsolete file could
//! change the result of the product's dependency check.
mod calls;
mod inventory_calls;
mod layers;
mod metrics;
mod sites;

#[cfg(test)]
use std::collections::BTreeSet;
use std::collections::{BTreeMap, btree_map::Entry};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Scan = (layers::Edges, Vec<String>, Vec<(String, syn::File)>);

fn scan(root: &Path, features: &[&str]) -> Scan {
    scan_resolving(root, features, Path::canonicalize)
}

fn scan_resolving(
    root: &Path,
    features: &[&str],
    mut resolve: impl FnMut(&Path) -> std::io::Result<PathBuf>,
) -> Scan {
    let mut graph = layers::Graph::default();
    let mut stack = vec![(String::new(), PathBuf::from("lib.rs"), PathBuf::new())];
    let mut files = Vec::new();
    let mut errors = Vec::new();
    let mut visited = BTreeMap::new();
    // Fix the source boundary for this walk. Resolving it per module does
    // redundant filesystem work and lets a retargeted root change policy.
    // Every child still needs its own check, including explicit paths.
    let Ok(boundary) = resolve(root) else {
        return (Default::default(), vec!["missing source directory".into()], files);
    };
    while let Some((module, relative, directory)) = stack.pop() {
        let path = root.join(&relative);
        let label = relative.to_string_lossy().into_owned();
        // A path attribute can otherwise escape the checkout or feed this walk
        // back into an ancestor. A repeated file needs explicit review.
        let Ok(real) = resolve(&path) else {
            errors.push(format!("missing {label}"));
            continue;
        };
        let entry = match visited.entry(real) {
            Entry::Vacant(entry) if entry.key().starts_with(&boundary) => entry,
            _ => {
                errors.push(format!("unresolved repeated or external file {label}"));
                continue;
            }
        };
        let source = std::fs::read_to_string(entry.key());
        entry.insert(());
        let ast = match source
            .map_err(|e| e.to_string())
            .and_then(|s| syn::parse_file(&s).map_err(|e| e.to_string()))
        {
            Ok(file) => file,
            Err(error) => {
                errors.push(format!("unresolved {label} {error}"));
                continue;
            }
        };
        graph.add(&module, &label, &ast, features);
        for (child, explicit) in graph.children.drain(..) {
            let tail = if module.is_empty() {
                child.as_str()
            } else {
                &child[module.len() + 2..]
            };
            let normal = directory.join(tail.replace("::", "/"));
            if let Some(custom) = explicit {
                let parent = if tail.contains("::") {
                    normal.parent().unwrap()
                } else {
                    relative.parent().unwrap()
                };
                let source = parent.join(custom);
                stack.push((
                    child,
                    source.clone(),
                    source.parent().unwrap_or(Path::new("")).to_path_buf(),
                ));
                continue;
            }
            let flat = normal.with_extension("rs");
            let nested = normal.join("mod.rs");
            let source = match (root.join(&flat).is_file(), root.join(&nested).is_file()) {
                (true, false) => flat,
                (false, true) => nested,
                (true, true) => {
                    errors.push(format!("ambiguous {label} {child}"));
                    continue;
                }
                _ => {
                    errors.push(format!("missing {label} {child}"));
                    continue;
                }
            };
            stack.push((child, source, normal));
        }
        files.push((label, ast));
    }
    let (edges, mut findings) = graph.finish();
    findings.extend(errors);
    findings.sort();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    (edges, findings, files)
}

/// Run from the checkout root. Profiles are explicit so a report is never
/// mistaken for analysis of Cargo's entire feature matrix.
fn main() -> ExitCode {
    let features = std::env::args().skip(1).collect::<Vec<_>>();
    if features.first().is_some_and(|flag| flag == "--sites") {
        let Some(scope) = features.get(1) else {
            eprintln!("--sites requires lib, bin, admin, settings or studio");
            return ExitCode::FAILURE;
        };
        let names = features[2..].iter().map(String::as_str).collect::<Vec<_>>();
        return match sites::run(Path::new("."), scope, &names) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("incomplete site inventory: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let inventory = match features.as_slice() {
        [flag] if flag == "--calls" => Some(calls::Mode::Calls),
        [flag] if flag == "--calls-with-spans" => Some(calls::Mode::WithSpans),
        [flag] if flag == "--macro-arguments" => Some(calls::Mode::Arguments),
        _ => None,
    };
    if let Some(mode) = inventory {
        let out = std::io::BufWriter::new(std::io::stdout().lock());
        return match inventory_calls::run(Path::new("src"), out, mode) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("incomplete call inventory: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let names = features.iter().map(String::as_str).collect::<Vec<_>>();
    let (edges, issues, files) = scan(Path::new("src"), &names);
    for (source, target) in edges {
        println!("edge\t{source}\t{target}");
    }
    for line in metrics::report(&files) {
        println!("{line}");
    }
    for item in &issues {
        eprintln!("{item}");
    }
    if issues.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_one_root_but_checks_every_child() -> std::io::Result<()> {
        use std::fs;
        let work = std::env::temp_dir().join(format!("aether-scan-{}", std::process::id()));
        fs::create_dir(&work)?;
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(work.clone());
        let root = work.join("src");
        fs::create_dir(&root)?;
        fs::write(root.join("lib.rs"), "mod a; mod b; mod external;")?;
        fs::write(root.join("a.rs"), "")?;
        fs::write(root.join("b.rs"), "")?;
        let external = work.join("outside.rs");
        fs::write(&external, "")?;
        std::os::unix::fs::symlink(external, root.join("external.rs"))?;
        let mut roots = 0;
        let mut children = 0;
        let (_, issues, parsed) = scan_resolving(&root, &[], |path| {
            if path == root {
                roots += 1;
            } else {
                children += 1;
            }
            path.canonicalize()
        });
        assert_eq!(parsed.len(), 3);
        assert!(issues.iter().any(|issue| issue.contains("external file external.rs")));
        assert_eq!((roots, children), (1, 4));
        let (_, issues, parsed) = scan(&work.join("missing"), &[]);
        assert_eq!(issues, ["missing source directory"]);
        assert!(parsed.is_empty());
        Ok(())
    }

    #[test]
    fn modules_follow_path_and_reject_ambiguous_sources() {
        let root = std::env::temp_dir().join(format!("aether-graph-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(
            root.join("lib.rs"),
            r#"mod core { pub mod app {} }
            #[path="helper.rs"] mod shared;
            #[cfg(test)] mod never;
            mod platforms;"#,
        )
        .unwrap();
        std::fs::write(root.join("helper.rs"), "use crate::core::app;").unwrap();
        std::fs::create_dir(root.join("platforms")).unwrap();
        for file in ["platforms/mod.rs", "platforms.rs"] {
            std::fs::write(root.join(file), "").unwrap();
        }
        let (_, problems, files) = scan(&root, &[]);
        std::fs::remove_dir_all(root).unwrap();
        assert!(files.iter().any(|(path, _)| path == "helper.rs"));
        assert!(problems.iter().any(|p| p.contains("forbidden helper.rs:1")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("ambiguous") && p.contains("platforms"))
        );
        assert!(!problems.iter().any(|p| p.contains("never")));
    }
    /// Keep the public Linux spelling for legacy callers while preventing
    /// new code in the Android authorities from importing a dispatcher.
    /// Restrict the check to these production modules so the focused test
    /// does not execute the full architecture scan in a TDD iteration.
    fn assert_guest_leaf(paths: &[&str]) {
        assert_guest_edges(paths, true);
    }

    fn assert_guest_edges(paths: &[&str], uses_abi: bool) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/subsystems/android");
        for path in paths {
            let mut graph = layers::Graph::default();
            graph.add("","fixture.rs",&syn::parse_file("mod subsystems { mod android; mod linux; mod guest_abi; } pub use subsystems::linux;").unwrap(),&[]);
            let text = std::fs::read_to_string(root.join(path)).unwrap();
            let module = path
                .trim_end_matches(".rs")
                .trim_end_matches("/mod")
                .replace("/", "::");
            graph.add(
                &format!("subsystems::android::{module}"),
                path,
                &syn::parse_file(&text).unwrap(),
                &["keystore"],
            );
            let (edges, problems) = graph.finish();
            let references = |name: &str| {
                edges.contains(&("subsystems/android".into(), format!("subsystems/{name}")))
            };
            assert!(!references("linux"), "{path}: {problems:?}");
            assert_eq!(references("guest_abi"), uses_abi, "{path}: {problems:?}");
        }
    }

    #[test]
    fn android_page_consumers_do_not_import_linux() {
        assert_guest_leaf(&["binder/buffers.rs", "lmkd/pressure.rs"]);
        assert_guest_edges(&[
            "binder/mod.rs",
            "binder/device.rs",
            "lmkd/mod.rs",
            "lmkd/supervision.rs",
            "lmkd/clients.rs",
        ], false);
    }

    #[test]
    fn netd_uses_guest_contracts_instead_of_linux_dispatch() {
        assert_guest_leaf(&[
            "netd/apps/server.rs",
            "netd/apps/resolver.rs",
            "netd/control.rs",
            "netd/mod.rs",
        ]);
        // The facade and private wire depend on neither guest ABI nor Linux dispatch.
        assert_guest_edges(&["netd/apps/mod.rs", "netd/apps/wire.rs"], false);
    }

    /// Package inspection and Zygote protocol parsing are built even without
    /// the credentials backend. Their leaf dependencies must be there too.
    #[test]
    fn headless_primitives_do_not_require_keystore() {
        use syn::{
            Item,
            visit::{self, Visit},
        };
        #[derive(Default)]
        struct Available(BTreeSet<String>);
        impl<'ast> Visit<'ast> for Available {
            fn visit_item(&mut self, item: &'ast Item) {
                let (attrs, ident) = match item {
                    Item::Fn(f) => (&f.attrs, &f.sig.ident),
                    Item::Const(c) => (&c.attrs, &c.ident),
                    Item::Struct(s) => (&s.attrs, &s.ident),
                    _ => return visit::visit_item(self, item),
                };
                if !attrs.iter().any(|a| a.path().is_ident("cfg")) {
                    self.0.insert(ident.to_string());
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src");
        let mut missing = Vec::new();
        for (file, names) in [
            ("shared/algorithms/digest.rs", &["sha256_stream_hex"][..]),
            ("platforms/macos/unix_stream.rs", &["Interruptible"][..]),
            (
                "subsystems/android/package/manifest.rs",
                &[
                    "IS_SPLIT_REQUIRED",
                    "ISOLATED_SPLITS",
                    "SPLIT_TYPES",
                    "REQUIRED_SPLIT_TYPES",
                    "REVISION_CODE",
                ][..],
            ),
        ] {
            let mut available = Available::default();
            available.visit_file(
                &syn::parse_file(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap(),
            );
            missing.extend(names.iter().filter(|n| !available.0.contains(**n)).copied());
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn memory_transitions_have_independent_owners() {
        // The mapping code must not own the path that turns a verified
        // private copy into executable code. A rename alone proves nothing.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/subsystems/linux/memory");
        let mut owners = std::collections::BTreeMap::new();
        let mut paths = vec![root.join("syscalls.rs")];
        if let Ok(entries) = root.join("syscalls").read_dir() {
            paths.extend(entries.map(|e| e.unwrap().path()));
        }
        for path in paths.iter().filter(|p| p.is_file()) {
            let file = syn::parse_file(&std::fs::read_to_string(path).unwrap()).unwrap();
            for item in file.items {
                if let syn::Item::Impl(block) = item {
                    for member in block.items {
                        if let syn::ImplItem::Fn(method) = member {
                            owners.insert(method.sig.ident.to_string(), path);
                        }
                    }
                }
            }
        }
        for group in [
            ["map", "map_binder_receiver", "munmap"],
            ["mprotect", "seal_late_code", "seal_code_copy"],
            ["madvise", "materialize_array", "msync_probe"],
        ] {
            for name in &group[1..] {
                assert_eq!(owners[group[0]], owners[*name]);
            }
        }
        let groups = BTreeSet::from([owners["map"], owners["mprotect"], owners["madvise"]]);
        assert_eq!(
            groups.len(),
            3,
            "mapping, code protection and advice have distinct effects"
        );
    }
}
