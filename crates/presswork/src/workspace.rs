use presswork_ui::icon::Icon;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Workspace {
    Home,
    Plan,
    Research,
    #[default]
    Write,
    Translate,
    Review,
    Typeset,
    Publish,
}

impl Workspace {
    pub(crate) const ALL: [Self; 8] = [
        Self::Home,
        Self::Plan,
        Self::Research,
        Self::Write,
        Self::Translate,
        Self::Review,
        Self::Typeset,
        Self::Publish,
    ];

    pub(crate) fn shown() -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(|workspace| !matches!(workspace, Self::Translate | Self::Review))
    }

    pub(crate) fn text_id(self) -> &'static str {
        match self {
            Self::Home => "workspace-home",
            Self::Plan => "workspace-plan",
            Self::Research => "workspace-research",
            Self::Write => "workspace-write",
            Self::Translate => "workspace-translate",
            Self::Review => "workspace-review",
            Self::Typeset => "workspace-typeset",
            Self::Publish => "workspace-publish",
        }
    }

    pub(crate) fn description_id(self) -> &'static str {
        match self {
            Self::Home => "workspace-home-description",
            Self::Plan => "workspace-plan-description",
            Self::Research => "workspace-research-description",
            Self::Write => "workspace-write-description",
            Self::Translate => "workspace-translate-description",
            Self::Review => "workspace-review-description",
            Self::Typeset => "workspace-typeset-description",
            Self::Publish => "workspace-publish-description",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::House,
            Self::Plan => Icon::CalendarRange,
            Self::Research => Icon::LibraryBig,
            Self::Write => Icon::PenLine,
            Self::Translate => Icon::Languages,
            Self::Review => Icon::MessageSquareText,
            Self::Typeset => Icon::Type,
            Self::Publish => Icon::BookUp,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Localizer;

    #[test]
    fn write_is_the_default_workspace() {
        assert_eq!(Workspace::default(), Workspace::Write);
    }

    #[test]
    fn workspaces_follow_the_sequence_of_a_publication() {
        assert_eq!(
            Workspace::ALL,
            [
                Workspace::Home,
                Workspace::Plan,
                Workspace::Research,
                Workspace::Write,
                Workspace::Translate,
                Workspace::Review,
                Workspace::Typeset,
                Workspace::Publish,
            ]
        );
    }

    #[test]
    fn a_workspace_without_functions_has_no_tab() {
        let shown: Vec<Workspace> = Workspace::shown().collect();

        assert_eq!(
            shown,
            [
                Workspace::Home,
                Workspace::Plan,
                Workspace::Research,
                Workspace::Write,
                Workspace::Typeset,
                Workspace::Publish,
            ]
        );
    }

    #[test]
    fn each_workspace_has_english_text() {
        let localizer = Localizer::english();

        for workspace in Workspace::ALL {
            assert_ne!(localizer.text(workspace.text_id()), workspace.text_id());
            assert_ne!(
                localizer.text(workspace.description_id()),
                workspace.description_id()
            );
        }
    }

    #[test]
    fn each_workspace_has_its_own_icon() {
        let icons: std::collections::HashSet<char> = Workspace::ALL
            .into_iter()
            .map(|workspace| workspace.icon().unicode())
            .collect();

        assert_eq!(icons.len(), Workspace::ALL.len());
    }
}
