//! A new application language in a live session, as r1 LocaleManagerService
//! and ActivityRecord.updateReportedConfigurationAndSend: the process learns
//! its configuration first, then the visible Activity relaunches or, when it
//! declares the change in configChanges, only receives it. Stopped callers
//! wait until they return.
use super::*;
use crate::android::activity::configuration::{LAYOUT_DIRECTION, locale_overlay};
use crate::android::display::task_configuration;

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

const SET_APPLICATION_LOCALES: u32 = 1;
const GET_APPLICATION_LOCALES: u32 = 2;
const GET_SYSTEM_LOCALES: u32 = 3;

impl<A: App> ActivityAuthority<'_, A> {
    /// `LocaleManager` of the app itself, over the same choice the language
    /// sheet makes.
    pub(super) fn answer_locales(&mut self, call: &Call<'_>) -> Parcel {
        let mut reply = Writer::default();
        reply.i32(0);
        if let Err(Refusal::Exception(code, reason)) = self.locales(call, &mut reply) {
            eprintln!(
                "activity-authority: unanswered locale code={} reason={reason:?}",
                call.code
            );
            reply = Writer::default();
            reply.i32(code).string(&reason).i32(0);
        }
        Parcel::new(reply.bytes, Vec::new())
    }

    fn locales(&mut self, call: &Call<'_>, reply: &mut Writer) -> Result<(), Refusal> {
        let mut request = Reader::with_objects(call.parcel, call.objects);
        (request.interface(facades::LOCALE)).map_err(malformed)?;
        if call.code == GET_SYSTEM_LOCALES {
            finish(&request)?;
            let system = (self.start.languages.as_ref()).map_or("", |l| l.inherited.as_str());
            reply.i32(1).string8(Some(system));
            return Ok(());
        }
        let package = request.nullable_string().map_err(malformed)?;
        let user = request.i32().map_err(malformed)?;
        if package.as_deref() != Some(&self.start.bind.package_name) || user != 0 {
            return Err(Refusal::Exception(
                EX_SECURITY,
                "languages of another application".into(),
            ));
        }
        match call.code {
            SET_APPLICATION_LOCALES => {
                if request.i32().map_err(malformed)? != 1 {
                    return Err(malformed(io::ErrorKind::InvalidData.into()));
                }
                let tags = (request.string8().map_err(malformed)?).unwrap_or_default();
                let _from_delegate = request.i32().map_err(malformed)?;
                finish(&request)?;
                self.choose_locales(&tags);
            }
            GET_APPLICATION_LOCALES => {
                finish(&request)?;
                let chosen = (self.start.languages.as_ref()).and_then(|l| l.selected.as_deref());
                reply.i32(1).string8(Some(chosen.unwrap_or_default()));
            }
            // No override of the declared languages.
            _ => {
                finish(&request)?;
                reply.i32(0);
            }
        }
        Ok(())
    }

    /// Only one language is kept: the first the runtime can bind. The app
    /// changes after this call, when its Activity is on screen.
    fn choose_locales(&mut self, tags: &str) {
        let Some(languages) = &mut self.start.languages else {
            return;
        };
        let known = |tag: &&str| {
            let mut config = crate::android::activity::configuration::Configuration::default();
            !tag.is_empty() && config.apply_locales(Some(tag), false).is_ok()
        };
        let wanted = tags.split(',').find(known);
        if wanted.is_none() && !tags.is_empty() {
            eprintln!("activity-authority: language of the app is not supported");
            return;
        }
        if languages.selected.as_deref() == wanted {
            return;
        }
        if let Err(error) = (languages.save)(wanted.unwrap_or_default()) {
            eprintln!("activity-authority: language not kept: {error}");
            return;
        }
        languages.selected = wanted.map(str::to_owned);
        self.language_due = true;
    }

    /// Bring a language the app chose for itself to its configuration.
    pub(super) fn apply_language(&mut self) {
        if !self.language_due || self.state != State::Resumed || !self.window_drawn {
            return;
        }
        self.language_due = false;
        let chosen = self.start.languages.as_ref();
        let tag = chosen.and_then(|l| l.selected.clone());
        if let Err(Refusal::Exception(_, reason)) =
            self.change_language(tag.as_deref().unwrap_or_default())
        {
            eprintln!("activity-authority: language kept for the next launch: {reason}");
        }
    }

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
        self.app
            .change_language(self.window.as_ref(), self.handoff.node(), &global, sequence)
            .map_err(|e| Refusal::Exception(EX_ILLEGAL_STATE, format!("language: {e}")))?;
        self.start.bind.config = global.clone();
        self.schedule(&[Item::Configuration {
            config: Box::new(global),
            device_id: self.start.launch.device_id,
        }])?;
        self.deliver_configuration(sequence)
    }

    /// Bring the visible Activity to its configuration.
    pub(super) fn deliver_configuration(&mut self, sequence: i32) -> Result<(), Refusal> {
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
        let old = &launch.override_config;
        let mut new = old.clone();
        if launch.config.locales != global.locales {
            new.locales.clone_from(&global.locales);
            new.screen_layout =
                (new.screen_layout & !LAYOUT_DIRECTION) | (global.screen_layout & LAYOUT_DIRECTION);
        }
        if let Some(size) = self.sizes.current {
            match task_configuration(global, size, old.seq, self.sizes.half_density) {
                Ok(sized) => new = sized,
                Err(error) => eprintln!("activity-authority: size {size:?}: {error}"),
            }
        }
        if *old == new && launch.config == *global {
            return None;
        }
        let changes = changes(&old.locales, &new.locales)
            | self.sizes.changes(self.handoff.node(), old, &new);
        new.seq = sequence;
        launch.config = global.clone();
        launch.window.task_bounds = new.window.bounds;
        launch.window.task_fragment_bounds = new.window.bounds;
        launch.override_config = new;
        let activity = &launch.override_config;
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
