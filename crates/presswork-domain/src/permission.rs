use presswork_api::{Permission, Rights};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ReadProjects,
    ManageProjects,
    InvitePeople,
    ManageMembers,
    WriteTasks,
    DeleteTask {
        own: bool,
    },
    EditDocuments,
    UseChat,
    ReadLibrary,
    AddToLibrary,
    WriteTickets,
    UsePackages,
    ManagePackages,
    SeePrice,
    UseClaude,
    AnswerRequests,
    ReadWiki,
    WriteWiki,
    /// Also the restore of a deleted page.
    DeleteWikiPage {
        own: bool,
    },
}

/// What a member needs for an action.
enum Need {
    Nothing,
    Switch(Permission),
    Administrator,
}

fn need(action: Action) -> Need {
    match action {
        Action::ReadProjects
        | Action::WriteTasks
        | Action::DeleteTask { own: true }
        | Action::WriteTickets
        | Action::UsePackages => Need::Nothing,
        Action::EditDocuments => Need::Switch(Permission::EditText),
        Action::UseChat => Need::Switch(Permission::UseChat),
        Action::ReadLibrary | Action::AddToLibrary => Need::Switch(Permission::UseLibrary),
        Action::SeePrice => Need::Switch(Permission::SeePrice),
        Action::UseClaude => Need::Switch(Permission::UseClaude),
        // A page of the wiki can name each project.
        Action::ReadWiki | Action::WriteWiki | Action::DeleteWikiPage { own: true } => {
            Need::Switch(Permission::SeeAllProjects)
        }
        Action::ManageProjects
        | Action::InvitePeople
        | Action::ManageMembers
        | Action::DeleteTask { own: false }
        | Action::ManagePackages
        | Action::AnswerRequests
        | Action::DeleteWikiPage { own: false } => Need::Administrator,
    }
}

#[must_use]
pub fn allowed(rights: &Rights, action: Action) -> bool {
    match need(action) {
        Need::Nothing => true,
        Need::Switch(permission) => rights.contains(permission),
        Need::Administrator => *rights == Rights::Administrator,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presswork_api::Permissions;

    const ACTIONS: [Action; 21] = [
        Action::ReadProjects,
        Action::ManageProjects,
        Action::InvitePeople,
        Action::ManageMembers,
        Action::WriteTasks,
        Action::DeleteTask { own: false },
        Action::DeleteTask { own: true },
        Action::EditDocuments,
        Action::UseChat,
        Action::ReadLibrary,
        Action::AddToLibrary,
        Action::WriteTickets,
        Action::UsePackages,
        Action::ManagePackages,
        Action::SeePrice,
        Action::UseClaude,
        Action::AnswerRequests,
        Action::ReadWiki,
        Action::WriteWiki,
        Action::DeleteWikiPage { own: false },
        Action::DeleteWikiPage { own: true },
    ];

    fn permitted(permissions: Permissions) -> Vec<Action> {
        let rights = Rights::Member(permissions);
        ACTIONS
            .into_iter()
            .filter(|action| allowed(&rights, *action))
            .collect()
    }

    #[test]
    fn administrators_can_do_all_operations() {
        for action in ACTIONS {
            assert!(allowed(&Rights::Administrator, action), "{action:?}");
        }
    }

    #[test]
    fn a_role_without_switches_reads_comments_and_works_on_tasks() {
        assert_eq!(
            permitted(Permissions::default()),
            [
                Action::ReadProjects,
                Action::WriteTasks,
                Action::DeleteTask { own: true },
                Action::WriteTickets,
                Action::UsePackages,
            ]
        );
    }

    #[test]
    fn each_switch_permits_its_own_actions() {
        let base = permitted(Permissions::default());
        for (permission, added) in [
            (Permission::EditText, vec![Action::EditDocuments]),
            (Permission::UseChat, vec![Action::UseChat]),
            (
                Permission::UseLibrary,
                vec![Action::ReadLibrary, Action::AddToLibrary],
            ),
            (Permission::SeePrice, vec![Action::SeePrice]),
            (Permission::UseClaude, vec![Action::UseClaude]),
            (
                Permission::SeeAllProjects,
                vec![
                    Action::ReadWiki,
                    Action::WriteWiki,
                    Action::DeleteWikiPage { own: true },
                ],
            ),
        ] {
            let found: Vec<Action> = permitted(Permissions::from_iter([permission]))
                .into_iter()
                .filter(|action| !base.contains(action))
                .collect();

            assert_eq!(found, added, "{permission:?}");
        }
    }

    #[test]
    fn a_role_with_all_switches_does_not_manage_the_organization() {
        let rights = Rights::Member(Permissions::all());

        for action in [
            Action::ManageProjects,
            Action::InvitePeople,
            Action::ManageMembers,
            Action::DeleteTask { own: false },
            Action::ManagePackages,
            Action::AnswerRequests,
            Action::DeleteWikiPage { own: false },
        ] {
            assert!(!allowed(&rights, action), "{action:?}");
        }
    }
}
