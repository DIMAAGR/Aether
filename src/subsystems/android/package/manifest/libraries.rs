use super::*;

fn library_name(attributes: &[Attribute]) -> io::Result<&str> {
    let Some(Value::Str(name)) = find(attributes, NAME) else {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "nome literal de biblioteca Java ausente",
        ));
    };
    if name.is_empty()
        || name.len() > 255
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "nome de biblioteca Java fora do perfil",
        ));
    }
    Ok(name)
}

impl Manifest {
    pub(crate) fn has_requested_java_libraries(&self) -> bool {
        !self.declared.requested_java_libraries.is_empty()
    }

    /// ParsingPackageUtils defaults required to true and upgrades a duplicate
    /// optional declaration to required. Preserve first declaration order.
    pub(in super::super) fn requested_java_libraries(&self) -> io::Result<Vec<UsesJavaLibrary>> {
        let mut result: Vec<UsesJavaLibrary> = Vec::new();
        for attributes in &self.declared.requested_java_libraries {
            let name = library_name(attributes)?;
            let requirement = find(attributes, REQUIRED);
            let required = match requirement {
                None => true,
                Some(Value::Bool(required)) => *required,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "atributo required de biblioteca Java inválido",
                    ));
                }
            };
            let count = 1 + usize::from(requirement.is_some());
            if attributes.len() != count {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "atributos de biblioteca Java não modelados",
                ));
            }
            if let Some(existing) = result.iter_mut().find(|entry| entry.name == name) {
                existing.required |= required;
            } else {
                result.push(UsesJavaLibrary {
                    name: name.to_owned(),
                    required,
                });
            }
        }
        Ok(result)
    }

    pub(in super::super) fn provided_java_library_names(&self) -> io::Result<Vec<String>> {
        self.declared
            .provided_java_libraries
            .iter()
            .map(|attributes| {
                if attributes.len() != 1 {
                    return Err(io::ErrorKind::Unsupported.into());
                }
                library_name(attributes).map(str::to_owned)
            })
            .collect()
    }
}
