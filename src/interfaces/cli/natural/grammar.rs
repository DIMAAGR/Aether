//! Shared internal representation produced by the Natural CLI parser.

/// Result of translating a natural-language command into the canonical
/// traditional `argv` accepted by the existing CLI parsers and Core handlers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Translation {
    pub(crate) argv: Vec<String>,
    pub(crate) details: Vec<(&'static str, String)>,
    pub(crate) notes: Vec<String>,
}

impl Translation {
    pub(crate) fn new(argv: Vec<String>, details: Vec<(&'static str, String)>) -> Self {
        Self {
            argv,
            details,
            notes: Vec::new(),
        }
    }

    pub(crate) fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub(crate) fn equivalent_command(&self) -> String {
        let mut out = String::from("aether");
        for arg in &self.argv {
            out.push(' ');
            if arg.is_empty() || arg.chars().any(|c| c.is_whitespace() || c == '"') {
                out.push('"');
                for ch in arg.chars() {
                    if matches!(ch, '"' | '\\') {
                        out.push('\\');
                    }
                    out.push(ch);
                }
                out.push('"');
            } else {
                out.push_str(arg);
            }
        }
        out
    }
}

/// Returns `true` when `args` starts with a natural-only verb or contains a
/// natural clause form that the traditional flag parser does not accept.
pub(crate) fn is_natural(args: &[String]) -> bool {
    let Some(first) = args.first().map(String::as_str) else {
        return false;
    };
    if matches!(
        first,
        "show" | "allow" | "deny" | "set" | "enable" | "disable" | "remove" | "diagnose"
            | "check" | "verify" | "benchmark"
    ) {
        return true;
    }
    if first == "list" {
        let accepts_apps = match args.get(1).map(String::as_str) {
            Some("environments" | "accounts") => return true,
            Some("installed" | "env") => true,
            _ => false,
        };
        // Only the first clause can be "apps". Later prepositions still
        // select the natural parser for all list subjects.
        return args.iter().skip(2).enumerate().any(|(index, word)| {
            matches!(word.as_str(), "as" | "for" | "with")
                || (index == 0 && accepts_apps && word == "apps")
        });
    }
    if first == "reset" {
        if args.get(1).map(String::as_str) == Some("environment") {
            return true;
        }
        return args.iter().skip(2).any(|w| {
            matches!(w.as_str(), "for" | "with" | "permission" | "permissions")
        });
    }
    if matches!(
        first,
        "run" | "open" | "stop" | "install" | "uninstall" | "inspect" | "doctor" | "resolve"
            | "call" | "probe" | "activity" | "test"
    ) {
        // Traditional invocations only place target/values/flags after the verb;
        // once a natural preposition appears in clause position (index >= 2, or
        // index >= 1 for `test` when not starting with `-`), route to natural.
        if first == "test" {
            return args.iter().skip(1).any(|w| {
                matches!(w.as_str(), "for" | "with" | "only" | "without")
            });
        }
        return args.iter().skip(2).any(|w| {
            matches!(
                w.as_str(),
                "on" | "in" | "with" | "without" | "for" | "and" | "as" | "to" | "from"
                    | "using" | "only" | "repeat" | "repeated" | "times" | "before"
            )
        });
    }
    false
}
