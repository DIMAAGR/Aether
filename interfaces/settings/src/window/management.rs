//! Handle tagged actions on the main thread. Only owned jobs reach the CLI worker.
use super::*;

impl Controller {
    pub(super) fn perform(&self, sender: &NSButton) {
        let targets = self.ivars().targets.borrow();
        match targets.get(sender.tag() as usize) {
            Some(Target::Profile(package, action)) => {
                let ivars = self.ivars();
                // Tags and the observation belong to this page. A redraw
                // rebuilds the tag table, so release the borrow before show.
                if !matches!(ivars.history.borrow().current(), Page::App(p) if p.as_str() == package.as_ref())
                {
                    return;
                }
                let request = ivars.profile.borrow_mut().begin(package, *action);
                drop(targets);
                if let Some(request) = request {
                    if let Err(mpsc::SendError(Job::Profile(failed))) =
                        ivars.jobs.send(Job::Profile(request))
                    {
                        ivars.profile.borrow_mut().finish(&failed, Err(()));
                    }
                    self.show();
                }
            }
            Some(Target::Launch(path)) => {
                let url = NSURL::fileURLWithPath(&NSString::from_str(path));
                if !NSWorkspace::sharedWorkspace().openURL(&url) {
                    self.refused("The app did not open", path);
                }
            }
            Some(Target::Stop(package)) => {
                sender.setEnabled(false);
                self.request(Job::Stop(package.clone()));
            }
            Some(Target::ResetWindow(package)) => {
                sender.setEnabled(false);
                self.request(Job::ResetWindow(package.clone()));
            }
            Some(Target::Lose { loss, package }) => self.request(Job::Preview {
                loss: *loss,
                package: package.clone(),
            }),
            Some(Target::ResetEnvironment(environment)) => {
                let name = environment.name.clone();
                self.ask(
                    &format!("Delete the environment “{name}”?"),
                    &format!(
                        "The data of every app in it is deleted: {}. Installed apps are not touched. This cannot be undone.",
                        usage_text(environment.usage)
                    ),
                    ("Delete", "Cancel"),
                    Job::ResetEnvironment(name),
                );
            }
            Some(Target::RemoveAccount(account)) => {
                let account_type = account.account_type.clone();
                let name = account.name.clone();
                self.ask(
                    &format!("Remove the account “{name}”?"),
                    &format!(
                        "The account ({account_type}) and its encrypted credentials will be removed from Aether. This cannot be undone."
                    ),
                    ("Remove", "Cancel"),
                    Job::RemoveAccount { account_type, name },
                );
            }
            Some(Target::RevokeAccount { account, package }) => {
                let content = self.ivars().content.borrow();
                let app = content.app(package).map_or(&**package, App::name);
                self.ask(
                    &format!("Remove the access of “{app}” to “{}”?", account.name),
                    "The app asks you again the next time it wants to sign in with this account. The account stays in Aether.",
                    ("Remove Access", "Cancel"),
                    Job::RevokeAccount {
                        account: Arc::clone(account),
                        package: package.clone(),
                    },
                );
            }
            Some(Target::SetMicrog(true)) => {
                self.ask(
                    "Ativar compatibilidade de assinatura para o microG?",
                    MICROG_WARNING,
                    ("Ativar mesmo assim", "Cancelar"),
                    Job::SetMicrog(true),
                );
            }
            Some(Target::SetMicrog(false)) => {
                self.request(Job::SetMicrog(false));
            }
            _ => (),
        }
    }

    /// Return never confirms. Escape cancels.
    pub(super) fn ask(&self, question: &str, details: &str, (verb, leave): (&str, &str), job: Job) {
        let alert = NSAlert::new(self.mtm());
        alert.setAlertStyle(NSAlertStyle::Warning);
        alert.setMessageText(&NSString::from_str(question));
        alert.setInformativeText(&NSString::from_str(details));
        let confirm = alert.addButtonWithTitle(&NSString::from_str(verb));
        confirm.setHasDestructiveAction(true);
        confirm.setKeyEquivalent(ns_string!(""));
        let leave = alert.addButtonWithTitle(&NSString::from_str(leave));
        leave.setKeyEquivalent(ns_string!("\u{1b}"));
        let jobs = self.ivars().jobs.clone();
        let job = Cell::new(Some(job));
        let answered = RcBlock::new(move |answer: NSModalResponse| {
            if answer == NSAlertFirstButtonReturn
                && let Some(job) = job.take()
            {
                let _ = jobs.send(job);
            }
        });
        alert.beginSheetModalForWindow_completionHandler(&self.parts().window, Some(&answered));
    }

    pub(super) fn refused(&self, what: &str, why: &str) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(what));
        alert.setInformativeText(&NSString::from_str(why));
        alert.beginSheetModalForWindow_completionHandler(&self.parts().window, None);
    }

    /// Open or close, clear and uninstall, over what the CLI last answered.
    fn manage(&self, app: &App, installation: &Installation) -> Retained<NSView> {
        let mtm = self.mtm();
        let package = &app.package;
        let run = if installation.open {
            let target = Target::Stop(package.clone());
            let button = self.button("Close App", &format!("Close {}", app.name()), Some(target));
            row(None, "Open now", &[], Some(&button), mtm)
        } else if installation.serving {
            let target = Target::Stop(package.clone());
            let button = self.button("Stop", &format!("Stop {}", app.name()), Some(target));
            let details = "Another app is using it, without a window".into();
            row(
                None,
                "In use by another app",
                &[details],
                Some(&button),
                mtm,
            )
        } else {
            let target = installation
                .launcher
                .clone()
                .filter(|_| installation.complete)
                .map(Target::Launch);
            let last = match installation.opened_at {
                Some(at) => format!("Last opened {}", date_text(at)),
                None => "Never opened".into(),
            };
            let button = self.button("Open", &format!("Open {}", app.name()), target);
            row(None, "Not open", &[last], Some(&button), mtm)
        };
        let lose = |loss: Loss, title: &str, used: Usage, possible: bool| {
            let details = if installation.open {
                "Close the app first".into()
            } else {
                usage_text(used)
            };
            let target = (possible && !installation.open).then(|| Target::Lose {
                loss,
                package: package.clone(),
            });
            let button = self.button(
                &format!("{}…", loss.verb()),
                &format!("{} {}", loss.verb(), app.name()),
                target,
            );
            row(None, title, &[details], Some(&button), mtm)
        };
        let window = installation.window.map(|[width, height]| {
            // An open window leaves its size again when it closes.
            let target = (!installation.open).then(|| Target::ResetWindow(package.clone()));
            let name = format!("Reset the window size of {}", app.name());
            let button = self.button("Reset", &name, target);
            let details = format!("Opens at {width} × {height}, as you left it");
            row(None, "Window size", &[details], Some(&button), mtm)
        });
        let mut rows = vec![
            run,
            lose(
                Loss::ClearData,
                "App data",
                installation.data,
                installation.complete && installation.data.files > 0,
            ),
            lose(Loss::Uninstall, "App", installation.app, true),
        ];
        rows.extend(window);
        card(&rows, mtm)
    }

    fn profile_card(&self, app: &App) -> Retained<NSView> {
        use ProfileAction::*;
        let mtm = self.mtm();
        let panel = self.ivars().profile.borrow();
        // Tags live only on the main thread. Keep one identity for this draw
        // so a delayed click can be checked against the current page. Pending
        // requests have no enabled targets and need no package allocation.
        let mut identity: Option<Rc<str>> = None;
        let mut rows = Vec::new();
        for (action, title, button, detail) in [
            (Status, "Next launch profile", "Check", panel.description()),
            (
                Aggregate,
                "Aggregate profile",
                "Arm",
                "Collect totals on the next launch.",
            ),
            (
                Detailed,
                "Detailed profile",
                "Arm",
                "Collect more detail on the next launch with additional overhead.",
            ),
            (
                Cancel,
                "Scheduled profile",
                "Cancel",
                "Leave the current session unchanged.",
            ),
        ] {
            let enabled = panel.permits(action);
            if !enabled && action != Status {
                continue;
            }
            let button = self.button(
                button,
                &format!("{button} {title} for {}", app.name()),
                enabled.then(|| {
                    let package = identity.get_or_insert_with(|| Rc::from(app.package.as_str()));
                    Target::Profile(Rc::clone(package), action)
                }),
            );
            rows.push(row(None, title, &[detail.to_owned()], Some(&button), mtm));
        }
        card(&rows, mtm)
    }

    pub(super) fn app_page(&self, app: &App) -> Vec<(Retained<NSView>, f64)> {
        let mtm = self.mtm();
        let title = label(app.name(), 15.0, true, Tone::Primary, mtm);
        let mut views = vec![
            (picture(app.icon.as_deref(), 64.0, mtm), 10.0),
            (Retained::into_super(Retained::into_super(title)), 4.0),
            (self.text(&app.package, 12.0), 20.0),
        ];
        if let Some(installation) = &app.installation {
            if !installation.complete {
                let text =
                    "This installation is not complete. Uninstall it, or install the app again.";
                views.push((self.text(text, 12.0), 12.0));
            }
            views.push((self.manage(app, installation), 20.0));
            if installation.complete {
                views.push((self.profile_card(app), 20.0));
            }
        }
        match &app.permissions {
            Err(error) => views.push((
                self.text(&format!("Permissions unavailable: {error}"), 12.0),
                20.0,
            )),
            Ok(permissions) if permissions.is_empty() => views.push((
                self.text("This app does not ask for any permission.", 12.0),
                20.0,
            )),
            Ok(_) => {
                let rows: Vec<_> = app
                    .categories()
                    .into_iter()
                    .filter_map(|category| {
                        Some(row(
                            Some(&tile(&category.look(), 24.0, mtm)),
                            category.look().title,
                            &app.details(category),
                            Some(&self.menu(app, category, app.choice(category)?)),
                            mtm,
                        ))
                    })
                    .collect();
                views.push(self.effect());
                views.push((card(&rows, mtm), 20.0));
            }
        }
        let facts = [
            ("Version", app.version.clone()),
            (
                "Built for",
                app.target_sdk
                    .as_ref()
                    .map(|sdk| format!("Android API {sdk}")),
            ),
            ("App package", app.apk_size.map(size_text)),
            (
                "Installed",
                app.installation
                    .as_ref()
                    .and_then(|i| i.installed_at)
                    .map(date_text),
            ),
            (
                "Signed by",
                app.installation
                    .as_ref()
                    .filter(|i| !i.signers.is_empty())
                    .map(|i| {
                        let short = |s: &String| s.chars().take(16).collect::<String>();
                        i.signers.iter().map(short).collect::<Vec<_>>().join(", ")
                    }),
            ),
        ];
        views.push((self.facts(facts), 0.0));
        views
    }
}
