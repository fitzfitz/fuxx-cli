//! Which sessions the right sidebar's Agents panel lists (chore 2026-12-19): the followed agent tab's project only,
//! or all its agent's projects. Saved in `sessions.json` as `right_sidebar_agents_scope`.

/// Project: the agent tab's own folder, a plain list. All: every project, each a fold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Scope {
    #[default]
    Project,
    All,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the Project / All switch and saving use them next (chore 2026-12-19)"
    )
)]
impl Scope {
    /// Both, in the switch's order.
    pub(crate) const ALL: [Scope; 2] = [Scope::Project, Scope::All];

    /// Its words in the switch.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Scope::Project => "Project",
            Scope::All => "All",
        }
    }

    /// How the sessions file names it.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Scope::Project => "project",
            Scope::All => "all",
        }
    }

    /// The scope saved as `key`; missing or unknown: Project.
    pub(crate) fn from_key(key: Option<&str>) -> Scope {
        Scope::ALL
            .into_iter()
            .find(|s| Some(s.key()) == key)
            .unwrap_or_default()
    }
}
