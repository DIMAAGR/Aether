//! Single static source of truth for Aether Natural CLI vocabulary.
//! Shared by parser, validation, contextual help, typo suggestions, and
//! shell autocomplete.

pub(crate) const RESERVED_KEYWORDS: &[&str] = &[
    "on", "in", "with", "without", "for", "and", "as", "to", "from", "using", "only", "every",
    "repeat", "repeated", "times",
];

pub(crate) const REGIMES: &[(&str, &str)] = &[
    ("quickcore", "Aether authorities only, without SystemServer"),
    ("hybrid", "SystemServer plus transferred Aether authorities"),
    ("systemserver", "Original SystemServer answers published names"),
];

pub(crate) const DASHBOARD_TABS: &[&str] = &[
    "Overview",
    "Tests",
    "Apps",
    "Performance",
    "Tasks",
    "Logs",
    "Runtime",
];

pub(crate) const TEST_SUITES: &[(&str, &str)] = &[
    ("local", "Local unit, format, and lint checks"),
    ("host", "Host sandbox, custody, reset, and pair checks"),
    ("custody", "Custody and ownership checks"),
    ("baseline", "M00 regression baseline"),
    ("sandbox", "Worker sandbox allowed/denied checks"),
    ("reset", "Volume reset and reactivation checks"),
    ("pair", "Concurrent same-APK sessions"),
    ("graphics", "Native graphics window smoke test"),
    ("visual-install", "Visual install flow checks"),
    ("m06", "M06 differential suite"),
    ("visual", "Visual cohort suite"),
    ("corpus", "Compatibility corpus campaign"),
    ("signatures", "Signature verification campaign"),
];

pub(crate) const PROFILE_FOCUSES: &[(&str, &str)] = &[
    ("all", "Collect every available profiling dimension"),
    ("full", "Alias for all profiling dimensions"),
    ("memory", "Rust heap allocations, vmmap, footprint, and heap"),
    ("cpu", "1 ms CPU sample flame graphs (CLI, ART, ANGLE)"),
    ("startup", "T0->T8 critical startup path and phase timing"),
    ("graphics", "ANGLE, Metal, and SurfaceFlinger activity"),
    ("binder", "Binder IPC calls and offer timings"),
    ("qgk", "QGK activations, leases, pressure, and cache efficiency"),
    ("thread", "Per-process thread counts and CPU stacks"),
    ("allocation", "Exact Rust System allocator stacks and survivors"),
    ("memory-mapping", "vmmap region breakdown and dirty/swapped pages"),
];

pub(crate) const ZOOM_LEVELS: &[u16] = &[100, 125, 150, 200];

/// Explicit unambiguous readable permission aliases -> official Android names.
pub(crate) const PERMISSION_MAP: &[(&str, &str)] = &[
    ("camera", "android.permission.CAMERA"),
    ("microphone", "android.permission.RECORD_AUDIO"),
    ("mic", "android.permission.RECORD_AUDIO"),
    ("audio", "android.permission.RECORD_AUDIO"),
    ("notifications", "android.permission.POST_NOTIFICATIONS"),
    ("notification", "android.permission.POST_NOTIFICATIONS"),
    ("contacts", "android.permission.READ_CONTACTS"),
    ("files", "android.permission.WRITE_EXTERNAL_STORAGE"),
    ("shared storage", "android.permission.WRITE_EXTERNAL_STORAGE"),
    ("write storage", "android.permission.WRITE_EXTERNAL_STORAGE"),
    ("all files", "android.permission.MANAGE_EXTERNAL_STORAGE"),
    (
        "manage all files",
        "android.permission.MANAGE_EXTERNAL_STORAGE",
    ),
    ("location", "android.permission.ACCESS_FINE_LOCATION"),
    ("fine location", "android.permission.ACCESS_FINE_LOCATION"),
    ("coarse location", "android.permission.ACCESS_COARSE_LOCATION"),
    ("bluetooth", "android.permission.BLUETOOTH_CONNECT"),
    ("bluetooth connect", "android.permission.BLUETOOTH_CONNECT"),
    (
        "install packages",
        "android.permission.REQUEST_INSTALL_PACKAGES",
    ),
    ("unknown apps", "android.permission.REQUEST_INSTALL_PACKAGES"),
    ("app store", "android.permission.INSTALL_PACKAGES"),
];

/// Terms intentionally rejected because they map to multiple distinct
/// sensitivity levels in Android.
pub(crate) const AMBIGUOUS_PERMISSIONS: &[(&str, &[&str])] = &[
    (
        "storage",
        &[
            "files (WRITE_EXTERNAL_STORAGE)",
            "all files (MANAGE_EXTERNAL_STORAGE)",
        ],
    ),
    (
        "storage access",
        &[
            "files (WRITE_EXTERNAL_STORAGE)",
            "all files (MANAGE_EXTERNAL_STORAGE)",
        ],
    ),
    (
        "external storage",
        &[
            "files (WRITE_EXTERNAL_STORAGE)",
            "all files (MANAGE_EXTERNAL_STORAGE)",
        ],
    ),
    (
        "media",
        &[
            "files (WRITE_EXTERNAL_STORAGE)",
            "all files (MANAGE_EXTERNAL_STORAGE)",
        ],
    ),
];

pub(crate) const TOP_VERBS: &[(&str, &str)] = &[
    ("run", "Run an Android application"),
    ("open", "Open an installed application or bring it forward"),
    ("stop", "Stop an open application session"),
    ("install", "Install an APK into a managed .aet container"),
    ("uninstall", "Remove an installed application and its data"),
    ("reset", "Clear an application's data or an environment"),
    ("inspect", "Inspect an APK or .aet container statically"),
    ("doctor", "Run static compatibility checks on an APK"),
    ("diagnose", "Alias for doctor"),
    ("resolve", "Resolve an installed app's launcher component"),
    ("check", "Check an APK before installation or review policy"),
    ("verify", "Verify a pending installation"),
    ("profile", "Collect dynamic execution and memory profile"),
    ("benchmark", "Measure uninstrumented T0->T8 startup performance"),
    ("show", "Display apps, permissions, environments, status, or dashboard"),
    ("list", "List apps, permissions, environments, or accounts"),
    ("allow", "Allow an explicit runtime permission for an app"),
    ("deny", "Deny an explicit runtime permission for an app"),
    ("set", "Change a persisted setting such as display zoom"),
    ("enable", "Enable an explicit opt-in capability"),
    ("disable", "Disable an opt-in capability"),
    ("remove", "Remove an account entry"),
    ("permission", "Manage per-app runtime permissions"),
    ("display", "Query or change display zoom, window shape, and graphics"),
    ("microg", "Manage opt-in ADR 104 microG signature compatibility"),
    ("gapps", "Show what a Google apps distribution ZIP contains"),
    ("accounts", "List or remove local account metadata"),
    ("policy", "Review policy decision for an APK operation"),
    ("env", "List or reset named environments"),
    ("dashboard", "Open the terminal monitoring dashboard"),
    ("task", "Record task progress in the dashboard"),
    ("test", "Run validation suites (development builds)"),
    ("call", "Invoke an exported ARM64 ELF function"),
    ("probe", "Run the native ELF/APK probe"),
    ("activity", "Experimental Activity probe launcher"),
    ("completion", "Generate or install shell autocomplete"),
    ("explain", "Explain a natural command without running it"),
    ("help", "Show contextual help and examples"),
];

pub(crate) const RUN_WITH_SUGGESTIONS: &[(&str, &str)] = &[
    ("logs", "Show application logs"),
    ("error logs only", "Show only error logs"),
    ("logs only errors and warnings", "Filter logs to errors and warnings"),
    ("benchmark", "Measure uninstrumented startup performance"),
    ("profiling", "Analyze runtime behavior with tools/profile"),
    ("full profiling", "Collect all profiling dimensions"),
    ("memory profiling", "Analyze heap, vmmap, and footprint"),
    ("cpu profiling", "Sample CPU flame graphs (CLI, ART, ANGLE)"),
    ("startup profiling", "Profile T0->T8 startup path"),
    ("graphics profiling", "Profile ANGLE, Metal, and SurfaceFlinger"),
    ("binder profiling", "Profile Binder IPC and offer timings"),
    ("qgk profiling", "Profile QGK lifecycle and cache efficiency"),
    ("thread profiling", "Profile thread counts and stacks"),
    ("allocation profiling", "Profile exact Rust allocator stacks"),
    ("memory mapping profiling", "Profile vmmap regions"),
    ("full diagnostics", "Deep profiling across all dimensions"),
];

/// Borrow already normalized CLI words. Only ASCII case is significant for
/// matching the vocabulary. Targets and filenames keep their original spelling.
pub(super) fn lower(raw: &str) -> std::borrow::Cow<'_, str> {
    if raw.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(raw.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(raw)
    }
}

/// Resolves a readable permission phrase or raw `android.permission.*` string.
pub(crate) fn resolve_permission(phrase: &str) -> Result<String, String> {
    let trimmed = phrase.trim();
    if trimmed.is_empty() {
        return Err("expected a permission name".into());
    }
    if trimmed.starts_with("android.permission.") {
        return Ok(trimmed.to_owned());
    }
    for (term, options) in AMBIGUOUS_PERMISSIONS {
        if trimmed.eq_ignore_ascii_case(term) {
            return Err(format!(
                "ambiguous permission `{trimmed}`. Choose explicitly: {}",
                options.join(" or ")
            ));
        }
    }
    for (alias, official) in PERMISSION_MAP {
        if trimmed.eq_ignore_ascii_case(alias) {
            return Ok((*official).to_owned());
        }
    }
    Err(format!("unknown permission `{trimmed}`"))
}

/// Parses a duration count + unit (`30 seconds`, `2 minutes`, `10s`, `5m`).
pub(crate) fn parse_duration_unit(value: &str, unit: Option<&str>) -> Option<u32> {
    if let Some(u) = unit {
        let n: u32 = value.parse().ok()?;
        if ["s", "sec", "secs", "second", "seconds"].iter().any(|s| u.eq_ignore_ascii_case(s)) {
            return Some(n);
        }
        if ["m", "min", "mins", "minute", "minutes"].iter().any(|s| u.eq_ignore_ascii_case(s)) {
            return n.checked_mul(60);
        }
        return None;
    }
    if let Some(raw) = value.strip_suffix('s') {
        return raw.parse::<u32>().ok();
    }
    if let Some(raw) = value.strip_suffix('m') {
        return raw.parse::<u32>().ok()?.checked_mul(60);
    }
    None
}

pub(crate) fn canonical_focus(raw: &str) -> Option<&'static str> {
    const FOCUSES: &[(&str, &[&str])] = &[
        ("all", &["full"]),
        ("memory", &["mem"]),
        ("cpu", &[]),
        ("startup", &[]),
        ("graphics", &["gpu"]),
        ("binder", &["ipc"]),
        ("qgk", &[]),
        ("thread", &["threads"]),
        ("allocation", &["allocations", "alloc"]),
        ("memory-mapping", &["memory_mapping", "mapping", "mappings", "vmmap"]),
    ];
    FOCUSES.iter().find_map(|&(name, aliases)| {
        (raw.eq_ignore_ascii_case(name) || aliases.iter().any(|alias| raw.eq_ignore_ascii_case(alias)))
            .then_some(name)
    })
}

pub(crate) fn canonical_tab(raw: &str) -> Option<&'static str> {
    DASHBOARD_TABS
        .iter()
        .copied()
        .find(|t| t.eq_ignore_ascii_case(raw))
}

pub(crate) fn is_keyword(word: &str) -> bool {
    RESERVED_KEYWORDS
        .iter()
        .any(|kw| kw.eq_ignore_ascii_case(word))
}

/// Recognize typed options before a generic explanation can reproduce them.
pub(crate) fn is_extension(flag: &str) -> bool {
    matches!(
        flag,
        "--profile-source"
            | "--trace"
            | "--profile-scope"
            | "--profile-min-duration"
            | "--profile-metrics"
    )
}
