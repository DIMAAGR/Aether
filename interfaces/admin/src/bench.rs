//! Results of `aether run <app> --bench`.
//!
//! The CLI prints them and keeps nothing. A request made here keeps the
//! original output under [`STORE`], with one header line that says what was
//! asked. An existing terminal log can be imported unchanged. Invalid samples
//! stay in the record with the reason the CLI gave.
use crate::{journal::clean, sessions::Regime, workspace::unix};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const STORE: &str = "target/dashboard/bench";
const HEADER: &str = "# aether-studio bench ";
const SIZE: u64 = 8 * crate::units::MIB;

/// Printed names of the phases, in order, and the ones interfaces show.
pub const PHASES: [(&str, &str); 9] = [
    ("preparação", "Preparation"),
    ("serviços até spawn", "Services to spawn"),
    ("criação do processo", "Process creation"),
    ("processo e ART até attach", "Process and ART"),
    ("attach até bind", "attach to bind"),
    ("vínculo até finishAttach", "bindApplication"),
    ("despacho da Activity", "Activity dispatch"),
    ("Activity até quadro recebido", "Activity to first frame"),
    ("quadro até Metal", "Frame to Metal"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub peak: u64,
    pub idle: u64,
    /// Estimate, never added to the physical total.
    pub shared: Option<u64>,
    pub peak_processes: u64,
    pub peak_threads: u64,
    pub idle_processes: u64,
    pub idle_threads: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub regime: Option<Regime>,
    /// `0.10.15 (build 92)`
    pub version: String,
    /// Memory pressure level when the launch began.
    pub pressure: String,
    /// Power source and mode after the session.
    pub power: String,
    pub result: Result<Launch, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub startup_ns: u64,
    pub shutdown_ns: u64,
    pub phases_ns: [u64; 9],
    pub memory: Memory,
    /// Name and physical memory of each process at rest.
    pub processes: Vec<(String, u64)>,
}

/// Samples of one request, in the order they ran.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub file: PathBuf,
    pub at: u64,
    /// Name or package given to the CLI. Unknown in a log without a header.
    pub app: String,
    pub regime: Option<Regime>,
    pub samples: Vec<Sample>,
}

fn after<'a>(l: &'a str, key: &str) -> Option<&'a str> {
    l.split(" · ").find_map(|p| p.trim().strip_prefix(key))
}

fn numbers(l: &str, key: &str) -> Option<Vec<Option<u64>>> {
    Some(
        l.strip_prefix(key)?
            .split_ascii_whitespace()
            .map(|n| n.parse().ok())
            .collect(),
    )
}

/// Reads one sample from the lines between two executions.
fn sample(lines: &[&str]) -> Option<Sample> {
    if lines.is_empty() {
        return None;
    }
    // A supervisor can reject a run after forwarding its complete timing lines.
    let result = match reason(lines) {
        Some(message) => Err(message),
        None => Ok(launch(lines)?),
    };
    let head = lines.iter().find_map(|l| l.strip_prefix("bench · "));
    let mut s = Sample {
        regime: None,
        version: String::new(),
        pressure: String::new(),
        power: String::new(),
        result,
    };
    if let Some(h) = head {
        let mut parts = h.split(" · ");
        s.regime = parts.next().and_then(Regime::parse);
        s.version = parts.next().map(clean).unwrap_or_default();
        s.pressure = after(h, "pressão inicial ").map(clean).unwrap_or_default();
        s.power = after(h, "energia ao fim ").map(clean).unwrap_or_default();
    }
    Some(s)
}

fn launch(lines: &[&str]) -> Option<Launch> {
    let find = |key: &str| lines.iter().rev().find(|l| l.starts_with(key)).copied();
    let phases: Vec<u64> = numbers(find("bench phases_ns ")?, "bench phases_ns ")?
        .into_iter()
        .collect::<Option<_>>()?;
    let phases_ns: [u64; 9] = phases.try_into().ok()?;
    let (startup, shutdown) = find("bench startup_ns=")?
        .strip_prefix("bench startup_ns=")?
        .split_once(" shutdown_ns=")?;
    let startup_ns: u64 = startup.parse().ok()?;
    if startup_ns == 0
        || phases_ns.iter().try_fold(0u64, |a, b| a.checked_add(*b)) != Some(startup_ns)
    {
        return None;
    }
    let m = numbers(find("bench memory ")?, "bench memory ")?;
    let [peak, idle, shared, pp, pt, ip, it] = m[..] else {
        return None;
    };
    Some(Launch {
        startup_ns,
        shutdown_ns: shutdown.trim().parse().ok()?,
        phases_ns,
        memory: Memory {
            peak: peak?,
            idle: idle?,
            shared,
            peak_processes: pp?,
            peak_threads: pt?,
            idle_processes: ip?,
            idle_threads: it?,
        },
        processes: lines.iter().filter_map(|l| process(l)).collect(),
    })
}

/// `PID peak at-peak idle rss threads/threads  name (app)`
fn process(l: &str) -> Option<(String, u64)> {
    let mut w = l.split_ascii_whitespace();
    w.next()?.parse::<u32>().ok()?;
    let idle = w.nth(2)?;
    let (_, name) = l.rsplit_once("  ")?;
    let mib: f64 = idle.parse().ok()?;
    Some((clean(name.trim()), (mib * crate::units::MIB as f64) as u64))
}

fn refusal(l: &str) -> bool {
    l.starts_with("execução ") && l.contains(" inválida")
        || l.starts_with("erro: ")
        || l.contains("falha fatal")
        || l.starts_with("bench · ") && l.contains("interação durante")
}

/// The most specific line the CLI printed about the refusal.
fn reason(lines: &[&str]) -> Option<String> {
    let mut fallback = None;
    for &line in lines {
        if refusal(line) {
            if !line.starts_with("execução ") {
                return Some(clean(line.trim_start_matches("erro: ")));
            }
            fallback.get_or_insert(line);
        }
    }
    fallback.map(clean)
}

pub fn parse(text: &str) -> Vec<Sample> {
    let mut blocks: Vec<Vec<&str>> = vec![vec![]];
    for l in text.lines() {
        let l = l.trim_end();
        // `execução 2/5` opens a block. `execução 2 inválida` belongs to it.
        let opens = l
            .strip_prefix("execução ")
            .is_some_and(|r| r.split('/').count() == 2 && !r.contains(' '));
        if opens {
            blocks.push(vec![]);
        }
        // Totals of the series are derived again from the samples.
        if l.starts_with("amostras válidas ") {
            break;
        }
        blocks.last_mut().expect("never empty").push(l);
    }
    blocks.iter().filter_map(|b| sample(b)).collect()
}

fn header(text: &str) -> Option<(u64, String, Option<Regime>)> {
    let mut words = text.lines().next()?.strip_prefix(HEADER)?.split(' ');
    let at = words.next()?.strip_prefix("at=")?.parse().ok()?;
    let app = clean(words.next()?.strip_prefix("app=")?);
    let regime = words.next()?.strip_prefix("regime=")?;
    Some((at, app, Regime::parse(regime)))
}

pub fn title(app: &str, regime: Regime, at: u64) -> String {
    format!("{HEADER}at={at} app={app} regime={}\n", regime.name())
}

fn load(file: &Path) -> Option<Report> {
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > SIZE {
        return None;
    }
    let text = String::from_utf8_lossy(&fs::read(file).ok()?).into_owned();
    let head = header(&text);
    let samples = parse(&text);
    let (at, app, regime) = head.unwrap_or_else(|| {
        (
            meta.modified().map(unix).unwrap_or(0),
            String::new(),
            samples.iter().find_map(|s| s.regime),
        )
    });
    Some(Report {
        file: file.into(),
        at,
        app,
        regime: regime.or_else(|| samples.iter().find_map(|s| s.regime)),
        samples,
    })
}

/// Newest first. A request still running shows the samples it has.
pub fn reports() -> Vec<Report> {
    let mut all: Vec<_> = fs::read_dir(STORE)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "log"))
        .filter_map(|p| load(&p))
        .collect();
    all.sort_by(|a, b| (b.at, &b.file).cmp(&(a.at, &a.file)));
    all
}

/// Copies a terminal log into the store. The original is not touched.
pub fn import(source: &Path, app: &str) -> io::Result<PathBuf> {
    let refuse = |t: &str| Err(io::Error::other(t.to_string()));
    let meta = source.metadata()?;
    if !meta.is_file() || meta.len() > SIZE {
        return refuse("not a readable log of up to 8 MiB");
    }
    let text = String::from_utf8_lossy(&fs::read(source)?).into_owned();
    let samples = parse(&text);
    let Some(first) = samples.first() else {
        return refuse("no --bench sample in this file");
    };
    let at = meta.modified().map(unix).unwrap_or(0);
    let regime = samples
        .iter()
        .find_map(|s| s.regime)
        .or(first.regime)
        .unwrap_or_default();
    let head = if header(&text).is_some() {
        String::new()
    } else {
        title(if app.is_empty() { "imported" } else { app }, regime, at)
    };
    let path = file(at)?;
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    out.write_all(head.as_bytes())?;
    out.write_all(text.as_bytes())?;
    Ok(path)
}

/// A new name in the store.
pub fn file(at: u64) -> io::Result<PathBuf> {
    fs::create_dir_all(STORE)?;
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    Ok(Path::new(STORE).join(format!("{at}-{nanos:09}.log")))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub n: usize,
    pub min: f64,
    pub mean: f64,
    pub median: f64,
    /// Nearest rank, as the CLI reports it.
    pub p95: f64,
    /// Below 100 samples p99 is only the maximum, so it is not reported.
    pub p99: Option<f64>,
    pub max: f64,
}

// Keep quartiles and median on the same nonempty population.
fn ordered(values: &[f64]) -> Option<Vec<f64>> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    (!v.is_empty()).then_some(v)
}

pub(crate) fn median(v: &[f64]) -> f64 {
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.
}

pub fn summary(values: &[f64]) -> Option<Summary> {
    let v = ordered(values)?;
    let n = v.len();
    let rank = |p: usize| v[(p * n).div_ceil(100).max(1) - 1];
    Some(Summary {
        n,
        min: v[0],
        mean: v.iter().sum::<f64>() / n as f64,
        median: median(&v),
        p95: rank(95),
        p99: (n >= 100).then(|| rank(99)),
        max: v[n - 1],
    })
}

/// What must match before two groups of samples can be compared.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub app: String,
    pub regime: Option<Regime>,
    pub version: String,
    pub pressure: String,
    pub power: String,
}
impl Key {
    /// Number after `build`, when the CLI printed one.
    pub fn build(&self) -> Option<u32> {
        self.version
            .split_once("build ")?
            .1
            .trim_end_matches(')')
            .parse()
            .ok()
    }
    /// Conditions other than the regime and the build.
    pub fn conditions(&self) -> (&str, &str, &str) {
        (&self.app, &self.pressure, &self.power)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: Key,
    pub at: u64,
    pub launches: Vec<Launch>,
    /// Reasons of the samples left out, with their count.
    pub invalid: BTreeMap<String, usize>,
}
impl Group {
    pub fn startup(&self) -> Option<Summary> {
        summary(&self.values(|l| l.startup_ns as f64 / 1e6))
    }
    pub fn values(&self, f: impl Fn(&Launch) -> f64) -> Vec<f64> {
        self.launches.iter().map(f).collect()
    }
    pub fn phase(&self, n: usize) -> Option<Summary> {
        summary(&self.values(|l| l.phases_ns[n] as f64 / 1e6))
    }
    pub fn rejected(&self) -> usize {
        self.invalid.values().sum()
    }
}

/// Samples taken under the same app, regime, build, pressure and power.
pub fn groups(reports: &[Report]) -> Vec<Group> {
    let mut all: Vec<Group> = Vec::new();
    // Borrow the reports' strings for lookup. Keep first appearance order in
    // the vector because the stable timestamp sort uses it to resolve ties.
    let mut positions = BTreeMap::new();
    for r in reports {
        // A refused sample prints no conditions. The request still knows them.
        let known = r.samples.iter().find(|s| s.result.is_ok());
        for s in &r.samples {
            let from = if s.version.is_empty() { known } else { Some(s) };
            let regime = s.regime.or(r.regime);
            let (version, pressure, power) = from
                .map(|s| (s.version.as_str(), s.pressure.as_str(), s.power.as_str()))
                .unwrap_or_default();
            let app = r.app.as_str();
            let at = positions
                .entry((app, regime, version, pressure, power))
                .or_insert_with(|| {
                    all.push(Group {
                        key: Key {
                            app: app.into(),
                            regime,
                            version: version.into(),
                            pressure: pressure.into(),
                            power: power.into(),
                        },
                        at: r.at,
                        launches: vec![],
                        invalid: BTreeMap::new(),
                    });
                    all.len() - 1
                });
            let g = &mut all[*at];
            g.at = g.at.max(r.at);
            match &s.result {
                Ok(l) => g.launches.push(l.clone()),
                Err(e) => *g.invalid.entry(e.clone()).or_default() += 1,
            }
        }
    }
    all.sort_by_key(|g| std::cmp::Reverse(g.at));
    all
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Fewer than [`ENOUGH`] valid samples on one side.
    TooFew,
    /// The ranges between the quartiles overlap.
    Same,
    Faster,
    Slower,
}

/// Valid samples each side needs before a change is called one.
pub const ENOUGH: usize = 5;

/// Median change of `new` against `old`. Separation needs both quartile
/// ranges apart, which a single noisy launch cannot cause.
pub fn compare(old: &[f64], new: &[f64]) -> (Option<f64>, Verdict) {
    let (Some(a), Some(b)) = (ordered(old), ordered(new)) else {
        return (None, Verdict::TooFew);
    };
    let base = median(&a);
    let change = (base > 0.).then(|| (median(&b) - base) / base);
    if a.len() < ENOUGH || b.len() < ENOUGH {
        return (change, Verdict::TooFew);
    }
    let quartiles = |v: &[f64]| {
        (v[(v.len() - 1) / 4], v[(3 * v.len()).div_ceil(4) - 1])
    };
    let ((al, ah), (bl, bh)) = (quartiles(&a), quartiles(&b));
    let verdict = if bl > ah {
        Verdict::Slower
    } else if bh < al {
        Verdict::Faster
    } else {
        Verdict::Same
    };
    (change, verdict)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    /// Output of `single`, as `src/interfaces/cli/bench.rs` prints it.
    pub fn output(regime: &str, preparation: u64) -> String {
        let phases: Vec<u64> = [preparation, 2, 3, 4, 5, 6, 7, 8, 9]
            .iter()
            .map(|n| n * 1_000_000)
            .collect();
        let total: u64 = phases.iter().sum();
        let list: Vec<_> = phases.iter().map(u64::to_string).collect();
        format!(
            "bench · {regime} · 0.10.15 (build 92) · PID 44 · pressão inicial Normal · energia ao fim AC Power\n  \
             preparação 1.000 ms\nCLI → Metal 45.000 ms\nMiB por processo · picos individuais em instantes independentes\n\
             \x20     41      9.00            8.00       7.00          12.00           20/     18  aether (CLI)\n\
             \x20     44     99.00           90.00       80.00         120.00           40/     38  aether (app)\n\
             compartilhada estimada em repouso · n/d · separada do total físico\n\
             bench phases_ns {}\nbench maxima 7 90\nbench memory 300 200 na 7 90 6 80\nbench startup_ns={total} shutdown_ns=5\n",
            list.join(" ")
        )
    }
    #[test]
    fn a_sample_keeps_phases_memory_and_conditions() {
        let s = parse(&output("quickcore", 1));
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].regime, Some(Regime::QuickCore));
        assert_eq!(s[0].version, "0.10.15 (build 92)");
        assert_eq!(
            (s[0].pressure.as_str(), s[0].power.as_str()),
            ("Normal", "AC Power")
        );
        let l = s[0].result.as_ref().unwrap();
        assert_eq!(l.startup_ns, 45_000_000);
        assert_eq!(l.memory.shared, None, "absent is not zero");
        assert_eq!(
            l.processes,
            [
                ("aether (CLI)".to_string(), 7 << 20),
                ("aether (app)".to_string(), 80 << 20)
            ]
        );
    }
    #[test]
    fn a_broken_total_or_a_cut_log_is_not_a_result() {
        let text = output("hybrid", 1);
        assert!(parse(&text.replace("startup_ns=45000000", "startup_ns=46000000")).is_empty());
        let cut: String = text.lines().take(4).map(|l| format!("{l}\n")).collect();
        assert!(parse(&cut).is_empty());
        assert!(parse("").is_empty());
    }
    #[test]
    fn invalid_samples_stay_with_their_reason() {
        let text = format!(
            "execução 1/3\n{}execução 2/3\nevidência x\nerro: falha fatal no processo hospedado · linha 422 · exceção Java não capturada\nexecução 2 inválida (exit status: 3)\nexecução 3/3\n{}amostras válidas 2/3\nCLI → Metal (ms) · mínimo 1\n",
            output("quickcore", 1),
            output("quickcore", 3)
        );
        let samples = parse(&text);
        assert_eq!(samples.len(), 3);
        assert!(
            samples[1]
                .result
                .as_ref()
                .unwrap_err()
                .contains("linha 422")
        );
        let r = Report {
            file: "a".into(),
            at: 1,
            app: "calc".into(),
            regime: Some(Regime::QuickCore),
            samples,
        };
        let g = groups(&[r]);
        assert_eq!((g.len(), g[0].launches.len(), g[0].rejected()), (1, 2, 1));
        assert_eq!(g[0].key.build(), Some(92));
        assert_eq!(g[0].startup().unwrap().median, 46.);
    }
    #[cfg(test)]
    mod reconstrucao {
        use super::*;

        #[test]
        fn groups_keep_first_seen_order_on_ties_and_latest_timestamp() {
            let report = |app: &str, at, preparation| Report {
                file: "a".into(),
                at,
                app: app.into(),
                regime: None,
                samples: parse(&output("quickcore", preparation)),
            };
            let groups = groups(&[
                report("z", 1, 1),
                report("a", 3, 2),
                report("b", 2, 3),
                report("z", 3, 4),
            ]);
            let order: Vec<_> = groups.iter().map(|g| (g.key.app.as_str(), g.at)).collect();
            assert_eq!(order, [("z", 3), ("a", 3), ("b", 2)]);
            assert_eq!(groups[0].values(|l| l.startup_ns as f64), [45e6, 48e6]);
        }
    }

    #[test]
    fn regimes_and_conditions_are_never_mixed() {
        let report = |regime: &str, power: &str| Report {
            file: "a".into(),
            at: 1,
            app: "calc".into(),
            regime: Regime::parse(regime),
            samples: parse(&output(regime, 1).replace("AC Power", power)),
        };
        let g = groups(&[
            report("hybrid", "AC Power"),
            report("quickcore", "AC Power"),
            report("quickcore", "Battery"),
        ]);
        assert_eq!(g.len(), 3);
    }
    #[test]
    fn a_change_needs_enough_separated_samples() {
        let near = [10., 11., 12., 13., 14.];
        assert_eq!(
            compare(&near, &[20., 21., 22., 23., 24.]).1,
            Verdict::Slower
        );
        assert_eq!(compare(&near, &[5., 5., 6., 6., 7.]).1, Verdict::Faster);
        assert_eq!(compare(&near, &[11., 12., 13., 14., 15.]).1, Verdict::Same);
        assert_eq!(compare(&near, &[99.]).1, Verdict::TooFew);
        assert_eq!(compare(&[], &near), (None, Verdict::TooFew));
        assert_eq!(summary(&near).unwrap().p99, None);
    }
    #[test]
    fn the_header_names_the_request() {
        let text = title("org.a.b", Regime::Hybrid, 77) + &output("hybrid", 1);
        assert_eq!(
            header(&text),
            Some((77, "org.a.b".into(), Some(Regime::Hybrid)))
        );
        assert_eq!(parse(&text).len(), 1);
    }
}
