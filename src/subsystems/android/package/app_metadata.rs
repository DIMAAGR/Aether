//! `ParsingPackageUtils.parseMetaData` for components and the application.
use super::*;
use crate::android::package::parcel_info::{MetaData, MetaValue};

const VALUE: AndroidAttr = attr("value", 0x0101_0024);
const RESOURCE: AndroidAttr = attr("resource", 0x0101_0025);

/// The Bundle of the declared `<meta-data>`, `None` without declarations.
/// A resource wins over a value, and a repeated key keeps its last value.
pub(super) fn bundle(declared: &[Vec<Attribute>]) -> io::Result<MetaData> {
    let mut entries: Vec<(String, MetaValue)> = Vec::new();
    for attributes in declared {
        let item = Element {
            tag: "meta-data",
            attributes,
        };
        let key = item.string(NAME)?.ok_or_else(|| invalid("metadata name"))?;
        let value = match item.value(RESOURCE) {
            Some(Value::Reference(id)) if *id != 0 => MetaValue::Integer(*id as i32),
            _ => match item.value(VALUE) {
                Some(Value::Str(text)) => MetaValue::String(text.clone()),
                Some(Value::Bool(value)) => MetaValue::Boolean(*value),
                // TypedValue keeps 32 bits: hexadecimal data can use the sign.
                Some(Value::Int(value)) => MetaValue::Integer(*value as i32),
                Some(Value::Color(value)) => MetaValue::Integer(*value as i32),
                Some(Value::FloatBits(bits)) => MetaValue::Float(*bits),
                // r1 resolves a reference through the resource table, which is
                // not consulted here.
                _ => return Err(unsupported(format!("metadata value of {key}"))),
            },
        };
        entries.retain(|(other, _)| *other != key);
        entries.push((key, value));
        if entries.len() > crate::android::binder::bundle::MAX_ENTRIES as usize {
            return Err(unsupported("metadata limit"));
        }
    }
    Ok((!entries.is_empty()).then(|| entries.into_boxed_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, values: &[(AndroidAttr, Value)]) -> Vec<Attribute> {
        std::iter::once((NAME, Value::Str(name.into())))
            .chain(values.iter().cloned())
            .map(|(attr, value)| Attribute {
                namespace: Some("http://schemas.android.com/apk/res/android".into()),
                name: attr.name.into(),
                resource_id: Some(attr.id),
                value,
            })
            .collect()
    }

    #[test]
    fn metadata_keeps_the_type_the_parser_reads() {
        let entries = bundle(&[
            entry("text", &[(VALUE, Value::Str("a".into()))]),
            entry("flag", &[(VALUE, Value::Bool(true))]),
            entry("count", &[(VALUE, Value::Int(0xffff_ffff))]),
            entry("ratio", &[(VALUE, Value::FloatBits(1.5f32.to_bits()))]),
            entry(
                "theme",
                &[
                    (RESOURCE, Value::Reference(0x7f10_0126)),
                    (VALUE, Value::Str("ignored".into())),
                ],
            ),
            entry("text", &[(VALUE, Value::Str("last".into()))]),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            entries.as_ref(),
            [
                ("flag".to_owned(), MetaValue::Boolean(true)),
                ("count".to_owned(), MetaValue::Integer(-1)),
                ("ratio".to_owned(), MetaValue::Float(1.5f32.to_bits())),
                ("theme".to_owned(), MetaValue::Integer(0x7f10_0126)),
                ("text".to_owned(), MetaValue::String("last".into())),
            ]
        );
        assert_eq!(bundle(&[]).unwrap(), None);
        for refused in [
            entry("unresolved", &[(VALUE, Value::Reference(0x7f10_0001))]),
            entry("null", &[]),
            entry("dimension", &[(VALUE, Value::Other)]),
            Vec::new(),
        ] {
            assert!(bundle(&[refused]).is_err());
        }
    }
}
