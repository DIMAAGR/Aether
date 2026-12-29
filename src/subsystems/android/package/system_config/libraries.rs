//! Bind each library projection to the exact ordered request list. The
//! caller must still present the staged JAR paths for this image.
use super::*;

/// Optional libraries of the image that this product leaves out, as a product
/// without them does: an app that calls one optional has to do without it.
/// `android.ext.adservices` only talks to AdServices, which no session has.
#[cfg(any(test, feature = "keystore"))]
const NOT_CARRIED: [&str; 1] = ["android.ext.adservices"];

#[cfg(any(test, feature = "keystore"))]
fn unsupported(what: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, what.into())
}

impl AbsentOptionalLibraries {
    pub(in super::super) fn check(&self, manifest: &super::Manifest) -> io::Result<()> {
        if manifest.requested_java_libraries()? != self.requests {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub(crate) fn resolved(&self) -> &[ResolvedJavaLibrary] {
        &self.resolved
    }
}

#[cfg(any(test, feature = "keystore"))]
impl Collector {
    /// Only the compositor of the pinned product supplies the complete set
    /// of its verified config XMLs and library declarations from system APKs.
    /// A library that might be present still requires its own classpath
    /// contract. Missing required libraries are never admitted here.
    pub(crate) fn resolve_absent_optional_libraries(
        &self,
        manifest: &super::Manifest,
        provided_by_image: &[String],
    ) -> io::Result<AbsentOptionalLibraries> {
        self.resolve_java_libraries(manifest, provided_by_image, &[])
    }

    /// Resolves `<uses-library>` requests against verified platform XML
    /// declarations and the exact guest JAR paths staged by the Core.
    /// Libraries declared in verified XML whose JAR is staged enter
    /// `resolved` (feeding `ApplicationInfo.sharedLibraryFiles` and
    /// `sharedLibraryInfos`); absent optional libraries are skipped; missing
    /// required or unstaged declared libraries are strictly refused.
    pub(crate) fn resolve_java_libraries(
        &self,
        manifest: &super::Manifest,
        provided_by_image: &[String],
        staged_system_jars: &[&str],
    ) -> io::Result<AbsentOptionalLibraries> {
        let requests = manifest.requested_java_libraries()?;
        if self.incomplete_library_config {
            return Err(unsupported("inventário de bibliotecas Java incompleto"));
        }
        let mut resolved = Vec::new();
        for request in &requests {
            // An unstaged declaration still matters for optional libraries.
            let declared = self.libraries.get(&request.name);
            if let Some(path) = declared
                && staged_system_jars.contains(&path.as_str())
            {
                resolved.push(ResolvedJavaLibrary {
                    name: request.name.clone(),
                    path: path.clone(),
                });
                continue;
            }
            if request.required {
                return Err(unsupported(format!(
                    "biblioteca Java obrigatória fora do perfil: {}",
                    request.name
                )));
            }
            if NOT_CARRIED.contains(&request.name.as_str()) {
                continue;
            }
            if declared.is_some() || provided_by_image.contains(&request.name) {
                return Err(unsupported(format!(
                    "biblioteca Java opcional declarada pela imagem sem contrato de classloader: {}",
                    request.name
                )));
            }
        }
        Ok(AbsentOptionalLibraries { requests, resolved })
    }
}
