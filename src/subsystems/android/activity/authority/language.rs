//! A new application language in a live session, as r1 LocaleManagerService
//! and ActivityRecord.updateReportedConfigurationAndSend: the process learns
//! its configuration first, then the visible Activity relaunches or, when it
//! declares the change in configChanges, only receives it. Stopped callers
//! wait until they return.
use super::*;
use crate::android::activity::configuration::{LAYOUT_DIRECTION, locale_overlay};

const CONFIG_LOCALE: i32 = 0x4;
const CONFIG_LAYOUT_DIRECTION: i32 = 0x2000;

/// Configuration.updateFrom: a new first locale also changes direction.
fn changes(old: &str, new: &str) -> i32 {
    if old == new {
        0
    } else if old.split(',').next() == new.split(',').next() {
        CONFIG_LOCALE
    } else {
        CONFIG_LOCALE | CONFIG_LAYOUT_DIRECTION
    }
}

impl<A: App> ActivityAuthority<'_, A> {
    /// `selected` is empty for the inherited languages.
    pub(super) fn change_language(&mut self, selected: &str) -> Result<(), Refusal> {
        let languages = self
            .start
            .languages
            .as_ref()
            .ok_or_else(|| unanswered("no application languages"))?;
        let locales = if selected.is_empty() {
            languages.inherited.clone()
        } else {
            locale_overlay(selected, &languages.inherited)
        };
        let mut global = self.start.bind.config.clone();
        global
            .apply_locales(Some(&locales), languages.force_rtl)
            .map_err(malformed)?;
        if global.locales == self.start.bind.config.locales {
            return Ok(());
        }
        let next = |seq: i32| {
            seq.checked_add(1)
                .ok_or_else(|| unanswered("configuration sequence"))
        };
        global.seq = next(global.seq)?;
        let sequence = next(self.start.launch.override_config.seq)?;
        // The window answers every relayout with these configurations. It
        // must know them before the client can ask again.
        let changes = changes(&self.start.launch.config.locales, &global.locales);
        let relaunch = changes & !self.start.launch.info.config_changes != 0;
        self.app
            .change_language(
                self.window.as_ref(),
                self.handoff.node(),
                &global,
                sequence,
                relaunch,
            )
            .map_err(|e| Refusal::Exception(EX_ILLEGAL_STATE, format!("language: {e}")))?;
        self.start.bind.config = global.clone();
        self.schedule(&[Item::Configuration {
            config: Box::new(global),
            device_id: self.start.launch.device_id,
        }])?;
        let Some(item) = self.reconfigure(sequence) else {
            return Ok(());
        };
        if matches!(item, Item::Relaunch { .. }) {
            self.window_drawn = false;
            self.window_presented = false;
            let token = self.token();
            self.schedule(&[
                item,
                Item::Resume {
                    token,
                    proc_state: -1,
                    update_proc_state: false,
                    forward: false,
                    send_compat_fake_focus: false,
                },
            ])
        } else {
            self.schedule(&[item])
        }
    }

    /// What the current Activity needs to reach the process configuration.
    pub(super) fn reconfigure(&mut self, sequence: i32) -> Option<Item> {
        let token = self.token();
        let global = &self.start.bind.config;
        let launch = &mut self.start.launch;
        if launch.config.locales == global.locales {
            return None;
        }
        let changes = changes(&launch.config.locales, &global.locales);
        launch.config = global.clone();
        let activity = &mut launch.override_config;
        activity.locales.clone_from(&global.locales);
        activity.screen_layout = (activity.screen_layout & !LAYOUT_DIRECTION)
            | (global.screen_layout & LAYOUT_DIRECTION);
        activity.seq = sequence;
        let config = Box::new(activity.clone());
        let window = launch.window.clone();
        Some(if changes & !launch.info.config_changes == 0 {
            Item::ActivityConfiguration {
                token,
                config,
                window,
            }
        } else {
            Item::Relaunch {
                token,
                changes,
                global: Box::new(global.clone()),
                config,
                window,
            }
        })
    }
}
