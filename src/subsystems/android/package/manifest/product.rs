use super::*;

/// Offline review of the pinned image, including service intent actions.
#[cfg(all(test, feature = "keystore"))]
pub(crate) fn review_product_apk(
    apk: &[u8],
    service_actions: &mut Vec<(String, String)>,
    properties: &mut Vec<String>,
    provider_actions: &mut Vec<String>,
) -> Result<String, String> {
    let xml = super::super::inspection::manifest_xml(apk).map_err(|e| e.message)?;
    let mut package = None;
    let mut stack = Vec::new();
    for event in axml::parse(&xml)? {
        match event {
            Event::Start { name, attributes } => {
                match name.as_str() {
                    "manifest" => package = plain(&attributes, "package"),
                    // The fixed list profile assumes the r1 default of
                    // profileable=true. Refuse resource indirection too.
                    "profileable"
                        if !matches!(
                            find(&attributes, ENABLED),
                            None | Some(Value::Bool(true))
                        ) =>
                    {
                        return Err("system package overrides profileable".into());
                    }
                    "action"
                        if stack == ["manifest", "application", "provider", "intent-filter"] =>
                    {
                        provider_actions
                            .push(string(&attributes, NAME).ok_or("unknown provider action")?);
                    }
                    "property" => {
                        properties.push(string(&attributes, NAME).ok_or("missing property name")?)
                    }
                    "action"
                        if stack == ["manifest", "application", "service", "intent-filter"] =>
                    {
                        service_actions.push((
                            package.clone().ok_or("missing package")?,
                            string(&attributes, NAME).ok_or("unknown service action")?,
                        ));
                    }
                    _ => {}
                }
                stack.push(name);
            }
            Event::End { name } => {
                if stack.pop() != Some(name) {
                    return Err("unbalanced element".into());
                }
            }
        }
    }
    if !stack.is_empty() {
        return Err("incomplete package".into());
    }
    package.ok_or_else(|| "missing package".into())
}
