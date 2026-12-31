use super::*;

impl Token {
    fn write(self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        match self {
            Token::Null => {
                writer.i32(TYPE_BINDER).i32(0).i64(0).i64(0).i32(0);
            }
            Token::Node(node) => push_binder(writer, offsets, node),
        }
    }
}

fn flag(writer: &mut Writer, value: bool) {
    writer.i32(i32::from(value));
}

fn write_rect(writer: &mut Writer, rect: &Rect) {
    writer
        .i32(rect.left)
        .i32(rect.top)
        .i32(rect.right)
        .i32(rect.bottom);
}

impl Item {
    #[cfg(test)]
    pub(super) fn class(&self) -> &'static str {
        self.wire_class()
            .strip_prefix(PACKAGE)
            .expect("transaction class must include the framework package")
    }

    fn wire_class(&self) -> &'static str {
        match self {
            Item::Launch(_) => transaction_class!("LaunchActivityItem"),
            Item::Configuration { .. } => transaction_class!("ConfigurationChangeItem"),
            Item::ActivityConfiguration { .. } => {
                transaction_class!("ActivityConfigurationChangeItem")
            }
            Item::Relaunch { .. } => transaction_class!("ActivityRelaunchItem"),
            Item::Result { .. } | Item::NoResults { .. } => {
                transaction_class!("ActivityResultItem")
            }
            Item::NewIntent { .. } => transaction_class!("NewIntentItem"),
            Item::Resume { .. } => transaction_class!("ResumeActivityItem"),
            Item::TopResumedChange { .. } => transaction_class!("TopResumedActivityChangeItem"),
            Item::Pause { .. } => transaction_class!("PauseActivityItem"),
            Item::Stop { .. } => transaction_class!("StopActivityItem"),
            Item::Destroy { .. } => transaction_class!("DestroyActivityItem"),
        }
    }

    pub(super) fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        writer.string(self.wire_class());
        match self {
            Item::Launch(launch) => launch.write(writer, offsets),
            Item::Configuration { config, device_id } => {
                writer.i32(1);
                config.write(writer);
                writer.i32(*device_id);
            }
            Item::ActivityConfiguration {
                token,
                config,
                window,
            } => {
                token.write(writer, offsets);
                writer.i32(1);
                config.write(writer);
                writer.i32(1);
                window.write(writer);
            }
            Item::Relaunch {
                token,
                changes,
                global,
                config,
                window,
            } => {
                token.write(writer, offsets);
                writer.i32(-1).i32(-1).i32(*changes).i32(1);
                // MergedConfiguration: global, override and merged. The
                // override of a fullscreen Activity is already complete.
                for part in [global, config, config] {
                    part.write(writer);
                }
                flag(writer, false); // preserveWindow
                writer.i32(1);
                window.write(writer);
            }
            Item::NoResults { token } => {
                // Android 15 ActivityResultItem.<init>(Parcel) reads only
                // mActivityToken and createTypedArrayList(ResultInfo.CREATOR).
                // When the list count is 0, no ResultInfo (or mCallerToken)
                // follows.
                token.write(writer, offsets);
                writer.i32(0);
            }
            Item::Result { token, result } => {
                token.write(writer, offsets);
                // A typed list with one non-null ResultInfo.
                writer.i32(1).i32(1);
                match &result.who {
                    Some(who) => writer.string(who),
                    None => writer.i32(-1),
                };
                writer.i32(result.request).i32(result.code);
                match &result.data {
                    Some(intent) => {
                        writer.i32(1);
                        intent.write_with_objects(writer, offsets, |_| false);
                    }
                    None => {
                        writer.i32(0);
                    }
                }
                Token::Null.write(writer, offsets);
            }
            Item::NewIntent {
                token,
                intent,
                referrer,
            } => {
                token.write(writer, offsets);
                writer.i32(1); // resumed after the transaction
                // A typed list with one non-null ReferrerIntent.
                writer.i32(1).i32(1);
                intent.write_with_objects(writer, offsets, |_| false);
                match referrer {
                    Some(referrer) => writer.string(referrer),
                    None => writer.i32(-1),
                };
                Token::Null.write(writer, offsets); // no caller token
            }
            Item::Resume {
                token,
                proc_state,
                update_proc_state,
                forward,
                send_compat_fake_focus,
            } => {
                token.write(writer, offsets);
                writer.i32(*proc_state);
                flag(writer, *update_proc_state);
                flag(writer, *forward);
                flag(writer, *send_compat_fake_focus);
            }
            Item::TopResumedChange { token, on_top } => {
                token.write(writer, offsets);
                flag(writer, *on_top);
            }
            Item::Pause {
                token,
                finished,
                user_leaving,
                dont_report,
                auto_entering_pip,
            } => {
                token.write(writer, offsets);
                for value in [finished, user_leaving, dont_report, auto_entering_pip] {
                    flag(writer, *value);
                }
            }
            Item::Stop { token } => token.write(writer, offsets),
            Item::Destroy { token, finished } => {
                token.write(writer, offsets);
                flag(writer, *finished);
            }
        }
    }
}

impl LaunchActivity {
    fn write(&self, writer: &mut Writer, offsets: &mut Vec<u64>) {
        self.token.write(writer, offsets);
        writer.i32(1);
        (self.intent).write_with_objects(writer, offsets, |_| false);
        writer.i32(self.ident).i32(1);
        self.info.write_to(writer);
        writer.i32(1);
        self.config.write(writer);
        writer.i32(1);
        self.override_config.write(writer);
        writer.i32(self.device_id);
        match &self.referrer {
            Some(referrer) => {
                writer.string(referrer);
            }
            None => {
                writer.i32(-1);
            }
        }
        Token::Null.write(writer, offsets); // voiceInteractor
        writer.i32(self.proc_state);
        // state, persistentState, pendingResults, pendingNewIntents,
        // sceneTransitionInfo.
        writer.i32(-1).i32(-1).i32(-1).i32(-1).i32(0);
        flag(writer, self.forward);
        writer.i32(0); // profilerInfo
        self.assist_token.write(writer, offsets);
        self.activity_client_controller.write(writer, offsets);
        self.shareable_activity_token.write(writer, offsets);
        flag(writer, self.launched_from_bubble);
        self.task_fragment_token.write(writer, offsets);
        self.initial_caller_info_access_token.write(writer, offsets);
        writer.i32(1);
        self.window.write(writer);
    }
}

impl ActivityWindowInfo {
    pub(crate) fn write(&self, writer: &mut Writer) {
        flag(writer, self.embedded);
        write_rect(writer, &self.task_bounds);
        write_rect(writer, &self.task_fragment_bounds);
    }
}
