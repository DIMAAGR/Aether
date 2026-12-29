//! Options for `aether run <target> --profile ...` and `aether profile ...`.

use crate::interfaces::cli::natural::vocabulary;
use super::request::Source;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProfileOptions {
    pub(crate) target: String,
    pub(crate) regime: Option<String>,
    pub(crate) focuses: Vec<String>,
    pub(crate) deep: bool,
    pub(crate) export_html: bool,
    pub(crate) export_json: bool,
    pub(crate) out_path: Option<String>,
}

impl ProfileOptions {
    pub(crate) fn parse_run_args(args: &[String]) -> Result<Option<super::ProfileRequest>, String> {
        super::request::canonical(args)
    }

    pub(in crate::interfaces::cli) fn parse_without_extensions(
        args: &[String],
    ) -> Result<Option<super::ProfileRequest>, String> {
        Self::parse_base(args, Source::Lab).map(|options| options.map(super::ProfileRequest::Lab))
    }

    pub(super) fn parse_base(args: &[String], source: Source) -> Result<Option<Self>, String> {
        if !args.iter().any(|a| a == "--profile") {
            return Ok(None);
        }
        let mut target = None;
        let mut regime = None;
        let mut focuses = Vec::new();
        let mut deep = false;
        let mut export_html = false;
        let mut export_json = false;
        let mut out_path = None;
        let mut i = 0usize;
        while i < args.len() {
            match args[i].as_str() {
                "--profile" => i += 1,
                "--deep" => { deep = true; i += 1; }
                "--html" => { export_html = true; i += 1; }
                "--json" => { export_json = true; i += 1; }
                "--bench" | "--repeat" => {
                    return Err("cannot combine --profile with --bench/--repeat; keep benchmarks uninstrumented".into());
                }
                "--regime" => {
                    let v = args.get(i + 1).ok_or("missing value for --regime")?;
                    regime = Some(v.clone());
                    i += 2;
                }
                "--focus" => {
                    let v = args.get(i + 1).ok_or("missing value for --focus")?;
                    for item in v.split(',') {
                        let canon = vocabulary::canonical_focus(item.trim())
                            .ok_or_else(|| format!("unknown profiling focus `{item}`"))?;
                        if !focuses.iter().any(|f| f == canon) {
                            focuses.push(canon.to_owned());
                        }
                    }
                    i += 2;
                }
                "--out" => {
                    let v = args.get(i + 1).ok_or("missing value for --out")?;
                    out_path = Some(v.clone());
                    i += 2;
                }
                flag if flag.starts_with('-') => {
                    return Err(format!("flag `{flag}` is not supported with --profile"));
                }
                pos if target.is_none() => {
                    target = Some(pos.to_owned());
                    i += 1;
                }
                extra => return Err(format!("unexpected argument `{extra}` with --profile")),
            }
        }
        let target = target.ok_or("missing target for --profile")?;
        if source == Source::Lab && let Some(r) = regime.as_deref() && r != "quickcore" {
            return Err(format!(
                "tools/profile currently supports quickcore only (got `{r}`)"
            ));
        }
        if export_html && export_json {
            return Err("choose either --html or --json export".into());
        }
        if focuses.is_empty() {
            focuses.push("all".into());
        }
        Ok(Some(Self {
            target,
            regime,
            focuses,
            deep,
            export_html,
            export_json,
            out_path,
        }))
    }

    pub(crate) fn collector_app_key(&self) -> Result<&'static str, String> {
        match self.target.to_ascii_lowercase().as_str() {
            "counter" | "dev.aether.probes.counter" => Ok("counter"),
            "math" | "calculator" | "org.fossify.math" => Ok("math"),
            "notes" | "org.fossify.notes" => Ok("notes"),
            "files" | "material-files" | "me.zhanghai.android.files" => Ok("files"),
            "vlc" | "org.videolan.vlc" => Ok("vlc"),
            "uptodown" | "com.uptodown" => Ok("uptodown"),
            "microg" | "gms" | "com.google.android.gms" => Ok("microg"),
            other => Err(format!(
                "profiler target `{other}` is not yet mapped in tools/profile/collect.py (available: counter, math, notes, files, vlc, uptodown, microg)"
            )),
        }
    }
}
