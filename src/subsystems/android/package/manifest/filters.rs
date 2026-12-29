use super::*;

impl ServiceFilter {
    /// `ParsedIntentInfoUtils.parseIntentInfo`. The device does not use round
    /// icons, and no service or receiver verifies a link.
    pub(super) fn new(attributes: &[Attribute]) -> Self {
        let mut filter = Self::default();
        for attribute in attributes {
            match (attribute.resource_id, &attribute.value) {
                (Some(0x0101_001c), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.priority = *n as i32;
                }
                (Some(0x0101_01ea), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.order = *n as i32;
                }
                (Some(0x0101_0001), value @ (Value::Reference(_) | Value::Str(_))) => {
                    filter.label = Some(value.clone());
                }
                (Some(0x0101_0002), Value::Reference(id)) => filter.icon = *id,
                (Some(0x0101_001c | 0x0101_01ea | 0x0101_0001 | 0x0101_0002), _) => {
                    filter.unmodelled = true;
                }
                _ => {}
            }
        }
        filter
    }
}

impl ServiceDeclaration {
    /// `IntentFilter.match` for an Intent without data or type.
    pub(in super::super) fn accepts(&self, action: Option<&str>, categories: &[String]) -> bool {
        self.accepted(action, categories).is_some()
    }

    /// The first filter that matches. r1 answers a component only once.
    pub(in super::super) fn accepted(
        &self,
        action: Option<&str>,
        categories: &[String],
    ) -> Option<&ServiceFilter> {
        self.filters.iter().find(|filter| {
            !filter.data
                && action.is_none_or(|action| filter.actions.iter().any(|a| a == action))
                && categories.iter().all(|c| filter.categories.contains(c))
        })
    }
}
