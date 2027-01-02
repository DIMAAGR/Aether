//! `IApplicationThread.scheduleTransaction` (code 54, one-way): the r1
//! `ClientTransaction` with the items an activity start, focus change and
//! finish use. Other items are not written.
#[cfg(test)]
use super::configuration::present;
use super::{
    configuration::{Configuration, Rect},
    intent::Intent,
};
#[cfg(test)]
use crate::subsystems::android::binder::wire::Reader;
use crate::subsystems::android::{
    binder::{host_service::push_binder, wire::Writer},
    package::parcel_info::ActivityInfo,
};
#[cfg(test)]
use std::io::{self, ErrorKind};

pub(crate) const SCHEDULE_TRANSACTION: u32 = 54;
// Class names are fixed by the framework ABI, including the package.
macro_rules! transaction_class {
    ($suffix:literal) => {
        concat!("android.app.servertransaction.", $suffix)
    };
}
#[cfg(test)]
const PACKAGE: &str = transaction_class!("");
#[cfg(test)]
const TYPE_BINDER: i32 = crate::core::constants::android::binder::TYPE_BINDER as i32;

/// A binder the transaction carries: a node the authority exports, or null.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Null,
    Node(u64),
}

/// `android.window.ActivityWindowInfo`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ActivityWindowInfo {
    pub(crate) embedded: bool,
    pub(crate) task_bounds: Rect,
    pub(crate) task_fragment_bounds: Rect,
}

/// `LaunchActivityItem` with no saved state, results, new intents, scene
/// transition, profiler or voice interactor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaunchActivity {
    pub(crate) token: Token,
    pub(crate) intent: Intent,
    pub(crate) ident: i32,
    pub(crate) info: ActivityInfo,
    pub(crate) config: Configuration,
    pub(crate) override_config: Configuration,
    pub(crate) device_id: i32,
    pub(crate) referrer: Option<String>,
    pub(crate) proc_state: i32,
    pub(crate) forward: bool,
    pub(crate) assist_token: Token,
    pub(crate) activity_client_controller: Token,
    pub(crate) shareable_activity_token: Token,
    pub(crate) launched_from_bubble: bool,
    pub(crate) task_fragment_token: Token,
    pub(crate) initial_caller_info_access_token: Token,
    pub(crate) window: ActivityWindowInfo,
}

/// `ResultInfo` of a private request, with no caller token.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ActivityResult {
    pub(crate) who: Option<String>,
    pub(crate) request: i32,
    pub(crate) code: i32,
    pub(crate) data: Option<Box<Intent>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Launch(Box<LaunchActivity>),
    /// `ConfigurationChangeItem`: the process configuration, with no token.
    Configuration {
        config: Box<Configuration>,
        device_id: i32,
    },
    ActivityConfiguration {
        token: Token,
        config: Box<Configuration>,
        window: ActivityWindowInfo,
    },
    /// `ActivityRelaunchItem` with no pending results or intents, and a
    /// window the client replaces.
    Relaunch {
        token: Token,
        changes: i32,
        global: Box<Configuration>,
        config: Box<Configuration>,
        window: ActivityWindowInfo,
    },
    /// `ActivityResultItem` with one result.
    Result {
        token: Token,
        result: ActivityResult,
    },
    /// `ActivityResultItem` with none: pause and resume.
    NoResults {
        token: Token,
    },
    /// `NewIntentItem` with one `ReferrerIntent`, to an Activity that is
    /// resumed or about to be.
    NewIntent {
        token: Token,
        intent: Box<Intent>,
        referrer: Option<String>,
    },
    Resume {
        token: Token,
        proc_state: i32,
        update_proc_state: bool,
        forward: bool,
        send_compat_fake_focus: bool,
    },
    TopResumedChange {
        token: Token,
        on_top: bool,
    },
    Pause {
        token: Token,
        finished: bool,
        user_leaving: bool,
        dont_report: bool,
        auto_entering_pip: bool,
    },
    Stop {
        token: Token,
    },
    Destroy {
        token: Token,
        finished: bool,
    },
}

mod delivery;
mod encode;
use super::bind;
pub(crate) use delivery::schedule;

/// Reads back what [`schedule`] writes, for the comparison with the
/// reference. Binder objects are skipped and come back as `Node(0)`.
#[cfg(test)]
pub(crate) fn read_schedule(bytes: &[u8]) -> io::Result<Vec<Item>> {
    let bad = || io::Error::from(ErrorKind::InvalidData);
    let mut r = Reader::new(bytes);
    r.interface(super::bind::DESCRIPTOR)?;
    if !present(&mut r)? || !present(&mut r)? {
        return Err(ErrorKind::Unsupported.into());
    }
    let count = r.i32()?;
    if !(0..=8).contains(&count) {
        return Err(bad());
    }
    let mut items = Vec::new();
    for _ in 0..count {
        let class = r.string()?;
        let class = class.strip_prefix(PACKAGE).ok_or_else(bad)?;
        items.push(match class {
            "LaunchActivityItem" => Item::Launch(Box::new(read_launch(&mut r)?)),
            "ConfigurationChangeItem" => Item::Configuration {
                config: Box::new(read_config(&mut r)?),
                device_id: r.i32()?,
            },
            "ActivityConfigurationChangeItem" => Item::ActivityConfiguration {
                token: token(&mut r)?,
                config: Box::new(read_config(&mut r)?),
                window: read_window(&mut r)?,
            },
            "ActivityRelaunchItem" => {
                let token = token(&mut r)?;
                if (r.i32()?, r.i32()?) != (-1, -1) {
                    return Err(ErrorKind::Unsupported.into());
                }
                let changes = r.i32()?;
                let global = Box::new(read_config(&mut r)?);
                let config = Box::new(Configuration::read(&mut r)?);
                if *config != Configuration::read(&mut r)? || present(&mut r)? {
                    return Err(ErrorKind::Unsupported.into());
                }
                Item::Relaunch {
                    token,
                    changes,
                    global,
                    config,
                    window: read_window(&mut r)?,
                }
            }
            "ActivityResultItem" => {
                let target = token(&mut r)?;
                let count = r.i32()?;
                let result = match count {
                    0 => None,
                    1 if r.i32()? == 1 => {
                        let parsed = ActivityResult {
                            who: r.nullable_string()?,
                            request: r.i32()?,
                            code: r.i32()?,
                            data: present(&mut r)?
                                .then(|| Intent::read_activity(&mut r).map(Box::new))
                                .transpose()?,
                        };
                        if token(&mut r)? != Token::Null {
                            return Err(ErrorKind::Unsupported.into());
                        }
                        Some(parsed)
                    }
                    _ => return Err(ErrorKind::Unsupported.into()),
                };
                match result {
                    Some(result) => Item::Result {
                        token: target,
                        result,
                    },
                    None => Item::NoResults { token: target },
                }
            }
            "NewIntentItem" => {
                let target = token(&mut r)?;
                if (r.i32()?, r.i32()?, r.i32()?) != (1, 1, 1) {
                    return Err(ErrorKind::Unsupported.into());
                }
                let item = Item::NewIntent {
                    token: target,
                    intent: Box::new(Intent::read_activity(&mut r)?),
                    referrer: r.nullable_string()?,
                };
                if token(&mut r)? != Token::Null {
                    return Err(ErrorKind::Unsupported.into());
                }
                item
            }
            "ResumeActivityItem" => Item::Resume {
                token: token(&mut r)?,
                proc_state: r.i32()?,
                update_proc_state: present(&mut r)?,
                forward: present(&mut r)?,
                send_compat_fake_focus: present(&mut r)?,
            },
            "TopResumedActivityChangeItem" => Item::TopResumedChange {
                token: token(&mut r)?,
                on_top: present(&mut r)?,
            },
            "PauseActivityItem" => Item::Pause {
                token: token(&mut r)?,
                finished: present(&mut r)?,
                user_leaving: present(&mut r)?,
                dont_report: present(&mut r)?,
                auto_entering_pip: present(&mut r)?,
            },
            "StopActivityItem" => Item::Stop {
                token: token(&mut r)?,
            },
            "DestroyActivityItem" => Item::Destroy {
                token: token(&mut r)?,
                finished: present(&mut r)?,
            },
            _ => return Err(ErrorKind::Unsupported.into()),
        });
    }
    if !r.is_empty() {
        return Err(bad());
    }
    Ok(items)
}

#[cfg(test)]
fn token(r: &mut Reader<'_>) -> io::Result<Token> {
    let object = r.take(28)?;
    if object[..4] != TYPE_BINDER.to_le_bytes() && object[..4] != 0x7368_2a85u32.to_le_bytes() {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(if object[4..].iter().all(|&b| b == 0) {
        Token::Null
    } else {
        Token::Node(u64::from_le_bytes(object[8..16].try_into().unwrap()))
    })
}

#[cfg(test)]
fn read_config(r: &mut Reader<'_>) -> io::Result<Configuration> {
    if !present(r)? {
        return Err(ErrorKind::Unsupported.into());
    }
    Configuration::read(r)
}

#[cfg(test)]
fn read_window(r: &mut Reader<'_>) -> io::Result<ActivityWindowInfo> {
    if !present(r)? {
        return Err(ErrorKind::Unsupported.into());
    }
    Ok(ActivityWindowInfo {
        embedded: present(r)?,
        task_bounds: rect(r)?,
        task_fragment_bounds: rect(r)?,
    })
}

#[cfg(test)]
fn rect(r: &mut Reader<'_>) -> io::Result<Rect> {
    Ok(Rect {
        left: r.i32()?,
        top: r.i32()?,
        right: r.i32()?,
        bottom: r.i32()?,
    })
}

#[cfg(test)]
fn read_launch(r: &mut Reader<'_>) -> io::Result<LaunchActivity> {
    let unsupported = || io::Error::from(ErrorKind::Unsupported);
    let activity_token = token(r)?;
    if !present(r)? {
        return Err(unsupported());
    }
    let intent = Intent::read_private(r)?;
    let ident = r.i32()?;
    if !present(r)? {
        return Err(unsupported());
    }
    let info = ActivityInfo::read_from(r)?;
    let mut configs = Vec::new();
    for _ in 0..2 {
        if !present(r)? {
            return Err(unsupported());
        }
        configs.push(Configuration::read(r)?);
    }
    let override_config = configs.pop().unwrap();
    let config = configs.pop().unwrap();
    let device_id = r.i32()?;
    let referrer = r.nullable_string()?;
    if token(r)? != Token::Null {
        return Err(unsupported());
    }
    let proc_state = r.i32()?;
    for absent in [-1, -1, -1, -1, 0] {
        if r.i32()? != absent {
            return Err(unsupported());
        }
    }
    let forward = present(r)?;
    if present(r)? {
        return Err(unsupported());
    }
    let launch = LaunchActivity {
        token: activity_token,
        intent,
        ident,
        info,
        config,
        override_config,
        device_id,
        referrer,
        proc_state,
        forward,
        assist_token: token(r)?,
        activity_client_controller: token(r)?,
        shareable_activity_token: token(r)?,
        launched_from_bubble: present(r)?,
        task_fragment_token: token(r)?,
        initial_caller_info_access_token: token(r)?,
        window: {
            if !present(r)? {
                return Err(unsupported());
            }
            ActivityWindowInfo {
                embedded: present(r)?,
                task_bounds: rect(r)?,
                task_fragment_bounds: rect(r)?,
            }
        },
    };
    Ok(launch)
}

#[cfg(test)]
mod tests;
