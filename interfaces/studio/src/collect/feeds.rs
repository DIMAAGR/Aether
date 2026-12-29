//! Fixed dependencies and cadences of a page. No journal access here.
use super::SessionChoice;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Applications,
    Runtime,
    Environments,
    Compatibility,
    Tests,
    Performance,
    Benchmarks,
    Graphics,
    Qgk,
    Diagnostics,
    Logs,
    Roadmap,
    Tasks,
    Releases,
    Documentation,
    Settings,
}
use Page::*;
impl Page {
    pub const GROUPS: [(&str, &[Page]); 3] = [
        (
            "Workspace",
            &[Overview, Applications, Runtime, Environments, Compatibility],
        ),
        (
            "Engineering",
            &[
                Tests,
                Performance,
                Benchmarks,
                Graphics,
                Qgk,
                Diagnostics,
                Logs,
            ],
        ),
        (
            "Project",
            &[Roadmap, Tasks, Releases, Documentation, Settings],
        ),
    ];
    pub fn all() -> impl Iterator<Item = Page> {
        Self::GROUPS.iter().flat_map(|(_, p)| p.iter().copied())
    }
    /// User mode keeps the library and leaves the diagnostics out.
    pub fn for_users(self) -> bool {
        matches!(
            self,
            Overview | Applications | Environments | Compatibility | Settings
        )
    }
    pub fn name(self) -> &'static str {
        match self {
            Overview => "Overview",
            Applications => "Applications",
            Runtime => "Runtime",
            Environments => "Environments",
            Compatibility => "Compatibility",
            Tests => "Tests",
            Performance => "Performance",
            Benchmarks => "Benchmarks",
            Graphics => "Graphics",
            Qgk => "QGK Inspector",
            Diagnostics => "Diagnostics",
            Logs => "Logs",
            Roadmap => "Roadmap",
            Tasks => "Tasks",
            Releases => "Releases",
            Documentation => "Documentation",
            Settings => "Settings",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Overview => "gauge",
            Applications => "table-cells-large",
            Runtime => "microchip",
            Environments => "cube",
            Compatibility => "circle-check",
            Tests => "vials",
            Performance => "chart-line",
            Benchmarks => "stopwatch",
            Graphics => "image",
            Qgk => "diagram-project",
            Diagnostics => "triangle-exclamation",
            Logs => "terminal",
            Roadmap => "route",
            Tasks => "list-check",
            Releases => "tag",
            Documentation => "book",
            Settings => "gear",
        }
    }
    pub(super) fn shows_build(self) -> bool {
        matches!(self, Overview | Releases)
    }
    /// Feeds of the page, after the two every page needs for the sidebar.
    fn feeds(self) -> &'static [Feed] {
        use Feed::*;
        match self {
            Overview => &[
                Usage,
                Apps,
                Environments,
                Board,
                History,
                Build,
                Commits,
                Bench,
                Builds,
                Faults,
            ],
            Applications => &[Usage, Apps, Environments],
            Runtime => &[Usage, Art],
            Page::Environments => &[Usage, Apps, Environments, Sizes],
            Compatibility => &[Apps, History, Build, Faults],
            Tests => &[History, Plan],
            Performance => &[Series, Commits],
            Benchmarks => &[Series, Build, Bench, Apps],
            Graphics | Qgk => &[Usage, Focus],
            Diagnostics => &[Faults, Builds],
            Page::Logs => &[Agents, History, Logs],
            Roadmap | Tasks => &[Board, Commits, Issues],
            Page::Releases => &[Build, Commits, History, Releases, Builds],
            Documentation => &[Docs, Build],
            Settings => &[Own],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feed {
    Sessions,
    Run,
    Usage,
    Apps,
    Environments,
    Sizes,
    Board,
    Agents,
    History,
    Series,
    Build,
    Commits,
    Releases,
    Plan,
    Docs,
    Logs,
    Issues,
    Own,
    /// Services, scene and presentation of one session.
    Focus,
    Faults,
    Bench,
    Builds,
    Art,
}
impl Feed {
    /// What a timer repeats. The other feeds change only with a file.
    pub fn beats(self) -> bool {
        use Feed::*;
        matches!(
            self,
            Sessions | Run | Usage | Focus | Art | Faults | Logs | Own
        )
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sessions => "session journals",
            Self::Run => "executor journal",
            Self::Usage => "process usage",
            Self::Apps => "applications",
            Self::Environments => "environments",
            Self::Sizes => "environment sizes",
            Self::Board => "task board",
            Self::Agents => "task journal",
            Self::History => "batch history",
            Self::Series => "measurements",
            Self::Build => "installed build",
            Self::Commits => "commits",
            Self::Releases => "versions",
            Self::Plan => "executor plan",
            Self::Docs => "documentation index",
            Self::Logs => "log files",
            Self::Issues => "GitHub issues",
            Self::Own => "Studio usage",
            Self::Focus => "services and windows",
            Self::Faults => "failures",
            Self::Bench => "launch measurements",
            Self::Builds => "build history",
            Self::Art => "ART logs",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Scope {
    #[default]
    Any,
    Session(String),
    Exact { id: String, path: PathBuf },
    Batch(String),
}

impl Scope {
    /// A link from a particular journal must not merge batches sharing its ID.
    pub fn at(self, directory: &Path) -> Self {
        match self {
            Self::Session(id) => Self::Exact { id, path: directory.to_owned() },
            other => other,
        }
    }
}

/// What the interface needs right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub page: Page,
    pub batch: Option<String>,
    pub threads: Vec<i32>,
    pub scope: Scope,
    /// Session the person chose. Without one the collector takes the default.
    pub session: Option<SessionChoice>,
    pub github: bool,
    /// Incremented by the refresh command.
    pub epoch: u64,
    /// Incremented by each acquisition. A change computed for an acquisition
    /// that was replaced never reached the window, so it is sent again.
    pub turn: u64,
    /// Feeds whose data the window already holds.
    pub held: Vec<Feed>,
}
impl Want {
    pub fn feeds(&self) -> Vec<Feed> {
        let mut all = vec![Feed::Sessions, Feed::Run];
        all.extend(
            self.page
                .feeds()
                .iter()
                .filter(|f| **f != Feed::Issues || self.github),
        );
        // The sidebar shows the installed version on every page.
        if !all.contains(&Feed::Build) {
            all.push(Feed::Build);
        }
        // Walking a tree or asking the network must not delay the rest.
        all.sort_by_key(|f| matches!(f, Feed::Sizes | Feed::Issues));
        all
    }
}
