//! Vocabulário dos eventos qgk.snapshot compartilhado pelo runtime e pelo admin.

pub(crate) const POLICY: &str = "last_consumer";
pub(crate) const HEALTH_ID: &str = "power.health.notifications";
pub(crate) const HEALTH_RESOURCE: &str = "power_notification";
pub(crate) const SUSPEND_ID: &str = "power.suspend.blockers";
pub(crate) const SUSPEND_RESOURCE: &str = "idle_sleep_assertion";
