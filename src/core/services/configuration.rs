//! Pure decoding for already authenticated configuration bytes. Adapters
//! decide whether absence is allowed and retain ownership of file errors.

#[cfg(feature = "keystore")]
pub(in crate::core) mod activity;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::core) enum PreferenceError {
    TooLong { limit: usize, actual: usize },
    Encoding(std::str::Utf8Error),
    InvalidValue,
}

/// Only a missing preference gets the fallback. Each consumer supplies its
/// own grammar because shape is exact while zoom and engine allow whitespace.
pub(in crate::core) fn preference<T>(
    bytes: Option<&[u8]>,
    limit: usize,
    fallback: T,
    parse: impl FnOnce(&str) -> Option<T>,
) -> Result<T, PreferenceError> {
    let Some(bytes) = bytes else {
        return Ok(fallback);
    };
    if bytes.len() > limit {
        return Err(PreferenceError::TooLong {
            limit,
            actual: bytes.len(),
        });
    }
    let raw = std::str::from_utf8(bytes).map_err(PreferenceError::Encoding)?;
    parse(raw).ok_or(PreferenceError::InvalidValue)
}

#[cfg(feature = "keystore")]
pub use declaration::Declaration;

#[cfg(feature = "keystore")]
mod declaration {
    use crate::shared::codecs::json::Json;

    /// What the person wrote in `policy.json`. Absent, nothing is declared.
    #[derive(Debug, Default, PartialEq, Eq)]
    pub struct Declaration {
        #[cfg(not(test))]
        disposable: bool,
        // The original adapter unit test inspects this bit directly.
        // Production callers must also supply the signer to automation().
        #[cfg(test)]
        pub(in crate::core) disposable: bool,
        environments: Vec<String>,
        signers: Vec<String>,
        tools: Vec<(String, Vec<String>)>,
    }

    impl Declaration {
        pub(in crate::core) const LIMIT: usize =
            crate::core::contracts::bytes::kibibytes(16) as usize;

        /// `{"schema":"1.0","automation":{"disposable":true,"environments":["ci"],
        /// "signers":["<sha256>"]},"tools":{"dev":["<sha256>"]}}`. Every other
        /// name is an error, so a typing mistake never widens or hides a grant.
        pub(in crate::core) fn parse(bytes: &[u8]) -> Option<Self> {
            if bytes.len() > Self::LIMIT {
                return None;
            }
            let Json::Object(fields) = Json::parse(bytes)? else {
                return None;
            };
            let mut found = Self::default();
            let mut schema = false;
            for (name, value) in fields {
                match (name.as_str(), value) {
                    ("schema", value) => schema = value.text() == Some("1.0"),
                    ("automation", Json::Object(fields)) => {
                        for (name, value) in fields {
                            match (name.as_str(), value) {
                                ("disposable", Json::Bool(value)) => found.disposable = value,
                                ("environments", value) => {
                                    found.environments = texts(value, |_| true)?
                                }
                                ("signers", value) => found.signers = digests(value)?,
                                _ => return None,
                            }
                        }
                    }
                    ("tools", Json::Object(fields)) => {
                        for (name, value) in fields {
                            found.tools.push((name, digests(value)?));
                        }
                    }
                    _ => return None,
                }
            }
            schema.then_some(found)
        }

        /// `environment` is None for a disposable one.
        pub(crate) fn automation(&self, environment: Option<&str>, signer: &str) -> bool {
            let place = match environment {
                Some(name) => self.environments.iter().any(|known| known == name),
                None => self.disposable,
            };
            place && self.signers.iter().any(|known| known == signer)
        }

        /// The transport that authenticates a tool asks here (AET-084).
        pub fn tool(&self, environment: &str, key: &str) -> bool {
            self.tools
                .iter()
                .any(|(name, keys)| name == environment && keys.iter().any(|known| known == key))
        }
    }

    // Consume and validate in the same pass. Signers and tool keys can
    // stop at the first malformed digest. Environment names stay literal.
    fn texts(value: Json, valid: impl Fn(&str) -> bool) -> Option<Vec<String>> {
        let Json::Array(items) = value else {
            return None;
        };
        items
            .into_iter()
            .map(|item| match item {
                Json::String(text) if valid(&text) => Some(text),
                _ => None,
            })
            .collect()
    }

    fn digests(value: Json) -> Option<Vec<String>> {
        texts(value, crate::core::foundation::identity::hex)
    }
}
