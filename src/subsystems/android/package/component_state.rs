//! `PackageUserState` of the components an app turned on or off itself with
//! `PackageManager.setComponentEnabledSetting`. The declared value of the
//! manifest stays as it is, since `ComponentInfo.enabled` reports it.
use super::super::axml::Attribute;
use super::*;
use std::collections::BTreeMap;

const DEFAULT: i32 = 0;
const ENABLED_STATE: i32 = 1;
/// `COMPONENT_ENABLED_STATE_DISABLED_UNTIL_USED`.
const LAST_STATE: i32 = 4;
const MAX_RECORD: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::subsystems::android::package) struct ComponentStates(BTreeMap<String, i32>);

impl ComponentStates {
    /// One `class state` per line, as `record` writes them.
    fn parse(text: &str) -> io::Result<Self> {
        let mut states = BTreeMap::new();
        for line in text.lines() {
            let (class, state) = line.split_once(' ').ok_or_else(|| invalid("state"))?;
            let state = state.parse().map_err(|_| invalid("component state"))?;
            if class.is_empty()
                || !(ENABLED_STATE..=LAST_STATE).contains(&state)
                || states.insert(class.to_owned(), state).is_some()
            {
                return Err(invalid("component state"));
            }
        }
        Ok(Self(states))
    }

    // Serialize the candidate in map order without mutating the live state
    // or cloning every key before the persistence callback accepts it.
    fn record(&self, class: &str, state: i32) -> String {
        use std::fmt::Write;
        let mut out = String::new();
        let mut pending = state != DEFAULT;
        for (key, current) in &self.0 {
            if pending && class <= key.as_str() {
                let _ = writeln!(out, "{class} {state}");
                pending = false;
            }
            if key != class {
                let _ = writeln!(out, "{key} {current}");
            }
        }
        if pending {
            let _ = writeln!(out, "{class} {state}");
        }
        out
    }
}

impl Manifest {
    /// What an earlier session kept. A class that an update removed stays
    /// recorded and names nothing.
    pub(crate) fn restore_component_states(&mut self, text: &str) -> io::Result<()> {
        self.declared.states = ComponentStates::parse(text)?;
        Ok(())
    }

    pub(crate) fn component_state(&self, class: &str) -> i32 {
        self.declared
            .states
            .0
            .get(class)
            .copied()
            .unwrap_or(DEFAULT)
    }

    /// `PackageUserStateUtils.isEnabled`, for an enabled application.
    pub(crate) fn component_enabled(&self, class: &str, declared: bool) -> bool {
        match self.component_state(class) {
            DEFAULT => declared,
            state => state == ENABLED_STATE,
        }
    }

    /// `AndroidPackageUtils.hasComponentClassName`, without instrumentation.
    pub(crate) fn declares_component(&self, class: &str) -> bool {
        let named = |tag, attributes: &Vec<Attribute>| {
            let element = Element { tag, attributes };
            let name = element.string(NAME).ok().flatten();
            class_name(&self.package, name).as_deref() == Some(class)
        };
        let declared = &self.declared;
        (self.activity_declarations.iter()).any(|activity| activity.name == class)
            || (declared.private_services.iter()).any(|s| named("service", &s.attributes))
            || (declared.private_receivers.iter()).any(|r| named("receiver", &r.attributes))
            || (declared.private_providers.iter()).any(|p| named("provider", &p.attributes))
    }

    /// Keep a new state with `save`, then use it. The old one stays when it
    /// cannot be kept.
    pub(crate) fn set_component_state(
        &mut self,
        class: &str,
        state: i32,
        save: impl FnOnce(&str) -> io::Result<()>,
    ) -> io::Result<()> {
        if !(DEFAULT..=LAST_STATE).contains(&state) || !self.declares_component(class) {
            return Err(invalid("component state"));
        }
        let record = self.declared.states.record(class, state);
        if record.len() > MAX_RECORD {
            return Err(io::ErrorKind::QuotaExceeded.into());
        }
        save(&record)?;
        if state == DEFAULT {
            self.declared.states.0.remove(class);
        } else {
            self.declared.states.0.insert(class.to_owned(), state);
        }
        Ok(())
    }
}
