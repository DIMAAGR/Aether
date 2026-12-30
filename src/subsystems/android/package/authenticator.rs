//! The authenticators that installed apps declare, as
//! `AccountAuthenticatorCache.parseServiceAttributes` of Android 15 r1 reads
//! them: a service that answers the action, and the XML that its metadata of
//! the same name points to.

use crate::core::constants::android::apk::RESOURCES_ENTRY;
use crate::core::constants::units::KIB;

use super::{
    DEVICE_SDK, Manifest, app_info,
    axml::{self, Event, Value},
    locale_config,
    manifest::{AndroidAttr, find},
    resource_table,
};
use std::io::{self, ErrorKind::InvalidData};

pub(crate) const ACTION: &str = "android.accounts.AccountAuthenticator";
const ROOT: &str = "account-authenticator";

const MAX_XML: u64 = 64 * KIB;

const fn attr(name: &'static str, id: u32) -> AndroidAttr {
    AndroidAttr { name, id }
}
const LABEL: AndroidAttr = attr("label", 0x0101_0001);
const ICON: AndroidAttr = attr("icon", 0x0101_0002);
const ACCOUNT_TYPE: AndroidAttr = attr("accountType", 0x0101_028f);
const SMALL_ICON: AndroidAttr = attr("smallIcon", 0x0101_029e);
const PREFERENCES: AndroidAttr = attr("accountPreferences", 0x0101_029f);
const CUSTOM_TOKENS: AndroidAttr = attr("customTokens", 0x0101_033b);

/// `AuthenticatorDescription`, and the service that answers for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Authenticator {
    pub(crate) account_type: String,
    pub(crate) package: String,
    pub(crate) class: String,
    pub(crate) label: i32,
    pub(crate) icon: i32,
    pub(crate) small_icon: i32,
    pub(crate) preferences: i32,
    /// The authenticator keeps the tokens and asks the user by itself.
    pub(crate) custom_tokens: bool,
}

/// One of them, as an app of this session stands to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Registered {
    pub(crate) authenticator: Authenticator,
    /// This app is the authenticator, or the same certificate signed both.
    pub(crate) managed: bool,
    /// This app may know that the package is installed.
    pub(crate) visible: bool,
}

/// `read` gives an entry of the APK of this manifest.
pub(crate) fn declared(
    manifest: &Manifest,
    read: &mut dyn FnMut(&str, u64) -> io::Result<Option<Vec<u8>>>,
) -> io::Result<Vec<Authenticator>> {
    let services = app_info::described_services(manifest, ACTION)?;
    if services.is_empty() {
        return Ok(Vec::new());
    }
    let table = read(RESOURCES_ENTRY, super::MAX_ENTRY_SIZE)?.ok_or(InvalidData)?;
    let mut found = Vec::new();
    for (class, resource) in services {
        let path = locale_config::xml_path(&table, resource)?;
        let xml = read(&path, MAX_XML)?.ok_or(InvalidData)?;
        let events = axml::parse(&xml).map_err(|_| InvalidData)?;
        if let Some(mut one) = parse(&events, &table)? {
            one.package.clone_from(&manifest.package);
            one.class = class;
            found.push(one);
        }
    }
    Ok(found)
}

/// `None` for one that names no type, which Android leaves out.
fn parse(events: &[Event], table: &[u8]) -> io::Result<Option<Authenticator>> {
    let Some(Event::Start { name, attributes }) = events.first() else {
        return Err(InvalidData.into());
    };
    if name != ROOT {
        return Err(InvalidData.into());
    }
    let resource = |attr| match find(attributes, attr) {
        Some(Value::Reference(id)) => *id as i32,
        _ => 0,
    };
    let account_type = match find(attributes, ACCOUNT_TYPE) {
        Some(Value::Str(text)) => text.clone(),
        Some(Value::Reference(id)) => text(table, *id)?,
        _ => return Ok(None),
    };
    Ok((!account_type.is_empty()).then(|| Authenticator {
        account_type,
        label: resource(LABEL),
        icon: resource(ICON),
        small_icon: resource(SMALL_ICON),
        preferences: resource(PREFERENCES),
        custom_tokens: matches!(find(attributes, CUSTOM_TOKENS), Some(Value::Bool(true))),
        ..Default::default()
    }))
}

/// A string with one value for every configuration. The type of an account
/// is not a text to translate.
fn text(table: &[u8], id: u32) -> io::Result<String> {
    use crate::core::constants::android::resources::TYPE_STRING;
    let mut found = None;
    let strings = resource_table::lookup(table, id, |config, kind, value| {
        if kind != TYPE_STRING
            || config.iter().skip(4).any(|byte| *byte != 0)
            || found.replace(value).is_some()
        {
            return Err(InvalidData.into());
        }
        Ok(())
    })?;
    (strings.get(found.ok_or(InvalidData)?)).map_err(|_| InvalidData.into())
}

const _: () = assert!(DEVICE_SDK == 35, "the attributes are those of r1");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::axml::Attribute;

    fn root(values: &[(AndroidAttr, Value)]) -> Vec<Event> {
        let attributes = (values.iter())
            .map(|(attr, value)| Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: attr.name.into(),
                resource_id: Some(attr.id),
                value: value.clone(),
            })
            .collect();
        vec![Event::Start {
            name: ROOT.into(),
            attributes,
        }]
    }

    #[test]
    fn reads_what_the_service_declares() {
        let read = parse(
            &root(&[
                (ACCOUNT_TYPE, Value::Str("org.example".into())),
                (LABEL, Value::Reference(0x7f01_0002)),
                (CUSTOM_TOKENS, Value::Bool(true)),
            ]),
            &[],
        );
        assert_eq!(
            read.unwrap().unwrap(),
            Authenticator {
                account_type: "org.example".into(),
                label: 0x7f01_0002,
                custom_tokens: true,
                ..Default::default()
            }
        );
    }

    #[test]
    fn one_without_a_type_is_left_out_and_another_root_is_refused() {
        assert_eq!(parse(&root(&[]), &[]).unwrap(), None);
        assert_eq!(
            parse(&root(&[(ACCOUNT_TYPE, Value::Str("".into()))]), &[]).unwrap(),
            None
        );
        let other = [Event::Start {
            name: "sync-adapter".into(),
            attributes: Vec::new(),
        }];
        assert!(parse(&other, &[]).is_err());
        // A type that is a resource needs the table of the APK.
        assert!(parse(&root(&[(ACCOUNT_TYPE, Value::Reference(0x7f01_0001))]), &[]).is_err());
    }
}
