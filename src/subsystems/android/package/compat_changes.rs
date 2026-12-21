//! CompatConfig's two sorted projections for a release build without
//! per-package overrides. Input is the authenticated, active profile only.
use super::{Token, invalid, tokens};
use crate::android::package::DEVICE_SDK;
use std::{collections::BTreeMap, io};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CompatChanges {
    pub(crate) disabled: Vec<i64>,
    pub(crate) loggable: Vec<i64>,
}

impl CompatChanges {
    pub(crate) fn for_target<'a>(
        target: i32,
        documents: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<Self> {
        if target <= 0 {
            return Err(invalid("invalid target SDK"));
        }
        let mut changes = BTreeMap::new();
        for text in documents {
            let xml = tokens(text)?;
            let children = match &xml[..] {
                [
                    Token::Start {
                        name,
                        attributes,
                        empty: true,
                    },
                ] if name == "config" && attributes.is_empty() => continue,
                [
                    Token::Start {
                        name,
                        attributes,
                        empty: false,
                    },
                    children @ ..,
                    Token::End(end),
                ] if name == "config" && attributes.is_empty() && end == name => children,
                _ => return Err(invalid("expected compat config")),
            };
            for child in children {
                let Token::Start {
                    name,
                    attributes,
                    empty: true,
                } = child
                else {
                    return Err(invalid("unexpected compat XML content"));
                };
                if name != "compat-change" {
                    return Err(invalid("unexpected compat element"));
                }
                let mut id = None;
                let mut since = None;
                let mut disabled = false;
                for (key, value) in attributes {
                    match key.as_str() {
                        "id" => id = value.parse::<i64>().ok().filter(|v| *v > 0),
                        "disabled" => {
                            disabled = value
                                .parse()
                                .map_err(|_| invalid("invalid disabled attribute"))?
                        }
                        "enableSinceTargetSdk" | "enableAfterTargetSdk" if since.is_none() => {
                            let gate = value
                                .parse::<i32>()
                                .ok()
                                .filter(|v| *v > 0)
                                .and_then(|v| {
                                    v.checked_add(i32::from(key == "enableAfterTargetSdk"))
                                })
                                .ok_or_else(|| invalid("invalid SDK gate"))?;
                            since = Some(gate);
                        }
                        "description" | "name" | "loggingOnly" | "overridable" => (),
                        _ => return Err(invalid("unsupported compat attribute")),
                    }
                }
                let id = id.ok_or_else(|| invalid("missing or invalid change id"))?;
                if changes.insert(id, (disabled, since)).is_some() {
                    return Err(invalid("duplicate change id"));
                }
            }
        }
        if changes.is_empty() {
            return Err(invalid("missing compat changes"));
        }
        let mut result = Self::default();
        for (id, (disabled, since)) in changes {
            if disabled || since.is_some_and(|sdk| sdk > target.min(DEVICE_SDK)) {
                result.disabled.push(id);
            } else if since == Some(target) || since == Some(10000) {
                result.loggable.push(id);
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_precedes_target_gates_and_logging_uses_the_app_target() {
        let xml = r#"<config><compat-change id="9" enableAfterTargetSdk="34"/>
        <compat-change id="5" enableSinceTargetSdk="36"/>
        <compat-change id="2" enableSinceTargetSdk="35" disabled="true"/>
        <compat-change id="1" enableSinceTargetSdk="35"/>
        <compat-change id="3" loggingOnly="true"/></config>"#;
        let changes = |sdk| CompatChanges::for_target(sdk, ["<config/>", xml]).unwrap();
        assert_eq!(changes(34).disabled, [1, 2, 5, 9]);
        assert_eq!(changes(35).disabled, [2, 5]);
        assert_eq!(changes(35).loggable, [1, 9]);
        assert_eq!(changes(36).disabled, [2, 5]);
        assert!(changes(36).loggable.is_empty());
    }

    #[test]
    fn invalid_profiles_do_not_produce_partial_lists() {
        let valid = r#"<config><compat-change id="1"/></config>"#;
        for text in [
            valid,
            "<config>",
            "<config><other/></config>",
            r#"<config><compat-change id="0"/></config>"#,
            r#"<config><compat-change id="2" enableAfterTargetSdk="34" enableSinceTargetSdk="35"/></config>"#,
            r#"<config><compat-change id="2" disabled="maybe"/></config>"#,
        ] {
            assert!(CompatChanges::for_target(35, [valid, text]).is_err());
        }
    }
}
