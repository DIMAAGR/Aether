use super::*;

/// `ParsedComponentUtils.parseComponent`: a resource, or literal text.
pub(in super::super) fn label(element: &Element<'_>) -> io::Result<(i32, Option<String>)> {
    match element.value(LABEL) {
        Some(Value::Str(text)) => Ok((0, Some(text.clone()))),
        _ => Ok((element.resource(LABEL)?, None)),
    }
}

/// The attribute of the list that this one is, by id or by name.
fn known(one: &Attribute, mut list: impl Iterator<Item = AndroidAttr>) -> Option<u32> {
    list.find(|attr| find(std::slice::from_ref(one), *attr).is_some())
        .map(|attr| attr.id)
}

// Strict declarations check every attribute. Activities only check the
// attributes Android asks for. Keep the first error in declaration order
// without cloning values or looking up a recognized attribute twice.
fn validate(
    element: &Element<'_>,
    supported: impl Iterator<Item = AndroidAttr> + Clone,
    refused: Option<&[AndroidAttr]>,
) -> io::Result<()> {
    let mut seen = Vec::new();
    for one in element.attributes {
        match known(one, supported.clone()) {
            Some(id) if !seen.contains(&id) => {
                seen.push(id);
                continue;
            }
            None if refused.is_some_and(|list| known(one, list.iter().copied()).is_none()) => {
                continue;
            }
            _ => {}
        }
        return Err(unsupported(format!(
            "<{}> android:{}, unknown or repeated",
            element.tag, one.name
        )));
    }
    Ok(())
}

pub(in super::super) fn check_attributes(
    element: &Element<'_>,
    supported: &[AndroidAttr],
) -> io::Result<()> {
    validate(element, supported.iter().copied(), None)
}

/// The parser never asks for an attribute that is not of an activity, like
/// `targetActivity`, or that is newer than it. An app may have any of them.
pub(super) fn check_activity(element: &Element<'_>) -> io::Result<()> {
    let supported = ACTIVITY
        .iter()
        .copied()
        .chain(FLAGS.iter().map(|(attribute, _)| *attribute));
    validate(element, supported, Some(&ACTIVITY_REFUSED))
}

pub(super) fn check_asked(
    element: &Element<'_>,
    supported: &[AndroidAttr],
    refused: &[AndroidAttr],
) -> io::Result<()> {
    validate(element, supported.iter().copied(), Some(refused))
}
