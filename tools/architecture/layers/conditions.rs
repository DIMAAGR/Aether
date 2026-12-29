//! Decide file selection and dependency collection with the same target profile.
use super::Collector;
use syn::{Attribute, Meta, spanned::Spanned};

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
                .collect::<Vec<_>>();
            match key.as_str() {
                "all" if states.contains(&Some(false)) => Some(false),
                "any" if states.contains(&Some(true)) => Some(true),
                "all" | "any" if states.contains(&None) => None,
                "all" => Some(true),
                "any" => Some(false),
                "not" if states.len() == 1 => states[0].map(|v| !v),
                _ => None,
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Selection {
    disabled: bool,
    pub(super) path: Option<String>,
}

impl Selection {
    fn apply(&mut self, meta: &Meta, features: &[&str]) -> Option<()> {
        if meta.path().is_ident("cfg") {
            let predicate = meta.require_list().ok()?.parse_args::<Meta>().ok()?;
            self.disabled |= !condition(&predicate, features)?;
        } else if meta.path().is_ident("cfg_attr") {
            let args = meta
                .require_list()
                .ok()?
                .parse_args_with(
                    syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated,
                )
                .ok()?;
            let mut args = args.iter();
            if condition(args.next()?, features)? {
                for attr in args {
                    self.apply(attr, features)?;
                }
            }
        } else if meta.path().is_ident("path") {
            let syn::Expr::Lit(expr) = &meta.require_name_value().ok()?.value else {
                return None;
            };
            let syn::Lit::Str(value) = &expr.lit else {
                return None;
            };
            if self.path.replace(value.value()).is_some() {
                return None;
            }
        }
        Some(())
    }
}

/// Preserve the same precedence for an inactive branch with an unsupported cfg.
pub(crate) fn site_selection(
    attrs: &[Attribute],
    features: &[&str],
) -> Option<(bool, Option<String>)> {
    let mut selection = Selection::default();
    let mut known = true;
    for attr in attrs {
        known &= selection.apply(&attr.meta, features).is_some();
    }
    (known || selection.disabled).then_some((!selection.disabled, selection.path))
}

impl Collector<'_> {
    pub(super) fn selected(&mut self, attrs: &[Attribute]) -> Selection {
        let mut selection = Selection::default();
        let mut uncertain = Vec::new();
        for attr in attrs {
            if selection.apply(&attr.meta, self.features).is_none() {
                uncertain.push(attr.span().start().line);
            }
        }
        // An unconditionally disabled item contributes no dependency. Otherwise
        // scan the possible branch and make incomplete coverage fail the gate.
        if !selection.disabled {
            for line in uncertain {
                self.graph
                    .gaps
                    .insert(format!("unresolved cfg {}:{line}", self.file));
            }
        }
        selection
    }

    pub(super) fn enabled(&mut self, attrs: &[Attribute]) -> bool {
        !self.selected(attrs).disabled
    }
}
