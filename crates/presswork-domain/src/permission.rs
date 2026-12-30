pub use presswork_api::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ReadProjects,
    ManageProjects,
    InvitePeople,
    ManageMembers,
    WriteTasks,
    DeleteTask { own: bool },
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
}

#[must_use]
pub fn allowed(role: Role, action: Action) -> bool {
    match (role, action) {
        (Role::Administrator, _)
        | (
            Role::Member,
            Action::ReadProjects
            | Action::WriteTasks
            | Action::EditDocuments
            | Action::UseChat
            | Action::ReadLibrary
            | Action::AddToLibrary
            | Action::WriteTickets
            | Action::UsePackages,
        ) => true,
        (Role::Member, Action::DeleteTask { own }) => own,
        (
            Role::Member,
            Action::ManageProjects
            | Action::InvitePeople
            | Action::ManageMembers
            | Action::ManagePackages
            | Action::SeePrice
            | Action::UseClaude
            | Action::AnswerRequests,
        ) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn administrators_can_do_all_operations() {
        for action in [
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
        ] {
            assert!(allowed(Role::Administrator, action), "{action:?}");
        }
    }

    #[test]
    fn members_do_the_daily_work() {
        assert!(allowed(Role::Member, Action::ReadProjects));
        assert!(allowed(Role::Member, Action::WriteTasks));
        assert!(allowed(Role::Member, Action::DeleteTask { own: true }));
        assert!(allowed(Role::Member, Action::EditDocuments));
        assert!(allowed(Role::Member, Action::UseChat));
        assert!(allowed(Role::Member, Action::ReadLibrary));
        assert!(allowed(Role::Member, Action::AddToLibrary));
        assert!(allowed(Role::Member, Action::WriteTickets));
        assert!(allowed(Role::Member, Action::UsePackages));
    }

    #[test]
    fn members_cannot_change_the_structure_or_delete_the_tasks_of_others() {
        assert!(!allowed(Role::Member, Action::ManageProjects));
        assert!(!allowed(Role::Member, Action::InvitePeople));
        assert!(!allowed(Role::Member, Action::ManageMembers));
        assert!(!allowed(Role::Member, Action::ManagePackages));
        assert!(!allowed(Role::Member, Action::SeePrice));
        assert!(!allowed(Role::Member, Action::UseClaude));
        assert!(!allowed(Role::Member, Action::AnswerRequests));
        assert!(!allowed(Role::Member, Action::DeleteTask { own: false }));
    }
}
