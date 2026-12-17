//! Shared selection rules for SQLite and in-memory owner views.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Selection {
    Overview,
    Dashboard { alerts: bool },
    Task(String),
    Roster(Option<String>),
    ScheduleOptions,
    Skills,
    Outbox,
    Workflows,
    Settings,
    Memory,
    Note(String),
    Work(usize),
    Activity(usize),
    Handoffs(usize),
    Run(String),
    // These projections retain the searchable rows across different terms
    // and offsets. Matching run evidence is fetched after slicing.
    Inbox,
    HandoffSearch,
    RunSearch,
    Search,
}
impl Selection {
    pub(crate) fn is_index(&self) -> bool {
        matches!(
            self,
            Self::Search | Self::RunSearch | Self::Inbox | Self::HandoffSearch
        )
    }
}

pub(crate) const OVERVIEW_TASKS: usize = 6;
pub(crate) const LIMIT: usize = 50;
pub(crate) fn page_start(offset: usize, total: usize) -> usize {
    if offset >= total {
        total.saturating_sub(1) / LIMIT * LIMIT
    } else {
        offset
    }
}
pub(crate) fn blocked<S: std::borrow::Borrow<str> + std::hash::Hash + Eq>(
    dependencies: &str,
    done: &std::collections::HashSet<S>,
) -> bool {
    dependencies
        .split(',')
        .map(str::trim)
        .any(|dep| !dep.is_empty() && !done.contains(dep))
}
