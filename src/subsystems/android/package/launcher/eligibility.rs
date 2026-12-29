use super::*;

/// `ParsedComponentUtils.parseComponent`: a resource, or literal text.
pub(in super::super) fn label(element: &Element<'_>) -> io::Result<(i32, Option<String>)> {
    match element.value(LABEL) {
        Some(Value::Str(text)) => Ok((0, Some(text.clone()))),
        _ => Ok((element.resource(LABEL)?, None)),
    }
}

/// The attribute of the list that this one is, by id or by name.
fn known(one: &Attribute, list: &[AndroidAttr]) -> Option<u32> {
    (list.iter())
        .find(|a| find(std::slice::from_ref(one), **a).is_some())
        .map(|a| a.id)
}

pub(in super::super) fn check_attributes(
    element: &Element<'_>,
    supported: &[AndroidAttr],
) -> io::Result<()> {
    let mut seen = Vec::new();
    let odd = (element.attributes.iter()).find(|one| match known(one, supported) {
        Some(id) if !seen.contains(&id) => {
            seen.push(id);
            false
        }
        _ => true,
    });
    if let Some(odd) = odd {
        let name = &odd.name;
        return Err(unsupported(format!(
            "<{}> android:{name}, unknown or repeated",
            element.tag
        )));
    }
    Ok(())
}

/// The parser never asks for an attribute that is not of an activity, like
/// `targetActivity`, or that is newer than it. An app may have any of them.
pub(super) fn check_activity(element: &Element<'_>) -> io::Result<()> {
    let supported: Vec<_> = (ACTIVITY.iter().copied())
        .chain(FLAGS.map(|(attribute, _)| attribute))
        .collect();
    check_asked(element, &supported, &ACTIVITY_REFUSED)
}

pub(super) fn check_asked(
    element: &Element<'_>,
    supported: &[AndroidAttr],
    refused: &[AndroidAttr],
) -> io::Result<()> {
    let asked: Vec<_> = (element.attributes.iter())
        .filter(|one| {
            [supported, refused]
                .iter()
                .any(|list| known(one, list).is_some())
        })
        .cloned()
        .collect();
    let element = Element {
        tag: element.tag,
        attributes: &asked,
    };
    check_attributes(&element, supported)
}
