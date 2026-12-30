//! Strict JSON (RFC 8259) for the small documents Aether writes and reads.
//! Duplicate names are refused: two readers must never see two values.

const DEPTH: usize = 16;
const INLINE_NAMES: usize = 16;

/// The reader rejects duplicates inline through INLINE_NAMES. For a wider
/// object, compare decoded names in a temporary index. Sorting references
/// preserves encounter order for both the manifest and policy consumers.
fn distinct(fields: &[(String, Json)]) -> bool {
    if fields.len() <= INLINE_NAMES {
        return true;
    }
    let mut names: Vec<_> = fields.iter().map(|(name, _)| name.as_str()).collect();
    names.sort_unstable();
    names.windows(2).all(|pair| pair[0] != pair[1])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    /// The literal, still text. Its owner decides the range it accepts.
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn parse(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let mut reader = Reader { text, at: 0 };
        let value = reader.value(0)?;
        reader.space();
        (reader.at == text.len()).then_some(value)
    }

    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn take(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.at += 1)
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > DEPTH {
            return None;
        }
        self.space();
        match self.peek()? {
            b'"' => self.string().map(Json::String),
            b'[' => {
                let mut items = Vec::new();
                self.list(b'[', b']', |reader| {
                    items.push(reader.value(depth + 1)?);
                    Some(())
                })?;
                Some(Json::Array(items))
            }
            b'{' => {
                let mut fields: Vec<(String, Json)> = Vec::new();
                self.list(b'{', b'}', |reader| {
                    reader.space();
                    let name = reader.string()?;
                    reader.space();
                    reader.take(b':')?;
                    let value = reader.value(depth + 1)?;
                    if fields.len() < INLINE_NAMES && fields.iter().any(|(known, _)| *known == name)
                    {
                        return None;
                    }
                    fields.push((name, value));
                    Some(())
                })?;
                distinct(&fields).then_some(Json::Object(fields))
            }
            b'-' | b'0'..=b'9' => self.number(),
            _ => {
                for (word, value) in [
                    ("null", Json::Null),
                    ("true", Json::Bool(true)),
                    ("false", Json::Bool(false)),
                ] {
                    if self.text[self.at..].starts_with(word) {
                        self.at += word.len();
                        return Some(value);
                    }
                }
                None
            }
        }
    }

    fn list(
        &mut self,
        open: u8,
        close: u8,
        mut item: impl FnMut(&mut Self) -> Option<()>,
    ) -> Option<()> {
        self.take(open)?;
        self.space();
        if self.take(close).is_some() {
            return Some(());
        }
        loop {
            item(self)?;
            self.space();
            if self.take(close).is_some() {
                return Some(());
            }
            self.take(b',')?;
        }
    }

    fn digits(&mut self) -> Option<usize> {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        (self.at > start).then_some(self.at - start)
    }

    fn number(&mut self) -> Option<Json> {
        let start = self.at;
        let _ = self.take(b'-');
        let zero = self.peek()? == b'0';
        if self.digits()? > 1 && zero {
            return None;
        }
        if self.take(b'.').is_some() {
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        Some(Json::Number(self.text[start..self.at].to_owned()))
    }

    fn string(&mut self) -> Option<String> {
        self.take(b'"')?;
        let mut out = String::new();
        loop {
            // All delimiters are ASCII, so neither cut can split a UTF-8
            // scalar. Copy a literal run once, even for long manifest paths.
            let rest = &self.text[self.at..];
            let end = rest
                .bytes()
                .position(|b| matches!(b, b'"' | b'\\' | 0..=0x1f))?;
            out.push_str(&rest[..end]);
            self.at += end + 1;
            match rest.as_bytes()[end] {
                b'"' => return Some(out),
                b'\\' => {
                    let escape = self.peek()?;
                    self.at += 1;
                    out.push(match escape {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => self.unicode()?,
                        _ => return None,
                    });
                }
                _ => return None,
            }
        }
    }

    fn unit(&mut self) -> Option<u32> {
        // Decode exactly four hex digits. A general integer parser can also
        // accept a leading plus sign, which is not a JSON escape.
        let digits = self.text.as_bytes().get(self.at..self.at + 4)?;
        let mut value = 0;
        for &digit in digits {
            value = (value << 4) | char::from(digit).to_digit(16)?;
        }
        self.at += 4;
        Some(value)
    }

    fn unicode(&mut self) -> Option<char> {
        let first = self.unit()?;
        if !(0xd800..0xdc00).contains(&first) {
            return char::from_u32(first);
        }
        self.take(b'\\')?;
        self.take(b'u')?;
        let second = self.unit()?;
        if !(0xdc00..0xe000).contains(&second) {
            return None;
        }
        char::from_u32(0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00))
    }
}

/// Stream a manifest field or an inventory array into its parent.
/// Alternatives can be one-shot iterators. Separators depend only on
/// position, so no lookahead, collection or per-array buffer is needed.
/// The caller writes exactly one complete JSON value for each item.
#[cfg(feature = "keystore")]
pub(crate) fn write_array<T>(
    out: &mut String,
    items: impl IntoIterator<Item = T>,
    one: impl Fn(&mut String, T),
) {
    out.push('[');
    for (index, item) in items.into_iter().enumerate() {
        if index != 0 {
            out.push(',');
        }
        one(out, item);
    }
    out.push(']');
}

/// One JSON string literal for installation records and CLI output.
/// All ASCII controls use lowercase four-digit escapes, even newlines.
#[cfg(any(test, feature = "keystore"))]
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    write_quoted(&mut out, text);
    out
}

#[cfg(any(test, feature = "keystore"))]
pub(crate) fn write_quoted(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\u{1f}' => {
                use std::fmt::Write;
                write!(out, "\\u{:04x}", c as u32).expect("writing to a String cannot fail");
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_escapes_and_nesting_are_read_exactly() {
        let source =
            br#" {"a":[1,-0.5e+3,true,false,null],"b":{"c":"\u00e9\ud83d\ude00\n\/"},"d":[]} "#;
        let Some(Json::Object(fields)) = Json::parse(source) else {
            panic!("object")
        };
        assert_eq!(fields.len(), 3);
        assert_eq!(
            fields[0].1,
            Json::Array(vec![
                Json::Number("1".into()),
                Json::Number("-0.5e+3".into()),
                Json::Bool(true),
                Json::Bool(false),
                Json::Null
            ])
        );
        assert_eq!(
            fields[1].1,
            Json::Object(vec![("c".into(), Json::String("é😀\n/".into()))])
        );
        let text = "a\"b\\c\n\u{1}é";
        assert_eq!(
            Json::parse(quoted(text).as_bytes()).unwrap().text(),
            Some(text)
        );
    }

    #[test]
    fn malformed_ambiguous_and_deep_documents_are_refused() {
        for bad in [
            "",
            "{",
            "{}x",
            "{\"a\":1,}",
            "[1,]",
            "{\"a\":1,\"a\":2}",
            "{a:1}",
            "01",
            "1.",
            "-",
            "+1",
            "nul",
            "\"\\x\"",
            "\"\\ud800\"",
            "\"\\ud800\\u0041\"",
            "\"\\u+123\"",
            "\"a\nb\"",
            "\"",
            "\"\\u12é\"",
        ] {
            assert_eq!(Json::parse(bad.as_bytes()), None, "{bad}");
        }
        assert_eq!(Json::parse(b"\"\xff\""), None);
        let nested = |n: usize| [vec![b'['; n], vec![b']'; n]].concat();
        assert!(Json::parse(&nested(DEPTH)).is_some());
        assert!(Json::parse(&nested(100_000)).is_none());
    }
}
