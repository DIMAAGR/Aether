//! Small source fixtures isolate the module graph from the checkout and Cargo features.
use crate::layers::{Edges, inspect};

fn graph(source: &str) -> (Edges, Vec<String>) {
    inspect(&syn::parse_file(source).unwrap(), &[])
}

#[test]
fn relative_aliases_follow_their_declaring_scope() {
    let (edges, issues) = graph(
        r#"
        mod core { pub mod app { pub struct Token; } }
        mod bridge {
            pub use root::app::{self as service};
            use crate::core as root;
        }
        mod shared {
            use crate::bridge as b;
            use b::service as entry;
            fn forbidden(_: entry::Token) {}
            fn first() { use crate::bridge::service as local; let _ = local::Token; }
            fn second() { use std::io as local; let _ = local::ErrorKind::Other; }
        }
        "#,
    );
    assert_eq!(edges, Edges::from([("shared".into(), "core/app".into())]));
    for line in [9, 10, 11] {
        assert!(
            issues.iter().any(|issue| {
                issue.starts_with(&format!("forbidden fixture.rs:{line} shared -> core/app"))
            }),
            "{issues:?}"
        );
    }
    assert!(!issues.iter().any(|i| i.contains("fixture.rs:12 ")));
    let (_, cycles) = graph("mod shared { use second as first; use first as second; }");
    assert!(
        cycles.iter().any(|i| i.contains("unresolved alias")),
        "{cycles:?}"
    );
}

#[test]
fn local_globs_resolve_reexports_and_reject_ambiguity() {
    let (edges, issues) = graph(
        r#"
        mod shared { use crate::api::*; fn take(_: edge::Handle, _: Value) {} }
        mod api { pub use crate::bridge::*; }
        mod bridge {
            use crate::platforms::Hidden;
            pub use crate::core::app as edge;
            pub use edge::Handle as Value;
        }
        mod platforms { pub struct Hidden; }
        mod core { pub mod app { pub struct Handle; } }
        "#,
    );
    assert_eq!(edges, Edges::from([("shared".into(), "core/app".into())]));
    assert!(
        issues
            .iter()
            .any(|i| i.contains("forbidden") && i.ends_with("via edge::Handle")),
        "{issues:?}"
    );
    assert!(
        !issues.iter().any(|i| i.contains("unresolved")),
        "{issues:?}"
    );

    let (edges, issues) = graph(
        r#"
        mod shared { pub struct Value; }
        mod api { pub use crate::shared::*; }
        mod platforms { use crate::api::*; fn take(_: Value) {} }
        "#,
    );
    assert_eq!(edges, Edges::from([("platforms".into(), "shared".into())]));
    assert!(issues.is_empty(), "{issues:?}");

    let (_, issues) = graph(
        r#"
        mod left { pub struct Entry; }
        mod right { pub struct Entry; }
        mod shared { use crate::left::*; use crate::right::*; fn take(_: Entry) {} }
        "#,
    );
    assert!(
        issues
            .iter()
            .any(|i| i.contains("ambiguous glob") && i.contains("Entry")),
        "{issues:?}"
    );

    let (_, issues) = graph("mod shared { use crate::missing::*; use external::*; }");
    assert_eq!(
        issues
            .iter()
            .filter(|i| i.contains("unresolved glob"))
            .count(),
        2
    );
}

#[test]
fn uncertain_conditions_remain_visible() {
    let (edges, issues) = graph(
        r#"
        mod core { pub mod app { pub struct Token; } }
        mod shared {
            #[cfg_attr(custom, cfg(test))] use crate::core::app::Token;
            struct X { #[cfg(other)] value: u8 }
            impl X { #[cfg(experimental)] fn f() {} }
        }
        "#,
    );
    for line in [4, 5, 6] {
        assert!(
            issues
                .iter()
                .any(|i| i.contains(&format!("unresolved cfg fixture.rs:{line}"))),
            "{issues:?}"
        );
    }
    assert!(edges.contains(&("shared".into(), "core/app".into())));

    let (edges, issues) = graph(
        r#"
        mod core { pub mod app { pub struct Token; } }
        mod shared {
            #[cfg_attr(unix, cfg_attr(not(test), cfg(test)))]
            use crate::core::app::Token;
            #[cfg(all(test, unknown))]
            use crate::core::app as disabled;
            #[cfg_attr(windows, cfg(unknown))]
            fn enabled() {}
        }
        "#,
    );
    assert!(issues.is_empty(), "{issues:?}");
    assert!(edges.is_empty());
    let mut graph = crate::layers::Graph::default();
    let file = syn::parse_file(r#"#[cfg_attr(unix, path = "actual.rs")] mod backend;"#).unwrap();
    graph.add("", "fixture.rs", &file, &[]);
    assert_eq!(
        graph.children,
        vec![("backend".into(), Some("actual.rs".into()))]
    );
}

#[test]
fn missing_local_targets_never_look_external() {
    let (_, issues) = graph(
        r#"
        mod bridge { pub use crate::other as facade; }
        mod other {}
        mod shared { use crate::bridge::facade::Missing; use super::bridge::Absent; }
        "#,
    );
    for name in ["Missing", "Absent"] {
        assert!(
            issues
                .iter()
                .any(|i| i.contains("unresolved import") && i.contains(name)),
            "{issues:?}"
        );
    }
    let (_, issues) = graph("pub use first as second; pub use second as first;");
    assert!(
        issues.iter().any(|i| i.contains("unresolved alias")),
        "{issues:?}"
    );
    let (edges, issues) = graph(
        r#"
        mod bridge { pub use std::io as external; }
        mod shared { use crate::bridge::external::Error; use ::core::fmt; }
        mod core { pub mod app {} }
        "#,
    );
    assert!(edges.is_empty());
    assert!(issues.is_empty(), "{issues:?}");
    let (edges, issues) = graph(
        r#"
        mod core { pub mod app { pub struct Value; } }
        mod r#shared { use crate::r#core::app::Value; }
        "#,
    );
    assert!(edges.contains(&("shared".into(), "core/app".into())));
    assert!(issues.iter().any(|i| i.contains("forbidden")), "{issues:?}");
    let (edges, issues) = graph(
        r#"
        mod core { pub mod app { pub struct Value; } }
        mod shared { use crate as root; use root::core::app::Value; }
        "#,
    );
    assert!(
        edges.contains(&("shared".into(), "core/app".into())),
        "{issues:?}"
    );
}
