#[cfg(test)]
mod smoke {
    use std::time::Duration;

    use presswork_api::live::{ClientMessage, ServerMessage};
    use presswork_api::{Anchor, AuditAction, NewInvite, NewTicket, NotificationKind, Role};
    use presswork_client::{Api, Live};
    use presswork_sync::TextDocument;
    use presswork_text::{ChangeSet, Edit, Position};
    use uuid::Uuid;

    const ANSWER_TIME: Duration = Duration::from_secs(10);
    const PASSWORD: &str = "correct horse battery";

    struct Team {
        server: String,
        api: Api,
        ann: String,
        bob: String,
        bob_email: String,
        organization: Uuid,
        server_admin: bool,
    }

    fn setting(name: &str) -> String {
        std::env::var(name).unwrap_or_else(|_| panic!("set {name} to run the smoke test"))
    }

    async fn next(live: &mut Live) -> ServerMessage {
        tokio::time::timeout(ANSWER_TIME, live.receive())
            .await
            .expect("the server answered in time")
            .expect("the message is valid")
            .expect("the connection is open")
    }

    async fn until(live: &mut Live, wanted: impl Fn(&ServerMessage) -> bool) -> ServerMessage {
        loop {
            let message = next(live).await;
            if wanted(&message) {
                return message;
            }
        }
    }

    async fn subscribe(live: &mut Live, document: Uuid) -> TextDocument {
        let mut text = TextDocument::new();
        live.send(&ClientMessage::Subscribe {
            document,
            version: text.version(),
        })
        .await
        .unwrap();
        let ServerMessage::Subscribed { data, .. } = until(live, |message| {
            matches!(message, ServerMessage::Subscribed { .. })
        })
        .await
        else {
            unreachable!();
        };
        text.import(&data).unwrap();
        text
    }

    async fn team() -> Team {
        let server = setting("PRESSWORK_SMOKE_SERVER");
        let api = Api::new(&server).unwrap();
        let ann = api
            .sign_in(
                &setting("PRESSWORK_SMOKE_EMAIL"),
                &setting("PRESSWORK_SMOKE_PASSWORD"),
                "Smoke test",
                None,
            )
            .await
            .unwrap()
            .token;
        let server_admin = api.me(&ann).await.unwrap().server_admin;
        let organization = api
            .organizations(&ann)
            .await
            .unwrap()
            .into_iter()
            .find(|membership| membership.role == Role::Administrator)
            .expect("the smoke user administers an organization")
            .organization_id;
        let bob_email = format!("smoke-{}@example.com", Uuid::now_v7().simple());
        let invite = api
            .create_invite(
                &ann,
                organization,
                &NewInvite {
                    email: bob_email.clone(),
                    role: Role::Member,
                    role_id: None,
                },
            )
            .await
            .unwrap();
        let joined = api
            .accept_invite(&invite.token, "Smoke Bob", PASSWORD, "Smoke test", None)
            .await
            .unwrap();
        assert_eq!(joined.user_name, "Smoke Bob");
        Team {
            server,
            api,
            ann,
            bob: joined.token,
            bob_email,
            organization,
            server_admin,
        }
    }

    async fn edit_and_chat(team: &Team, document: Uuid) -> Uuid {
        let mut ann = Live::connect(&team.server, &team.ann).await.unwrap();
        let mut bob = Live::connect(&team.server, &team.bob).await.unwrap();
        let mut ann_text = subscribe(&mut ann, document).await;
        let mut bob_text = subscribe(&mut bob, document).await;
        let data = ann_text
            .apply(
                &ChangeSet::new(0, [Edit::insert(Position::new(0), "= Field Notes\n")]).unwrap(),
                None,
            )
            .unwrap();
        ann.send(&ClientMessage::Updates {
            document,
            id: 1,
            data,
        })
        .await
        .unwrap();
        until(&mut ann, |message| {
            matches!(message, ServerMessage::Ack { .. })
        })
        .await;
        let ServerMessage::Updates { data, .. } = until(&mut bob, |message| {
            matches!(message, ServerMessage::Updates { .. })
        })
        .await
        else {
            unreachable!();
        };
        bob_text.import(&data).unwrap();
        assert_eq!(bob_text.text(), "= Field Notes\n");

        for live in [&mut ann, &mut bob] {
            live.send(&ClientMessage::Join {
                organization: team.organization,
                channel: None,
            })
            .await
            .unwrap();
            until(live, |message| {
                matches!(message, ServerMessage::Joined { .. })
            })
            .await;
        }
        ann.send(&ClientMessage::Say {
            organization: team.organization,
            channel: None,
            text: "The proofs are ready.".to_owned(),
            reply_to: None,
        })
        .await
        .unwrap();
        let ServerMessage::Said { message } = until(&mut bob, |message| {
            matches!(message, ServerMessage::Said { .. })
        })
        .await
        else {
            unreachable!();
        };
        assert_eq!(message.text, "The proofs are ready.");
        bob.user()
    }

    async fn ticket_and_revision(team: &Team, project: Uuid, document: Uuid) {
        let api = &team.api;
        let ticket = api
            .create_ticket(
                &team.ann,
                document,
                &NewTicket {
                    anchor: Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "Field".to_owned(),
                    },
                    text: "Is this the title?".to_owned(),
                },
            )
            .await
            .unwrap();
        api.comment_ticket(&team.ann, ticket.id, "@Smoke Bob please look.")
            .await
            .unwrap();
        let notifications = api.notifications(&team.bob).await.unwrap();
        assert!(
            notifications
                .iter()
                .any(|notification| notification.kind == NotificationKind::Mentioned),
            "{notifications:?}"
        );
        let revision = api
            .create_revision(&team.ann, project, "First proofs")
            .await
            .unwrap();
        let text = api
            .revision_text(&team.bob, revision.id, document)
            .await
            .unwrap();
        assert_eq!(text.text, "= Field Notes\n");
    }

    async fn administration(team: &Team, bob_id: Uuid, project: Uuid) {
        let api = &team.api;
        let overview = api.overview(&team.ann, team.organization).await.unwrap();
        assert!(
            overview.projects >= 1 && overview.open_tickets >= 1,
            "{overview:?}"
        );
        let events = api.audit(&team.ann, team.organization).await.unwrap();
        assert!(events.iter().any(|event| {
            event.action == AuditAction::InviteAccepted && event.subject == "Smoke Bob"
        }));
        assert!(api.overview(&team.bob, team.organization).await.is_err());
        if team.server_admin {
            let server = api.server_overview(&team.ann).await.unwrap();
            assert!(server.users >= 2 && server.organizations >= 1, "{server:?}");
            let users = api.server_users(&team.ann).await.unwrap();
            assert!(users.iter().any(|user| user.email == team.bob_email));
        }
        api.remove_member(&team.ann, team.organization, bob_id)
            .await
            .unwrap();
        assert!(api.documents(&team.bob, project).await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs a running Presswork server: PRESSWORK_SMOKE_SERVER, PRESSWORK_SMOKE_EMAIL, PRESSWORK_SMOKE_PASSWORD"]
    async fn a_team_works_together_on_a_real_server() {
        let team = team().await;
        let project = team
            .api
            .create_project(
                &team.ann,
                team.organization,
                &format!("Smoke {}", Uuid::now_v7().simple()),
            )
            .await
            .unwrap();
        let document = team
            .api
            .create_document(&team.ann, project.id, "main.typ")
            .await
            .unwrap();

        let bob_id = edit_and_chat(&team, document.id).await;
        ticket_and_revision(&team, project.id, document.id).await;
        administration(&team, bob_id, project.id).await;
    }
}
