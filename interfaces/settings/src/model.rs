//! What the window shows, without AppKit: sections, permission categories, the
//! state of a choice, search and navigation history.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Network,
    Display,
    Sound,
    Notifications,
    General,
    Apps,
    Storage,
    Privacy,
    Accounts,
    Microg,
    Developer,
    About,
}

/// How a section looks in the sidebar and in its own header.
pub struct Look {
    pub title: &'static str,
    /// An SF Symbol name.
    pub symbol: &'static str,
    pub color: u32,
}

const GRAY: u32 = 0x8E8E93;
const BLUE: u32 = 0x0A84FF;

impl Section {
    pub const GROUPS: [&'static [Self]; 3] = [
        &[
            Self::Network,
            Self::Display,
            Self::Sound,
            Self::Notifications,
        ],
        &[Self::General, Self::Apps, Self::Storage, Self::Privacy],
        &[Self::Accounts, Self::Microg, Self::Developer, Self::About],
    ];

    pub fn look(self) -> Look {
        let (title, symbol, color) = match self {
            Self::Network => ("Network", "globe", BLUE),
            Self::Display => ("Display", "display", 0x30B0C7),
            Self::Sound => ("Sound", "speaker.wave.2.fill", 0xFF2D55),
            Self::Notifications => ("Notifications", "bell.fill", 0xFF3B30),
            Self::General => ("General", "gearshape.fill", GRAY),
            Self::Apps => ("Apps", "square.grid.2x2.fill", 0x5856D6),
            Self::Storage => ("Storage", "internaldrive.fill", GRAY),
            Self::Privacy => ("Privacy & Security", "hand.raised.fill", BLUE),
            Self::Accounts => ("Accounts", "person.fill", BLUE),
            Self::Microg => ("microG", "checkmark.shield.fill", 0xFF9500),
            Self::Developer => ("Developer Options", "hammer.fill", 0x636366),
            Self::About => ("About", "info.circle.fill", GRAY),
        };
        Look {
            title,
            symbol,
            color,
        }
    }

    /// Why the section has nothing to show, for those without a source of real
    /// data in Aether. The task keeps the matrix (AET-182).
    pub fn unavailable(self) -> Option<&'static str> {
        Some(match self {
            Self::Network => {
                "Aether does not publish the network state of Android apps, and there is no per-app network control."
            }
            Self::Sound => {
                "Aether does not have audio volume or routing controls for Android apps."
            }
            Self::General => {
                "Language, date and keyboard come from the Mac. Aether has no separate values to change."
            }
            Self::Accounts
            | Self::Microg
            | Self::Display
            | Self::Developer
            | Self::Notifications
            | Self::Apps
            | Self::Storage
            | Self::Privacy
            | Self::About => return None,
        })
    }
}

/// Permission groups as Android 15 r1 shows them. The manifest of the platform
/// leaves the group undefined: the mapping is code of the PermissionController
/// (`PermissionMapping.kt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Location,
    Calendar,
    Contacts,
    Photos,
    Audio,
    Files,
    AllFiles,
    InstallPackages,
    /// The store role of ADR 117: its installs still ask the user.
    StoreRole,
    BatteryOptimization,
    Camera,
    Microphone,
    Nearby,
    Phone,
    CallLog,
    Messages,
    Sensors,
    Activity,
    Notifications,
    Alarms,
    /// Permissions that apps define themselves, or that the table misses.
    Other,
}

impl Category {
    pub const ALL: [Self; 21] = [
        Self::Location,
        Self::Calendar,
        Self::Contacts,
        Self::Photos,
        Self::Audio,
        Self::Files,
        Self::AllFiles,
        Self::InstallPackages,
        Self::StoreRole,
        Self::BatteryOptimization,
        Self::Camera,
        Self::Microphone,
        Self::Nearby,
        Self::Phone,
        Self::CallLog,
        Self::Messages,
        Self::Sensors,
        Self::Activity,
        Self::Notifications,
        Self::Alarms,
        Self::Other,
    ];

    /// The privacy overview counts apps, including those that only request
    /// background access. The choice for a particular app is a separate query.
    /// Keys use the contiguous Category discriminants, independent of the
    /// display order in ALL. Neither array grows with the permission list.
    pub fn app_counts(apps: &[App]) -> [usize; Self::ALL.len()] {
        let mut counts = [0; Self::ALL.len()];
        for app in apps {
            let Ok(permissions) = &app.permissions else {
                continue;
            };
            let mut seen = [false; Self::ALL.len()];
            for name in permissions.keys() {
                let index = Self::of(name) as usize;
                if !seen[index] {
                    counts[index] += 1;
                    seen[index] = true;
                }
            }
        }
        counts
    }

    pub fn of(permission: &str) -> Self {
        let Some(name) = permission.strip_prefix("android.permission.") else {
            return if permission == "com.android.voicemail.permission.ADD_VOICEMAIL" {
                Self::Phone
            } else {
                Self::Other
            };
        };
        match name {
            "ACCESS_FINE_LOCATION" | "ACCESS_COARSE_LOCATION" | "ACCESS_BACKGROUND_LOCATION" => {
                Self::Location
            }
            "READ_CALENDAR" | "WRITE_CALENDAR" => Self::Calendar,
            "READ_CONTACTS" | "WRITE_CONTACTS" | "GET_ACCOUNTS" => Self::Contacts,
            "READ_MEDIA_IMAGES"
            | "READ_MEDIA_VIDEO"
            | "READ_MEDIA_VISUAL_USER_SELECTED"
            | "ACCESS_MEDIA_LOCATION" => Self::Photos,
            "READ_MEDIA_AUDIO" => Self::Audio,
            "READ_EXTERNAL_STORAGE" | "WRITE_EXTERNAL_STORAGE" => Self::Files,
            "MANAGE_EXTERNAL_STORAGE" => Self::AllFiles,
            "REQUEST_INSTALL_PACKAGES" => Self::InstallPackages,
            "INSTALL_PACKAGES" => Self::StoreRole,
            "REQUEST_IGNORE_BATTERY_OPTIMIZATIONS" => Self::BatteryOptimization,
            "CAMERA" | "BACKGROUND_CAMERA" => Self::Camera,
            "RECORD_AUDIO" | "RECORD_BACKGROUND_AUDIO" => Self::Microphone,
            "BLUETOOTH_ADVERTISE"
            | "BLUETOOTH_CONNECT"
            | "BLUETOOTH_SCAN"
            | "UWB_RANGING"
            | "NEARBY_WIFI_DEVICES" => Self::Nearby,
            "READ_PHONE_STATE" | "READ_PHONE_NUMBERS" | "CALL_PHONE" | "USE_SIP"
            | "ANSWER_PHONE_CALLS" | "ACCEPT_HANDOVER" => Self::Phone,
            "READ_CALL_LOG" | "WRITE_CALL_LOG" | "PROCESS_OUTGOING_CALLS" => Self::CallLog,
            "SEND_SMS"
            | "RECEIVE_SMS"
            | "READ_SMS"
            | "RECEIVE_MMS"
            | "RECEIVE_WAP_PUSH"
            | "READ_CELL_BROADCASTS" => Self::Messages,
            "BODY_SENSORS" | "BODY_SENSORS_BACKGROUND" => Self::Sensors,
            "ACTIVITY_RECOGNITION" => Self::Activity,
            "POST_NOTIFICATIONS" => Self::Notifications,
            "SCHEDULE_EXACT_ALARM" => Self::Alarms,
            _ => Self::Other,
        }
    }

    pub fn look(self) -> Look {
        let (title, symbol, color) = match self {
            Self::Location => ("Location", "location.fill", BLUE),
            Self::Calendar => ("Calendar", "calendar", 0xFF3B30),
            Self::Contacts => ("Contacts", "person.crop.circle.fill", 0xA2845E),
            Self::Photos => ("Photos and Videos", "photo.on.rectangle.fill", BLUE),
            Self::Audio => ("Music and Audio", "music.note", 0xFF2D55),
            Self::Files => ("Files", "folder.fill", BLUE),
            Self::AllFiles => ("All Files", "externaldrive.fill", BLUE),
            Self::InstallPackages => (
                "Instalar apps desconhecidos",
                "square.and.arrow.down.on.square.fill",
                0xFF9500,
            ),
            Self::StoreRole => ("App Stores", "bag.fill", BLUE),
            Self::BatteryOptimization => (
                "Otimização de bateria",
                "battery.100.bolt",
                0x34C759,
            ),
            Self::Camera => ("Camera", "camera.fill", 0x636366),
            Self::Microphone => ("Microphone", "mic.fill", 0xFF9500),
            Self::Nearby => ("Nearby Devices", "dot.radiowaves.left.and.right", BLUE),
            Self::Phone => ("Phone", "phone.fill", 0x34C759),
            Self::CallLog => ("Call Logs", "phone.badge.clock.fill", 0x34C759),
            Self::Messages => ("SMS", "message.fill", 0x34C759),
            Self::Sensors => ("Body Sensors", "heart.fill", 0xFF2D55),
            Self::Activity => ("Physical Activity", "figure.walk", 0xFF9500),
            Self::Notifications => ("Notifications", "bell.fill", 0xFF3B30),
            Self::Alarms => ("Alarms and Reminders", "alarm.fill", 0xFF9500),
            Self::Other => ("Other Permissions", "ellipsis.circle.fill", GRAY),
        };
        Look {
            title,
            symbol,
            color,
        }
    }

    /// What the apps in the list asked for, as the end of a sentence.
    pub fn purpose(self) -> &'static str {
        match self {
            Self::Location => "use the location of this Mac",
            Self::Calendar => "use calendars and events",
            Self::Contacts => "use contacts and account names",
            Self::Photos => "see photos and videos in Aether's shared media",
            Self::Audio => "hear music and audio in Aether's shared media",
            Self::Files => "use files in Aether's shared storage",
            Self::AllFiles => "read and change every shared file",
            Self::InstallPackages => "instalar apps desconhecidos (permitir desta fonte)",
            Self::StoreRole => "act as a store. You confirm every new app in Aether Installer",
            Self::BatteryOptimization => "ignorar otimizações de bateria (sem restrições)",
            Self::Camera => "take pictures and record video",
            Self::Microphone => "record audio",
            Self::Nearby => "find and connect to nearby devices",
            Self::Phone => "make and manage phone calls",
            Self::CallLog => "read and write the call log",
            Self::Messages => "send and read SMS messages",
            Self::Sensors => "read body sensors such as heart rate",
            Self::Activity => "recognize physical activity",
            Self::Notifications => "send notifications",
            Self::Alarms => "set alarms for an exact time",
            Self::Other => "use permissions defined by another app",
        }
    }

    /// What happens while the user has not chosen. Android gives no prompt
    /// for the special accesses: they are only changed in settings.
    pub fn unset(self) -> &'static str {
        match self {
            Self::AllFiles | Self::Alarms | Self::InstallPackages | Self::StoreRole | Self::BatteryOptimization => {
                "Apps can't ask for this in a prompt. Choose for each app here."
            }
            _ => "Aether asks you when the app requests access.",
        }
    }
}

/// Android asks for background access separately, after foreground access.
fn background(permission: &str) -> bool {
    matches!(
        permission.rsplit('.').next(),
        Some(
            "ACCESS_BACKGROUND_LOCATION"
                | "BODY_SENSORS_BACKGROUND"
                | "BACKGROUND_CAMERA"
                | "RECORD_BACKGROUND_AUDIO"
        )
    )
}

/// The shape of the first window of an app that accepts both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowShape {
    Wide,
    Tall,
}

impl WindowShape {
    pub const ALL: [Self; 2] = [Self::Wide, Self::Tall];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wide => "16:9",
            Self::Tall => "9:16",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        Self::ALL.into_iter().find(|shape| shape.as_str() == raw)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsEngine {
    Legacy,
    Zephyr,
}

impl GraphicsEngine {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Legacy => "legacy",
            Self::Zephyr => "zephyr",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Legacy => "Legacy",
            Self::Zephyr => "Zephyr",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "legacy" => Some(Self::Legacy),
            "zephyr" => Some(Self::Zephyr),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// The state of one category for one app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The user never answered.
    Unset,
    Allow,
    Deny,
    /// The recorded answers of the group differ. Shown, never written.
    Mixed,
}

/// What a part of an installation takes on disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileAction {
    Status,
    Aggregate,
    Detailed,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileState {
    Off,
    Aggregate,
    Detailed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileRequest {
    id: u64,
    pub package: String,
    pub action: ProfileAction,
}

/// A single app page owns the observation. Returning to the same package
/// after a refresh must never revive an earlier worker reply.
#[derive(Default)]
pub struct ProfilePanel {
    serial: u64,
    pending: Option<ProfileRequest>,
    observed: Option<Result<ProfileState, ()>>,
}

impl ProfilePanel {
    pub fn invalidate(&mut self) {
        self.pending = None;
        self.observed = None;
    }

    pub fn permits(&self, action: ProfileAction) -> bool {
        if self.pending.is_some() {
            return false;
        }
        match (action, self.observed) {
            (ProfileAction::Status, _) => true,
            (ProfileAction::Aggregate, Some(Ok(state))) => state != ProfileState::Aggregate,
            (ProfileAction::Detailed, Some(Ok(state))) => state != ProfileState::Detailed,
            (ProfileAction::Cancel, Some(Ok(state))) => state != ProfileState::Off,
            _ => false,
        }
    }

    pub fn begin(&mut self, package: &str, action: ProfileAction) -> Option<ProfileRequest> {
        if !self.permits(action) {
            return None;
        }
        self.serial = self.serial.checked_add(1)?;
        let request = ProfileRequest {
            id: self.serial,
            package: package.to_owned(),
            action,
        };
        self.pending = Some(request.clone());
        Some(request)
    }

    pub fn finish(&mut self, request: &ProfileRequest, result: Result<ProfileState, ()>) -> bool {
        if self.pending.as_ref() != Some(request) {
            return false;
        }
        self.pending = None;
        self.observed = Some(result);
        true
    }

    pub fn description(&self) -> &'static str {
        if self.pending.is_some() {
            return "Waiting for Aether…";
        }
        match self.observed {
            None => "Check whether the next launch will be profiled.",
            Some(Err(())) => "Status unavailable. This command may be unsupported or refused. Check again before making changes.",
            Some(Ok(ProfileState::Off)) => "Last checked: Off",
            Some(Ok(ProfileState::Aggregate)) => "Last checked: Aggregate",
            Some(Ok(ProfileState::Detailed)) => "Last checked: Detailed",
        }
    }
}

/// The installation as `aether list installed` describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    pub complete: bool,
    pub open: bool,
    /// It runs without a window, only for other apps that use it.
    pub serving: bool,
    pub app: Usage,
    pub data: Usage,
    /// Seconds since 1970.
    pub installed_at: Option<u64>,
    pub opened_at: Option<u64>,
    /// The size its window was left in, or `None` for the initial one.
    pub window: Option<[u64; 2]>,
    pub signers: Vec<String>,
    pub launcher: Option<String>,
}

/// A development environment, apart from the installed apps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Environment {
    pub name: String,
    pub usage: Usage,
}

/// Public metadata of a local Android account (`aether accounts list --json`).
/// Never carries passwords or auth tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub account_type: String,
    pub name: String,
    pub owner: String,
    /// The other apps that the user lets have its tokens, each one once.
    pub allowed: Vec<String>,
}

/// Stable input to a queued account action after the page has been rebuilt.
/// Neither the display owner nor the complete grant list identifies a request.
pub struct AccountIdentity {
    pub account_type: String,
    pub name: String,
}

/// The operations that delete data. Each one shows what goes before it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loss {
    Uninstall,
    ClearData,
}

impl Loss {
    pub fn command(self) -> &'static str {
        match self {
            Self::Uninstall => "uninstall",
            Self::ClearData => "reset",
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Self::Uninstall => "Uninstall",
            Self::ClearData => "Clear Data",
        }
    }
}

/// The answer of `--preview`, read right before the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub open: bool,
    pub app: Option<Usage>,
    pub data: Usage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub package: String,
    pub label: Option<String>,
    pub version: Option<String>,
    pub target_sdk: Option<String>,
    pub apk_size: Option<u64>,
    pub icon: Option<Vec<u8>>,
    /// macOS refuses its notifications, as its launcher last saw.
    pub notices_blocked: bool,
    /// The runtime permissions, or why Aether could not work them out.
    pub permissions: Result<BTreeMap<String, Option<Decision>>, String>,
    pub installation: Option<Installation>,
}

impl App {
    pub fn name(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.package)
    }

    fn requested(&self, category: Category) -> impl Iterator<Item = (&str, Option<Decision>)> {
        self.permissions
            .iter()
            .flatten()
            .map(|(name, decision)| (name.as_str(), *decision))
            .filter(move |(name, _)| Category::of(name) == category)
    }

    pub fn categories(&self) -> Vec<Category> {
        Category::ALL
            .into_iter()
            .filter(|&category| self.requested(category).next().is_some())
            .collect()
    }

    /// `None` when the app does not ask for the category.
    pub fn choice(&self, category: Category) -> Option<Choice> {
        let mut all: Vec<_> = self.requested(category).collect();
        if all.iter().any(|(name, _)| !background(name)) {
            all.retain(|(name, _)| !background(name));
        }
        let first = all.first()?.1;
        Some(if all.iter().any(|(_, decision)| *decision != first) {
            Choice::Mixed
        } else {
            match first {
                None => Choice::Unset,
                Some(Decision::Allow) => Choice::Allow,
                Some(Decision::Deny) => Choice::Deny,
            }
        })
    }

    /// The permissions one answer covers. Allowing leaves background access
    /// undecided, because Android asks for it on its own.
    pub fn affected(&self, category: Category, decision: Option<Decision>) -> Vec<String> {
        let names: Vec<_> = self.requested(category).map(|(name, _)| name).collect();
        let foreground = names.iter().any(|name| !background(name));
        names
            .into_iter()
            .filter(|name| decision != Some(Decision::Allow) || !foreground || !background(name))
            .map(str::to_owned)
            .collect()
    }

    /// Whether the answer takes back an access. Android ends the process then.
    pub fn revokes(&self, category: Category, decision: Option<Decision>) -> bool {
        decision != Some(Decision::Allow)
            && self
                .requested(category)
                .any(|(_, now)| now == Some(Decision::Allow))
    }

    /// What the choice covers, and what overrides it.
    pub fn details(&self, category: Category) -> Vec<String> {
        let mut all = vec![self.summary(category)];
        if category == Category::Notifications && self.notices_blocked {
            all.push(
                "Turned off for this app in System Settings, Notifications. Nothing appears until you allow it there and open the app again."
                    .into(),
            );
        }
        all
    }

    /// The exact requests, in place of an access history nobody records.
    fn summary(&self, category: Category) -> String {
        let names: Vec<_> = self
            .requested(category)
            .map(|(name, _)| match name.strip_prefix("android.permission.") {
                Some(short) => plain(short),
                None => name.to_owned(),
            })
            .collect();
        format!("Asks for: {}", names.join(", "))
    }
}

/// A platform permission in words, or its own name in lower case.
fn plain(name: &str) -> String {
    match name {
        "ACCESS_FINE_LOCATION" => "precise location",
        "ACCESS_COARSE_LOCATION" => "approximate location",
        "ACCESS_BACKGROUND_LOCATION" => "location in the background",
        "READ_MEDIA_IMAGES" => "photos",
        "READ_MEDIA_VIDEO" => "videos",
        "READ_MEDIA_AUDIO" => "audio files",
        "READ_MEDIA_VISUAL_USER_SELECTED" => "selected photos and videos",
        "ACCESS_MEDIA_LOCATION" => "location stored in photos",
        "READ_EXTERNAL_STORAGE" => "read shared storage",
        "WRITE_EXTERNAL_STORAGE" => "write to shared storage",
        "MANAGE_EXTERNAL_STORAGE" => "all files",
        "REQUEST_INSTALL_PACKAGES" => "permitir desta fonte",
        "INSTALL_PACKAGES" => "act as an app store",
        "POST_NOTIFICATIONS" => "send notifications",
        "SCHEDULE_EXACT_ALARM" => "exact alarms",
        "GET_ACCOUNTS" => "account names",
        other => return other.to_lowercase().replace('_', " "),
    }
    .into()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Section(Section),
    Category(Category),
    App(String),
}

impl Page {
    /// The sidebar entry that stays selected while the page is open.
    pub fn section(&self) -> Section {
        match self {
            Self::Section(section) => *section,
            Self::Category(_) => Section::Privacy,
            Self::App(_) => Section::Apps,
        }
    }
}

/// Browser-like history. Visiting drops what was ahead.
pub struct History {
    pages: Vec<Page>,
    at: usize,
}

impl History {
    pub fn new(page: Page) -> Self {
        Self {
            pages: vec![page],
            at: 0,
        }
    }

    pub fn current(&self) -> &Page {
        &self.pages[self.at]
    }

    pub fn visit(&mut self, page: Page) {
        if *self.current() != page {
            self.pages.truncate(self.at + 1);
            self.pages.push(page);
            self.at += 1;
        }
    }

    pub fn can_go(&self, forward: bool) -> bool {
        if forward {
            self.at + 1 < self.pages.len()
        } else {
            self.at > 0
        }
    }

    pub fn go(&mut self, forward: bool) -> bool {
        let can = self.can_go(forward);
        if can {
            self.at = if forward { self.at + 1 } else { self.at - 1 };
        }
        can
    }
}

/// One line of the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Identity,
    Gap,
    Page(Page),
    NoResults,
}

pub fn sidebar(query: &str, apps: &[App]) -> Vec<Row> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        let mut rows = vec![Row::Identity];
        for group in Section::GROUPS {
            rows.push(Row::Gap);
            rows.extend(group.iter().map(|&s| Row::Page(Page::Section(s))));
        }
        return rows;
    }
    let found = |text: &str| text.to_lowercase().contains(&query);
    let sections = Section::GROUPS
        .into_iter()
        .flatten()
        .filter(|section| found(section.look().title))
        .map(|&section| Page::Section(section));
    // Notifications already is a section with the same page.
    let categories = Category::ALL
        .into_iter()
        .filter(|&category| category != Category::Notifications && found(category.look().title))
        .map(Page::Category);
    let apps = apps
        .iter()
        .filter(|app| found(app.name()) || found(&app.package))
        .map(|app| Page::App(app.package.clone()));
    let rows: Vec<_> = sections
        .chain(categories)
        .chain(apps)
        .map(Row::Page)
        .collect();
    if rows.is_empty() {
        vec![Row::NoResults]
    } else {
        rows
    }
}

/// `aether-settings://app/<package>`, the address the runtime opens for "Go to
/// Settings". It only navigates. Anything else is ignored.
pub fn link(url: &str) -> Option<Page> {
    let package = url.strip_prefix("aether-settings://app/")?;
    let part = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_alphabetic())
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    (package.len() <= 230 && package.contains('.') && package.split('.').all(part))
        .then(|| Page::App(package.to_owned()))
}

#[cfg(test)]
pub fn sample(package: &str, label: &str, permissions: &[(&str, Option<Decision>)]) -> App {
    App {
        package: package.into(),
        label: Some(label.into()),
        version: None,
        target_sdk: None,
        apk_size: None,
        icon: None,
        notices_blocked: false,
        permissions: Ok(permissions
            .iter()
            .map(|(name, decision)| (format!("android.permission.{name}"), *decision))
            .collect()),
        installation: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::{Allow, Deny};

    #[test]
    fn a_group_is_decided_only_when_all_its_answers_agree() {
        let choice = |images, video| {
            sample(
                "a.b",
                "A",
                &[("READ_MEDIA_IMAGES", images), ("READ_MEDIA_VIDEO", video)],
            )
            .choice(Category::Photos)
        };
        assert_eq!(choice(None, None), Some(Choice::Unset));
        assert_eq!(choice(Some(Allow), Some(Allow)), Some(Choice::Allow));
        assert_eq!(choice(Some(Deny), Some(Deny)), Some(Choice::Deny));
        assert_eq!(choice(Some(Allow), Some(Deny)), Some(Choice::Mixed));
        assert_eq!(choice(Some(Allow), None), Some(Choice::Mixed));
        assert_eq!(sample("a.b", "A", &[]).choice(Category::Photos), None);
    }

    #[test]
    fn allowing_never_extends_to_background_access() {
        let app = sample(
            "a.b",
            "A",
            &[
                ("ACCESS_FINE_LOCATION", Some(Allow)),
                ("ACCESS_BACKGROUND_LOCATION", None),
            ],
        );
        let fine = "android.permission.ACCESS_FINE_LOCATION";
        assert_eq!(app.affected(Category::Location, Some(Allow)), [fine]);
        assert_eq!(app.affected(Category::Location, Some(Deny)).len(), 2);
        assert_eq!(app.affected(Category::Location, None).len(), 2);
        assert_eq!(app.choice(Category::Location), Some(Choice::Allow));
        // Alone, the background permission is what the user decides.
        let alone = sample("a.b", "A", &[("ACCESS_BACKGROUND_LOCATION", None)]);
        assert_eq!(alone.affected(Category::Location, Some(Allow)).len(), 1);
        assert_eq!(alone.choice(Category::Location), Some(Choice::Unset));
    }

    #[test]
    fn unknown_permissions_stay_visible_under_their_full_name() {
        assert_eq!(
            Category::of("org.example.permission.CAMERA"),
            Category::Other
        );
        assert_eq!(Category::of("android.permission.NEW_ONE"), Category::Other);
        let mut app = sample("a.b", "A", &[]);
        app.permissions = Ok([("org.example.SHARE".to_owned(), None)].into());
        assert_eq!(app.categories(), [Category::Other]);
        assert_eq!(app.summary(Category::Other), "Asks for: org.example.SHARE");
        let mut app = sample(
            "a.b",
            "A",
            &[("POST_NOTIFICATIONS", None), ("CAMERA", None)],
        );
        assert_eq!(app.details(Category::Notifications).len(), 1);
        app.notices_blocked = true;
        assert_eq!(app.details(Category::Camera).len(), 1);
        assert!(app.details(Category::Notifications)[1].contains("System Settings"));
        app.permissions = Err("sdk".into());
        assert!(app.categories().is_empty());
    }

    #[test]
    fn history_moves_like_a_browser() {
        let page = |c| Page::Category(c);
        let mut history = History::new(Page::Section(Section::Privacy));
        assert!(!history.go(false) && !history.go(true));
        history.visit(page(Category::Photos));
        history.visit(page(Category::Photos));
        assert!(history.go(false) && !history.can_go(false));
        assert_eq!(*history.current(), Page::Section(Section::Privacy));
        assert!(history.go(true));
        history.go(false);
        history.visit(page(Category::Camera));
        assert!(!history.can_go(true));
        assert_eq!(*history.current(), page(Category::Camera));
    }

    #[test]
    fn search_covers_sections_categories_and_apps() {
        let apps = [sample("org.example.gallery", "Gallery", &[])];
        assert_eq!(
            sidebar("PHOTO", &apps),
            [Row::Page(Page::Category(Category::Photos))]
        );
        assert_eq!(
            sidebar(" example ", &apps),
            [Row::Page(Page::App("org.example.gallery".into()))]
        );
        assert_eq!(sidebar("notifications", &apps).len(), 1);
        assert_eq!(sidebar("zzz", &apps), [Row::NoResults]);
        let all = sidebar("", &apps);
        assert_eq!(all[0], Row::Identity);
        assert_eq!(all.iter().filter(|r| matches!(r, Row::Page(_))).count(), 12);
    }

    #[test]
    fn links_only_open_a_well_formed_package() {
        assert_eq!(
            link("aether-settings://app/org.example_1.a"),
            Some(Page::App("org.example_1.a".into()))
        );
        for bad in [
            "aether-settings://app/",
            "aether-settings://app/one",
            "aether-settings://app/a..b",
            "aether-settings://app/a.b/c",
            "aether-settings://app/a.b?allow=1",
            "aether-settings://allow/a.b",
            "https://app/a.b",
        ] {
            assert_eq!(link(bad), None, "{bad}");
        }
    }

    #[test]
    fn install_packages_special_access_is_exposed() {
        let cat = Category::of("android.permission.REQUEST_INSTALL_PACKAGES");
        assert_eq!(cat, Category::InstallPackages);
        assert_eq!(cat.look().title, "Instalar apps desconhecidos");
        let app = sample(
            "org.example.store",
            "Store",
            &[("REQUEST_INSTALL_PACKAGES", None)],
        );
        assert_eq!(app.categories(), [Category::InstallPackages]);
        assert!(app.summary(Category::InstallPackages).contains("permitir desta fonte"));
    }

    #[test]
    fn the_store_role_is_apart_from_installing_from_a_source() {
        let store = sample("org.example.store", "Store", &[("INSTALL_PACKAGES", None)]);
        assert_eq!(store.categories(), [Category::StoreRole]);
        assert!(Category::StoreRole.purpose().contains("confirm every new app"));
        assert!(store.summary(Category::StoreRole).contains("act as an app store"));
        assert!(Category::ALL.contains(&Category::StoreRole));
    }

    #[test]
    fn battery_optimization_special_access_is_exposed() {
        let cat = Category::of("android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS");
        assert_eq!(cat, Category::BatteryOptimization);
        assert_eq!(cat.look().title, "Otimização de bateria");
        let app = sample(
            "org.example.sync",
            "Sync",
            &[("REQUEST_IGNORE_BATTERY_OPTIMIZATIONS", None)],
        );
        assert_eq!(app.categories(), [Category::BatteryOptimization]);
        assert!(cat.purpose().contains("sem restrições"));
        assert!(
            app.summary(Category::BatteryOptimization)
                .contains("battery optimizations")
        );
    }

    #[test]
    fn accounts_section_is_available() {
        assert!(Section::Accounts.unavailable().is_none());
        assert!(Section::Microg.unavailable().is_none());
        assert!(Section::Privacy.unavailable().is_none());
        assert!(Section::Network.unavailable().is_some());
    }
}
