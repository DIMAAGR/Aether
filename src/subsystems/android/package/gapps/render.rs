//! The inventory as text and as JSON. Both come from the same values.

use super::{Component, Group, Inventory, Kind, Properties};
use crate::shared::codecs::json::quoted;
use std::fmt::Write;

const GROUPS: [Group; 4] = [
    Group::Candidate,
    Group::NeedsOriginal,
    Group::SystemConfiguration,
    Group::Unsupported,
];

impl Group {
    pub fn id(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::NeedsOriginal => "needs-original",
            Self::SystemConfiguration => "system-configuration",
            Self::Unsupported => "unsupported",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Candidate => "Instalável, se a assinatura for válida",
            Self::NeedsOriginal => "Precisa do APK original",
            Self::SystemConfiguration => "Configuração de sistema, ignorada",
            Self::Unsupported => "Sem suporte",
        }
    }
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Self::App { .. } => "app",
            Self::Overlay => "overlay",
            Self::JavaLibrary => "java-library",
            Self::NativeLibrary => "native-library",
            Self::Configuration => "configuration",
            Self::Speech => "speech",
            Self::Other => "other",
        }
    }
}

fn list<T>(items: impl IntoIterator<Item = T>, one: impl Fn(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(one).collect();
    format!("[{}]", items.join(","))
}

fn properties(p: &Properties) -> String {
    format!(
        "{{\"name\":\"Open GApps\",\"arch\":{},\"sdk\":{},\"platform\":{},\"variant\":{},\"version\":{}}}",
        quoted(&p.arch),
        p.sdk,
        quoted(&p.platform),
        quoted(&p.variant),
        quoted(&p.version)
    )
}

fn component(c: &Component) -> String {
    format!(
        "{{\"name\":{},\"group\":{},\"compressed\":{}}}",
        quoted(&c.name),
        quoted(&c.group),
        c.compressed
    )
}

/// Bytes in a unit a person reads.
fn amount(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.2} GB", bytes as f64 / 1e9),
    }
    .replace('.', ",")
}

impl Inventory {
    pub fn to_json(&self) -> String {
        let items = list(&self.items, |item| {
            let signed = match item.kind {
                Kind::App { signed } => format!(",\"signingBlock\":{signed}"),
                _ => String::new(),
            };
            format!(
                "{{\"component\":{},\"path\":{},\"size\":{},\"sha256\":{},\"kind\":{}{signed},\"group\":{},\"reason\":{}}}",
                quoted(&item.component),
                quoted(&item.path),
                item.size,
                quoted(&item.sha256),
                quoted(item.kind.id()),
                quoted(item.kind.group().id()),
                quoted(item.kind.reason())
            )
        });
        let alternatives = list(self.alternatives(), |(place, items)| {
            let items = list(items, |i| quoted(&format!("{}/{}", i.component, i.path)));
            format!("{{\"place\":{},\"items\":{items}}}", quoted(place))
        });
        format!(
            "{{\"format\":1,\"distribution\":{},\"sha256\":{},\"size\":{},\"opened\":{},\"components\":{},\"items\":{items},\"alternatives\":{alternatives},\"outside\":{}}}",
            properties(&self.properties),
            quoted(&self.sha256),
            self.size,
            self.opened(),
            list(&self.components, component),
            list(&self.outside, |name| quoted(name)),
        )
    }

    pub fn to_text(&self) -> String {
        let p = &self.properties;
        let mut out = format!(
            "Open GApps {} · Android {} (API {}) · {} · {}\nSHA-256 {}\n{} componentes, {} arquivos, {} no ZIP e {} abertos\n",
            p.variant,
            p.platform,
            p.sdk,
            p.arch,
            p.version,
            self.sha256,
            self.components.len(),
            self.items.len(),
            amount(self.size),
            amount(self.opened())
        );
        for group in GROUPS {
            let mut items: Vec<_> = (self.items.iter())
                .filter(|item| item.kind.group() == group)
                .collect();
            if items.is_empty() {
                continue;
            }
            let _ = write!(out, "\n{}: {}\n", group.title(), items.len());
            items.sort_by_key(|item| item.kind.reason());
            let mut last = "";
            for item in items {
                if last != item.kind.reason() {
                    last = item.kind.reason();
                    let _ = writeln!(out, "  {last}");
                }
                let _ = writeln!(
                    out,
                    "    {}/{} ({})",
                    item.component,
                    item.path,
                    amount(item.size)
                );
            }
        }
        let alternatives = self.alternatives();
        if !alternatives.is_empty() {
            let _ = write!(
                out,
                "\nCom mais de uma versão no pacote: {}. Só uma de cada pode ser usada.\n",
                alternatives.len()
            );
            for (place, items) in alternatives {
                let _ = writeln!(out, "    {place}: {}", items.len());
            }
        }
        let _ = write!(
            out,
            "\nFora dos componentes, nunca executados: {}\n",
            self.outside.len()
        );
        out
    }
}
