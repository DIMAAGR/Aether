//! `<property>` of an application, as r1 `ParsingPackageUtils.parseMetaData`
//! reads it and `PackageManager.Property` is written.
use super::*;
use crate::android::package::{
    axml::{Attribute, Value},
    manifest::Manifest,
};

const NAME: u32 = 0x0101_0003;
const VALUE: u32 = 0x0101_0024;
const RESOURCE: u32 = 0x0101_0025;
/// `PackageManager.TYPE_APPLICATION`.
const TYPE_APPLICATION: i32 = 5;

#[derive(Clone, Debug, PartialEq)]
enum Held {
    Boolean(bool),
    Float(u32),
    Integer(i32),
    Resource(i32),
    Text(String),
}

/// The properties of the application by name. The last of a name stays.
fn declared(manifest: &Manifest) -> io::Result<Vec<(String, Held)>> {
    let mut all: Vec<(String, Held)> = Vec::new();
    for attributes in &manifest.declared.application_properties {
        let value = |id: u32| {
            (attributes.iter())
                .find(|a: &&Attribute| a.resource_id == Some(id))
                .map(|a| &a.value)
        };
        let Some(Value::Str(name)) = value(NAME) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "<property> requires an android:name attribute",
            ));
        };
        let held = match (value(RESOURCE), value(VALUE)) {
            (Some(Value::Reference(id)), _) if *id != 0 => Held::Resource(*id as i32),
            (_, Some(Value::Str(text))) => Held::Text(text.clone()),
            (_, Some(Value::Bool(value))) => Held::Boolean(*value),
            (_, Some(Value::Int(value))) => Held::Integer(*value as i32),
            (_, Some(Value::Color(value))) => Held::Integer(*value as i32),
            (_, Some(Value::FloatBits(bits))) => Held::Float(*bits),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("value of <property> {name}"),
                ));
            }
        };
        all.retain(|(other, _)| other != name);
        all.push((name.clone(), held));
    }
    Ok(all)
}

/// Whether every property can be answered.
pub(crate) fn check(manifest: &Manifest) -> io::Result<()> {
    declared(manifest).map(drop)
}

fn write(reply: &mut Writer, package: &str, name: &str, held: &Held) {
    let kind = match held {
        Held::Boolean(_) => 1,
        Held::Float(_) => 2,
        Held::Integer(_) => 3,
        Held::Resource(_) => 4,
        Held::Text(_) => 5,
    };
    // An application has no class name.
    reply.string(name).i32(kind).string(package).i32(-1);
    match held {
        Held::Boolean(value) => reply.i32(i32::from(*value)),
        Held::Float(bits) => reply.f32(f32::from_bits(*bits)),
        Held::Integer(value) | Held::Resource(value) => reply.i32(*value),
        Held::Text(text) => reply.string(text),
    };
}

fn required(value: Option<String>, what: &str) -> Result<String, Refusal> {
    value.ok_or_else(|| Refusal::Exception(EX_NULL_POINTER, what.into()))
}

impl PackageAuthority {
    /// `getPropertyAsUser`. Null, which the app reads as not found, for a
    /// package that it does not see.
    pub(super) fn property(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let name = request.nullable_string().map_err(malformed)?;
        let package = request.nullable_string().map_err(malformed)?;
        let class = request.nullable_string().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        finish(request)?;
        let name = required(name, "propertyName")?;
        let package = required(package, "packageName")?;
        if user != 0 {
            return Err(unanswered(format!("property for user {user}")));
        }
        let found = if self.absent(call.uid, &package) {
            None
        } else {
            let installed = self.seen(call.uid, &package)?;
            if class.is_some() {
                if installed.manifest.declared.component_properties {
                    return Err(unanswered("property of a component"));
                }
                None
            } else {
                (declared(&installed.manifest).map_err(|e| unanswered(e.to_string()))?)
                    .into_iter()
                    .find(|(other, _)| *other == name)
            }
        };
        match found {
            None => {
                reply.i32(0);
            }
            Some((name, held)) => write(reply.i32(1), &package, &name, &held),
        }
        Ok(())
    }

    /// `queryProperty`, of the caller's own package and of the platform. What
    /// other apps declare is not looked for.
    pub(super) fn query_property(
        &self,
        call: &Call<'_>,
        request: &mut Reader<'_>,
        reply: &mut Writer,
    ) -> Result<(), Refusal> {
        let name = request.nullable_string().map_err(malformed)?;
        let component = request.i32().map_err(malformed)?;
        finish(request)?;
        let name = required(name, "propertyName")?;
        let image = (self.system)().ok_or_else(|| unanswered("system property inventory"))?;
        if image.properties.contains(&name.as_str())
            || (self.packages.iter()).any(|p| p.manifest.declared.component_properties)
        {
            return Err(unanswered("package property needs visibility and value"));
        }
        let mut found = Vec::new();
        if component == TYPE_APPLICATION {
            for package in (self.packages.iter()).filter(|p| p.state.app_id as u32 == call.uid) {
                let all = declared(&package.manifest).map_err(|e| unanswered(e.to_string()))?;
                found.extend(
                    (all.into_iter())
                        .filter(|(other, _)| *other == name)
                        .map(|(_, held)| (package.manifest.package.as_str(), held)),
                );
            }
        }
        // A non-null ParceledListSlice<Property>.
        reply.i32(1).i32(found.len() as i32);
        if !found.is_empty() {
            reply.string("android.content.pm.PackageManager$Property");
        }
        for (package, held) in &found {
            write(reply.i32(1), package, &name, held);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UID: u32 = 10009;

    fn property(name: &str, id: u32, value: Value) -> Vec<Attribute> {
        [
            ("name", NAME, Value::Str(name.into())),
            ("value", id, value),
        ]
        .map(|(name, id, value)| Attribute {
            namespace: Some("http://schemas.android.com/apk/res/android".into()),
            name: name.into(),
            resource_id: Some(id),
            value,
        })
        .to_vec()
    }

    fn ask(
        authority: &mut PackageAuthority,
        code: u32,
        fields: impl FnOnce(&mut Writer),
    ) -> Vec<u8> {
        let mut request = Writer::default();
        request.interface(DESCRIPTOR);
        fields(&mut request);
        let call = Call {
            node: NODE,
            code,
            uid: UID,
            pid: 1,
            parcel: &request.bytes,
            objects: &[],
            security_context: &[],
        };
        authority.answer(&call).bytes.clone()
    }

    #[test]
    fn an_app_reads_the_properties_of_its_application() {
        let mut authority = captured_packages();
        let package = authority.packages[0].manifest.package.clone();
        authority.packages[0]
            .manifest
            .declared
            .application_properties = vec![
            property("secure", VALUE, Value::Int(0)),
            property("secure", VALUE, Value::Int(1)),
            property("on", VALUE, Value::Bool(true)),
            property("text", VALUE, Value::Str("a".into())),
            property("half", VALUE, Value::FloatBits(0.5f32.to_bits())),
            property("file", RESOURCE, Value::Reference(0x7f01_0002)),
        ];
        check(&authority.packages[0].manifest).unwrap();
        let of = |name: &str, kind: i32, fields: &dyn Fn(&mut Writer)| {
            let mut reply = Writer::default();
            reply
                .i32(0)
                .i32(1)
                .string(name)
                .i32(kind)
                .string(&package)
                .i32(-1);
            fields(&mut reply);
            reply.bytes
        };
        let expected = [
            of("secure", 3, &|w| drop(w.i32(1))),
            of("on", 1, &|w| drop(w.i32(1))),
            of("text", 5, &|w| drop(w.string("a"))),
            of("half", 2, &|w| drop(w.f32(0.5))),
            of("file", 4, &|w| drop(w.i32(0x7f01_0002))),
        ];
        for (name, reply) in ["secure", "on", "text", "half", "file"]
            .iter()
            .zip(expected)
        {
            let got = ask(&mut authority, GET_PROPERTY, |w| {
                w.string(name).string(&package).i32(-1).i32(0);
            });
            assert_eq!(got, reply, "{name}");
        }
        // One that is not there, and one of a component.
        for (name, class) in [("absent", None), ("on", Some("a.B"))] {
            let got = ask(&mut authority, GET_PROPERTY, |w| {
                w.string(name).string(&package);
                match class {
                    None => w.i32(-1),
                    Some(class) => w.string(class),
                }
                .i32(0);
            });
            assert_eq!(got, [0i32, 0].map(i32::to_le_bytes).concat(), "{name}");
        }
        // The list has it only for the application.
        let mut one = Writer::default();
        one.i32(0)
            .i32(1)
            .i32(1)
            .string("android.content.pm.PackageManager$Property");
        write(one.i32(1), &package, "on", &Held::Boolean(true));
        let got = ask(&mut authority, QUERY_PROPERTY, |w| {
            drop(w.string("on").i32(5))
        });
        assert_eq!(got, one.bytes);
        let got = ask(&mut authority, QUERY_PROPERTY, |w| {
            drop(w.string("on").i32(1))
        });
        assert_eq!(got, [0i32, 1, 0].map(i32::to_le_bytes).concat());
    }

    #[test]
    fn a_property_without_name_or_with_an_unknown_value_is_refused() {
        let mut manifest = captured_packages().packages[0].manifest.clone();
        for refused in [
            Vec::new(),
            property("a", VALUE, Value::Other),
            property("a", VALUE, Value::Reference(0x7f01_0002)),
            property("a", 0, Value::Int(1)),
        ] {
            manifest.declared.application_properties = vec![refused];
            assert!(check(&manifest).is_err());
        }
    }
}
