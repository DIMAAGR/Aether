use super::*;

const PRIORITY_ID: u32 = crate::core::constants::android::manifest::PRIORITY.id;
const ORDER_ID: u32 = crate::core::constants::android::manifest::ORDER.id;
const LABEL_ID: u32 = crate::core::constants::android::manifest::LABEL.id;
const ICON_ID: u32 = crate::core::constants::android::manifest::ICON.id;

impl ServiceFilter {
    /// `ParsedIntentInfoUtils.parseIntentInfo`. The device does not use round
    /// icons, and no service or receiver verifies a link.
    pub(super) fn new(attributes: &[Attribute]) -> Self {
        let mut filter = Self::default();
        for attribute in attributes {
            match (attribute.resource_id, &attribute.value) {
                (Some(PRIORITY_ID), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.priority = *n as i32;
                }
                (Some(ORDER_ID), Value::Int(n)) if i32::try_from(*n).is_ok() => {
                    filter.order = *n as i32;
                }
                (Some(LABEL_ID), value @ (Value::Reference(_) | Value::Str(_))) => {
                    filter.label = Some(value.clone());
                }
                (Some(ICON_ID), Value::Reference(id)) => filter.icon = *id,
                (Some(PRIORITY_ID | ORDER_ID | LABEL_ID | ICON_ID), _) => {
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
