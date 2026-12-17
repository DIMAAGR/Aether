//! Repository documentation as plain blocks any interface can draw.
use crate::board::normalize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub title: String,
    pub section: &'static str,
    pub path: PathBuf,
    /// Heading inside the file, used by decision records.
    pub anchor: Option<String>,
}

const DECISIONS: &str = "docs/decisions/decisoes.md";
const SECTIONS: [(&str, &str); 8] = [
    ("Architecture", "docs/architecture"),
    ("Foundation", "docs/foundation"),
    ("Engineering", "docs/engineering"),
    ("Compatibility", "docs/compatibility"),
    ("Roadmap", "docs/roadmap"),
    ("Research", "docs/research"),
    ("Evidence", "tasks/evidencias"),
    ("Evidence", "tests/differential"),
];

fn title(path: &Path) -> Option<String> {
    use std::io::BufRead;
    let f = std::io::BufReader::new(fs::File::open(path).ok()?);
    f.lines()
        .take(40)
        .map_while(Result::ok)
        .find_map(|l| l.strip_prefix("# ").map(crate::board::plain))
}

fn folder(section: &'static str, dir: &str, out: &mut Vec<Document>) {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|e| {
            let p = e.path();
            if p.is_dir() {
                vec![p.join("README.md")]
            } else {
                vec![p]
            }
        })
        .filter(|p| p.extension().is_some_and(|e| e == "md") && p != Path::new(DECISIONS))
        .collect();
    paths.sort();
    out.extend(paths.into_iter().filter_map(|path| {
        Some(Document {
            title: title(&path)?,
            section,
            path,
            anchor: None,
        })
    }));
}

pub fn index() -> Vec<Document> {
    let mut all = Vec::new();
    for (name, path) in [
        ("Overview", "README.md"),
        ("Contributing", "CONTRIBUTING.md"),
        ("Engineering rules", "AGENTS.md"),
        ("Source layout", "RULES.md"),
    ] {
        if Path::new(path).is_file() {
            all.push(Document {
                title: name.into(),
                section: "Getting started",
                path: path.into(),
                anchor: None,
            });
        }
    }
    folder(SECTIONS[0].0, SECTIONS[0].1, &mut all);
    let decisions = fs::read_to_string(DECISIONS).unwrap_or_default();
    all.extend(
        decisions
            .lines()
            .filter_map(|l| l.strip_prefix("## ADR "))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|h| Document {
                title: format!("ADR {}", h.replace(" — ", " · ")),
                section: "Decisions",
                path: DECISIONS.into(),
                anchor: Some(format!("ADR {h}")),
            }),
    );
    for (section, dir) in &SECTIONS[1..] {
        folder(section, dir, &mut all);
    }
    all
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Plain,
    Strong,
    Code,
    Link(String),
}
pub type Inline = Vec<(String, Mark)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Text(Inline),
    /// Depth, marker and content.
    Item(usize, String, Inline),
    Quote(Inline),
    Code(String),
    Table(Vec<Vec<Inline>>),
    Image(String, PathBuf),
    Rule,
}

pub fn inline(text: &str) -> Inline {
    let mut out: Inline = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    fn flush(plain: &mut String, out: &mut Inline) {
        if !plain.is_empty() {
            out.push((std::mem::take(plain), Mark::Plain));
        }
    }
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("**")
            && let Some((body, after)) = r.split_once("**")
            && !body.is_empty()
        {
            flush(&mut plain, &mut out);
            // A link can be emphasised as a whole.
            for (t, m) in inline(body) {
                out.push((t, if m == Mark::Plain { Mark::Strong } else { m }));
            }
            rest = after;
        } else if let Some(r) = rest.strip_prefix('`')
            && let Some((body, after)) = r.split_once('`')
            && !body.is_empty()
        {
            flush(&mut plain, &mut out);
            out.push((body.into(), Mark::Code));
            rest = after;
        } else if let Some(r) = rest.strip_prefix('[')
            && let Some((label, r)) = r.split_once("](")
            && !label.contains('\n')
            && let Some((target, after)) = r.split_once(')')
        {
            flush(&mut plain, &mut out);
            out.push((label.replace(['`', '*'], ""), Mark::Link(target.into())));
            rest = after;
        } else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    flush(&mut plain, &mut out);
    out
}

fn cells(line: &str) -> Vec<Inline> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| inline(c.trim()))
        .collect()
}

pub fn parse(text: &str, base: &Path) -> Vec<Block> {
    let mut out = Vec::new();
    let mut para = String::new();
    let mut lines = text.lines().peekable();
    fn close(para: &mut String, out: &mut Vec<Block>) {
        if !para.trim().is_empty() {
            out.push(Block::Text(inline(para.trim())));
        }
        para.clear();
    }
    while let Some(raw) = lines.next() {
        let l = raw.trim_start();
        let indent = raw.len() - l.len();
        if l.starts_with("<!--") || (l.starts_with('<') && !l.starts_with("<http")) {
            close(&mut para, &mut out);
            continue;
        }
        if l.starts_with("```") {
            close(&mut para, &mut out);
            let mut code = Vec::new();
            for c in lines.by_ref() {
                if c.trim_start().starts_with("```") {
                    break;
                }
                code.push(c);
            }
            out.push(Block::Code(code.join("\n")));
        } else if l.is_empty() {
            close(&mut para, &mut out);
        } else if l.starts_with('#') && l.trim_start_matches('#').starts_with(' ') {
            close(&mut para, &mut out);
            let level = l.bytes().take_while(|b| *b == b'#').count() as u8;
            let name = inline(l.trim_start_matches('#').trim());
            out.push(Block::Heading(
                level,
                name.into_iter().map(|(t, _)| t).collect(),
            ));
        } else if l.starts_with('|') {
            close(&mut para, &mut out);
            let mut rows = vec![cells(l)];
            while let Some(next) = lines.peek().filter(|n| n.trim_start().starts_with('|')) {
                if !next.chars().all(|c| "|-: ".contains(c)) {
                    rows.push(cells(next));
                }
                lines.next();
            }
            out.push(Block::Table(rows));
        } else if l == "---" || l == "***" {
            close(&mut para, &mut out);
            out.push(Block::Rule);
        } else if let Some(q) = l.strip_prefix("> ") {
            close(&mut para, &mut out);
            out.push(Block::Quote(inline(q)));
        } else if let Some((alt, target)) = l
            .strip_prefix("![")
            .and_then(|r| r.split_once("]("))
            .and_then(|(a, r)| Some((a, r.split_once(')')?.0)))
        {
            close(&mut para, &mut out);
            let dir = base.parent().unwrap_or(Path::new(""));
            out.push(Block::Image(alt.into(), normalize(&dir.join(target))));
        } else if let Some((marker, body)) = item(l) {
            close(&mut para, &mut out);
            let mut body = body.to_string();
            while let Some(next) = lines.peek().filter(|n| {
                n.starts_with("  ")
                    && item(n.trim_start()).is_none()
                    && !n.trim().starts_with("```")
            }) {
                body = format!("{body} {}", next.trim());
                lines.next();
            }
            out.push(Block::Item((indent / 2).min(4), marker, inline(&body)));
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(l);
        }
    }
    close(&mut para, &mut out);
    out
}

fn item(l: &str) -> Option<(String, &str)> {
    for (prefix, mark) in [
        ("- [x] ", "✓"),
        ("- [X] ", "✓"),
        ("- [ ] ", "○"),
        ("- ", "•"),
        ("* ", "•"),
    ] {
        if let Some(r) = l.strip_prefix(prefix) {
            return Some((mark.into(), r));
        }
    }
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    (1..4)
        .contains(&digits)
        .then(|| l[digits..].strip_prefix(". "))
        .flatten()
        .map(|r| (format!("{}.", &l[..digits]), r))
}

/// Opens only files inside the workspace.
pub fn open(doc: &Document) -> Vec<Block> {
    let path = normalize(&doc.path);
    let allowed = path.extension().is_some_and(|e| e == "md")
        && path.canonicalize().is_ok_and(|p| {
            std::env::current_dir().is_ok_and(|cwd| p.starts_with(cwd)) && p.is_file()
        });
    if !allowed {
        return vec![];
    }
    let text = fs::read_to_string(&path).unwrap_or_default();
    let text = match &doc.anchor {
        Some(a) => section(&text, a),
        None => text,
    };
    parse(&text, &path)
}

fn section(text: &str, heading: &str) -> String {
    let mut lines = text
        .lines()
        .skip_while(|l| l.strip_prefix("## ") != Some(heading));
    let mut out: Vec<&str> = lines.next().into_iter().collect();
    out.extend(lines.take_while(|l| !l.starts_with("## ")));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_cover_the_repository_subset() {
        let text = "# T `a`\n\numa **forte** e [link](x.md)\ncontinua\n\n- [x] ok\n- [ ] não\n  resto\n1. um\n\n```sh\na\n\nb\n```\n| A | B |\n|---|---|\n| 1 | `2` |\n";
        let b = parse(text, Path::new("docs/a.md"));
        assert_eq!(b[0], Block::Heading(1, "T a".into()));
        assert_eq!(
            b[1],
            Block::Text(vec![
                ("uma ".into(), Mark::Plain),
                ("forte".into(), Mark::Strong),
                (" e ".into(), Mark::Plain),
                ("link".into(), Mark::Link("x.md".into())),
                (" continua".into(), Mark::Plain),
            ])
        );
        assert!(matches!(&b[3], Block::Item(0, m, t) if m == "○" && t[0].0 == "não resto"));
        assert_eq!(b[5], Block::Code("a\n\nb".into()));
        assert!(matches!(&b[6], Block::Table(r) if r.len() == 2 && r[1][1][0].1 == Mark::Code));
    }
    #[test]
    fn unfinished_marks_stay_text() {
        assert_eq!(inline("a ** b [c"), [("a ** b [c".into(), Mark::Plain)]);
    }
    #[test]
    fn one_decision_is_isolated() {
        assert_eq!(
            section("## ADR 1\nx\n## ADR 2\ny\n", "ADR 1"),
            "## ADR 1\nx"
        );
        let outside = Document {
            title: String::new(),
            section: "",
            path: "/etc/hosts.md".into(),
            anchor: None,
        };
        assert!(open(&outside).is_empty());
    }
}
