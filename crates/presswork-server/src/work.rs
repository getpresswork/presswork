use jiff_sqlx::{Date as SqlDate, Timestamp as SqlTimestamp, ToSqlx};
use presswork_api::{
    AssignedTask, ChecklistItem, Member, Membership, NewTask, PackageDraft, Patch, Permissions,
    Project, ProjectStage, Role, Stage, StageChange, Task, TaskChange, TaskState,
};
use sqlx::types::Json as SqlJson;
use sqlx::{FromRow as _, PgConnection, PgPool, Row as _};
use uuid::Uuid;

use crate::mentions::{self, Text};
use crate::{access, checklists, references};

const MAX_PROJECT_NAME_CHARACTERS: usize = 200;
const MAX_TITLE_CHARACTERS: usize = 300;
const MAX_DESCRIPTION_CHARACTERS: usize = 100_000;
/// The maximum number of tasks in one request, and in one template.
pub(crate) const MAX_NEW_TASKS: usize = 200;
const TASK_COLUMNS: &str = "tasks.id, tasks.project_id, tasks.title, tasks.description, \
                            tasks.state, tasks.assignee_id, tasks.due_date, tasks.created_by, \
                            tasks.created_at, tasks.updated_at, tasks.number, \
                            (SELECT count(*) FROM task_comments \
                            WHERE task_comments.task_id = tasks.id), \
                            (SELECT COALESCE(json_agg(json_build_object(\
                            'id', checklist_items.id, 'text', checklist_items.text, \
                            'done_by', checklist_items.done_by, \
                            'done_at', checklist_items.done_at) \
                            ORDER BY checklist_items.position), '[]') FROM checklist_items \
                            WHERE checklist_items.task_id = tasks.id)";

#[derive(Debug, thiserror::Error)]
pub enum WorkError {
    #[error("a project name must have 1 to 200 characters")]
    InvalidName,
    #[error("a task title must have 1 to 300 characters")]
    InvalidTitle,
    #[error("a task description must have 100,000 characters or fewer")]
    LongDescription,
    #[error("the assignee must be a member who sees the project")]
    AssigneeNotMember,
    #[error("a checklist item must have 1 to 300 characters")]
    InvalidItem,
    #[error("a checklist can have 100 items or fewer")]
    LongChecklist,
    #[error("the number of tasks must be from 1 to 200")]
    TaskCount,
    #[error("the item does not exist")]
    NotFound,
    #[error("the database failed: {0}")]
    Database(#[from] sqlx::Error),
}

type TaskRow = (
    Uuid,
    Uuid,
    String,
    String,
    String,
    Option<Uuid>,
    Option<SqlDate>,
    Option<Uuid>,
    SqlTimestamp,
    SqlTimestamp,
    i64,
    i64,
    SqlJson<Vec<ChecklistItem>>,
);

fn task(row: TaskRow) -> Task {
    let (
        id,
        project_id,
        title,
        description,
        state,
        assignee_id,
        due_date,
        created_by,
        created,
        updated,
        number,
        comment_count,
        SqlJson(checklist),
    ) = row;
    Task {
        id,
        project_id,
        title,
        description,
        state: TaskState::parse(&state).unwrap_or(TaskState::ToDo),
        assignee_id,
        due_date: due_date.map(SqlDate::to_jiff),
        created_by,
        created_at: created.to_jiff(),
        updated_at: updated.to_jiff(),
        number,
        comment_count,
        checklist: Some(checklist),
    }
}

pub async fn task_by_number(
    pool: &PgPool,
    organization_id: Uuid,
    number: i64,
    user_id: Uuid,
) -> Result<Option<Task>, WorkError> {
    let row: Option<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TASK_COLUMNS} FROM tasks JOIN projects ON projects.id = tasks.project_id \
         JOIN project_access ON project_access.project_id = projects.id \
         WHERE projects.organization_id = $1 AND tasks.number = $2 \
         AND project_access.user_id = $3"
    )))
    .bind(organization_id)
    .bind(number)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(task))
}

fn parse_project_name(name: &str) -> Result<&str, WorkError> {
    let name = name.trim();
    if (1..=MAX_PROJECT_NAME_CHARACTERS).contains(&name.chars().count()) {
        Ok(name)
    } else {
        Err(WorkError::InvalidName)
    }
}

pub(crate) fn parse_title(title: &str) -> Result<&str, WorkError> {
    let title = title.trim();
    if (1..=MAX_TITLE_CHARACTERS).contains(&title.chars().count()) {
        Ok(title)
    } else {
        Err(WorkError::InvalidTitle)
    }
}

pub(crate) fn check_description(description: &str) -> Result<(), WorkError> {
    if description.chars().count() > MAX_DESCRIPTION_CHARACTERS {
        return Err(WorkError::LongDescription);
    }
    Ok(())
}

async fn check_assignee(pool: &PgPool, project_id: Uuid, user_id: Uuid) -> Result<(), WorkError> {
    if access::sees_project(pool, project_id, user_id).await? {
        Ok(())
    } else {
        Err(WorkError::AssigneeNotMember)
    }
}

type MembershipRow = (Uuid, String, bool, Option<String>, Vec<String>);

pub async fn memberships(pool: &PgPool, user_id: Uuid) -> Result<Vec<Membership>, WorkError> {
    let rows: Vec<MembershipRow> = sqlx::query_as(
        "SELECT organizations.id, organizations.name, member_rights.administrator, \
         member_rights.role_name, member_rights.permissions FROM member_rights \
         JOIN organizations ON organizations.id = member_rights.organization_id \
         WHERE member_rights.user_id = $1 ORDER BY organizations.name",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(organization_id, name, administrator, role_name, permissions)| Membership {
                organization_id,
                name,
                role: if administrator {
                    Role::Administrator
                } else {
                    Role::Member
                },
                role_name,
                permissions: Some(if administrator {
                    Permissions::all()
                } else {
                    access::permissions_of(&permissions)
                }),
            },
        )
        .collect())
}

pub async fn members(pool: &PgPool, organization_id: Uuid) -> Result<Vec<Member>, WorkError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT users.id, users.name FROM memberships \
         JOIN users ON users.id = memberships.user_id \
         WHERE memberships.organization_id = $1 ORDER BY users.name, users.id",
    )
    .bind(organization_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| Member { id, name })
        .collect())
}

/// The members who can use the library.
pub(crate) async fn library_members(
    pool: &PgPool,
    organization_id: Uuid,
) -> Result<Vec<Member>, WorkError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT users.id, users.name FROM member_rights \
         JOIN users ON users.id = member_rights.user_id \
         WHERE member_rights.organization_id = $1 \
         AND (member_rights.administrator OR 'use_library' = ANY (member_rights.permissions)) \
         ORDER BY users.name, users.id",
    )
    .bind(organization_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| Member { id, name })
        .collect())
}

/// The members who see a project.
pub async fn project_members(pool: &PgPool, project_id: Uuid) -> Result<Vec<Member>, WorkError> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT users.id, users.name FROM project_access \
         JOIN users ON users.id = project_access.user_id \
         WHERE project_access.project_id = $1 ORDER BY users.name, users.id",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| Member { id, name })
        .collect())
}

#[derive(sqlx::FromRow)]
struct ProjectRow {
    id: Uuid,
    organization_id: Uuid,
    name: String,
    package: Option<String>,
    package_base: Option<String>,
}

impl From<ProjectRow> for Project {
    fn from(row: ProjectRow) -> Self {
        Self {
            id: row.id,
            organization_id: row.organization_id,
            name: row.name,
            draft: row
                .package
                .zip(row.package_base)
                .map(|(package, base)| PackageDraft { package, base }),
        }
    }
}

pub async fn create_project(
    pool: &PgPool,
    organization_id: Uuid,
    name: &str,
) -> Result<Project, WorkError> {
    let project = Project {
        id: Uuid::now_v7(),
        organization_id,
        name: parse_project_name(name)?.to_owned(),
        draft: None,
    };
    sqlx::query("INSERT INTO projects (id, organization_id, name) VALUES ($1, $2, $3)")
        .bind(project.id)
        .bind(organization_id)
        .bind(&project.name)
        .execute(pool)
        .await?;
    Ok(project)
}

pub async fn rename_project(
    pool: &PgPool,
    project_id: Uuid,
    name: &str,
) -> Result<Project, WorkError> {
    let renamed: Option<ProjectRow> = sqlx::query_as(
        "UPDATE projects SET name = $2 WHERE id = $1 \
         RETURNING id, organization_id, name, package, package_base",
    )
    .bind(project_id)
    .bind(parse_project_name(name)?)
    .fetch_optional(pool)
    .await?;
    renamed.map(Project::from).ok_or(WorkError::NotFound)
}

/// The projects of the organization that the person sees.
pub async fn projects(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Project>, WorkError> {
    let rows: Vec<ProjectRow> = sqlx::query_as(
        "SELECT id, projects.organization_id, name, package, package_base FROM projects \
         JOIN project_access ON project_access.project_id = projects.id \
         WHERE projects.organization_id = $1 AND project_access.user_id = $2 \
         AND state = 'active' ORDER BY name, id",
    )
    .bind(organization_id)
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Project::from).collect())
}

pub async fn stages(
    pool: &PgPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<ProjectStage>, WorkError> {
    let rows: Vec<(Uuid, String, Option<SqlDate>, SqlTimestamp)> = sqlx::query_as(
        "SELECT project_stages.project_id, project_stages.stage, project_stages.due_date, \
         project_stages.updated_at FROM project_stages \
         JOIN projects ON projects.id = project_stages.project_id \
         JOIN project_access ON project_access.project_id = projects.id \
         WHERE projects.organization_id = $1 AND project_access.user_id = $2 \
         ORDER BY projects.name, projects.id",
    )
    .bind(organization_id)
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(project_id, stage, due_date, updated)| ProjectStage {
            project_id,
            stage: Stage::parse(&stage).unwrap_or_default(),
            due_date: due_date.map(SqlDate::to_jiff),
            updated_at: updated.to_jiff(),
        })
        .collect())
}

pub async fn set_stage(
    pool: &PgPool,
    project_id: Uuid,
    change: &StageChange,
) -> Result<ProjectStage, WorkError> {
    let updated: SqlTimestamp = sqlx::query_scalar(
        "INSERT INTO project_stages (project_id, stage, due_date) VALUES ($1, $2, $3) \
         ON CONFLICT (project_id) DO UPDATE SET stage = EXCLUDED.stage, \
         due_date = EXCLUDED.due_date, updated_at = now() RETURNING updated_at",
    )
    .bind(project_id)
    .bind(change.stage.as_str())
    .bind(change.due_date.map(ToSqlx::to_sqlx))
    .fetch_one(pool)
    .await?;
    Ok(ProjectStage {
        project_id,
        stage: change.stage,
        due_date: change.due_date,
        updated_at: updated.to_jiff(),
    })
}

pub async fn project_organization(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Option<Uuid>, WorkError> {
    Ok(
        sqlx::query_scalar("SELECT organization_id FROM projects WHERE id = $1")
            .bind(project_id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn create_task(
    pool: &PgPool,
    project_id: Uuid,
    created_by: Uuid,
    new: &NewTask,
) -> Result<Task, WorkError> {
    let made = create_tasks(pool, project_id, created_by, std::slice::from_ref(new)).await?;
    made.into_iter().next().ok_or(WorkError::NotFound)
}

/// Makes all the tasks, or none of them.
pub async fn create_tasks(
    pool: &PgPool,
    project_id: Uuid,
    created_by: Uuid,
    new: &[NewTask],
) -> Result<Vec<Task>, WorkError> {
    if !(1..=MAX_NEW_TASKS).contains(&new.len()) {
        return Err(WorkError::TaskCount);
    }
    let checked = new
        .iter()
        .map(|new| {
            check_description(&new.description)?;
            let items = checklists::parse_items(&new.checklist)?;
            Ok((parse_title(&new.title)?, items, new))
        })
        .collect::<Result<Vec<_>, WorkError>>()?;
    let organization_id = project_organization(pool, project_id)
        .await?
        .ok_or(WorkError::NotFound)?;
    for assignee in new.iter().filter_map(|new| new.assignee_id) {
        check_assignee(pool, project_id, assignee).await?;
    }
    let mut transaction = pool.begin().await?;
    let mut made = Vec::with_capacity(checked.len());
    for (title, items, new) in checked {
        let id = Uuid::now_v7();
        let number = references::allocate(&mut transaction, organization_id).await?;
        sqlx::query(
            "INSERT INTO tasks (id, project_id, title, description, state, assignee_id, \
             due_date, created_by, number) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(id)
        .bind(project_id)
        .bind(title)
        .bind(&new.description)
        .bind(TaskState::ToDo.as_str())
        .bind(new.assignee_id)
        .bind(new.due_date.map(ToSqlx::to_sqlx))
        .bind(created_by)
        .bind(number)
        .execute(&mut *transaction)
        .await?;
        checklists::insert(&mut transaction, id, &items).await?;
        mentions::record(&mut transaction, Text::Task, id, &new.description).await?;
        made.push(touched_task(&mut transaction, id).await?);
    }
    transaction.commit().await?;
    Ok(made)
}

/// Sets the time of the last change and gives the task as it is now.
pub(crate) async fn touched_task(
    connection: &mut PgConnection,
    id: Uuid,
) -> Result<Task, WorkError> {
    let row: Option<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE tasks SET updated_at = now() WHERE id = $1 RETURNING {TASK_COLUMNS}"
    )))
    .bind(id)
    .fetch_optional(connection)
    .await?;
    row.map(task).ok_or(WorkError::NotFound)
}

pub async fn tasks(pool: &PgPool, project_id: Uuid) -> Result<Vec<Task>, WorkError> {
    let rows: Vec<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {TASK_COLUMNS} FROM tasks WHERE project_id = $1 ORDER BY number, id"
    )))
    .bind(project_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(task).collect())
}

pub async fn assigned_tasks(pool: &PgPool, user_id: Uuid) -> Result<Vec<AssignedTask>, WorkError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {TASK_COLUMNS}, organizations.id, organizations.name, projects.name FROM tasks \
         JOIN projects ON projects.id = tasks.project_id \
         JOIN organizations ON organizations.id = projects.organization_id \
         JOIN project_access ON project_access.project_id = projects.id \
         AND project_access.user_id = tasks.assignee_id \
         WHERE tasks.assignee_id = $1 AND tasks.state <> $2 AND projects.state = 'active' \
         ORDER BY tasks.due_date NULLS LAST, projects.name, tasks.number, tasks.id"
    )))
    .bind(user_id)
    .bind(TaskState::Done.as_str())
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(AssignedTask {
                organization_id: row.try_get(13)?,
                organization_name: row.try_get(14)?,
                project_name: row.try_get(15)?,
                task: task(TaskRow::from_row(row)?),
            })
        })
        .collect()
}

pub async fn task_owner(
    pool: &PgPool,
    task_id: Uuid,
) -> Result<Option<(Uuid, Option<Uuid>)>, WorkError> {
    Ok(sqlx::query_as(
        "SELECT tasks.project_id, tasks.created_by FROM tasks \
         JOIN projects ON projects.id = tasks.project_id WHERE tasks.id = $1",
    )
    .bind(task_id)
    .fetch_optional(pool)
    .await?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedTask {
    pub task: Task,
    pub previous_assignee: Option<Uuid>,
}

pub async fn update_task(
    pool: &PgPool,
    task_id: Uuid,
    change: &TaskChange,
) -> Result<ChangedTask, WorkError> {
    let title = change.title.as_deref().map(parse_title).transpose()?;
    if let Some(description) = &change.description {
        check_description(description)?;
    }
    let (project_id, _) = task_owner(pool, task_id)
        .await?
        .ok_or(WorkError::NotFound)?;
    if let Patch::Set(assignee) = change.assignee_id {
        check_assignee(pool, project_id, assignee).await?;
    }
    let (assignee_changes, assignee) = patch_parts(change.assignee_id);
    let (due_date_changes, due_date) = patch_parts(change.due_date.map(ToSqlx::to_sqlx));
    let mut transaction = pool.begin().await?;
    let previous_assignee = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT assignee_id FROM tasks WHERE id = $1 FOR UPDATE",
    )
    .bind(task_id)
    .fetch_optional(&mut *transaction)
    .await?
    .flatten();
    let row: Option<TaskRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE tasks SET \
         title = COALESCE($2, title), \
         description = COALESCE($3, description), \
         state = COALESCE($4, state), \
         assignee_id = CASE WHEN $5 THEN $6 ELSE assignee_id END, \
         due_date = CASE WHEN $7 THEN $8 ELSE due_date END, \
         updated_at = now() \
         WHERE id = $1 RETURNING {TASK_COLUMNS}"
    )))
    .bind(task_id)
    .bind(title)
    .bind(change.description.as_deref())
    .bind(change.state.map(TaskState::as_str))
    .bind(assignee_changes)
    .bind(assignee)
    .bind(due_date_changes)
    .bind(due_date)
    .fetch_optional(&mut *transaction)
    .await?;
    if let (Some(_), Some(description)) = (&row, &change.description) {
        mentions::replace(&mut transaction, Text::Task, task_id, description).await?;
    }
    transaction.commit().await?;
    Ok(ChangedTask {
        task: row.map(task).ok_or(WorkError::NotFound)?,
        previous_assignee,
    })
}

fn patch_parts<T>(patch: Patch<T>) -> (bool, Option<T>) {
    match patch {
        Patch::Keep => (false, None),
        Patch::Clear => (true, None),
        Patch::Set(value) => (true, Some(value)),
    }
}

pub async fn delete_task(pool: &PgPool, task_id: Uuid) -> Result<bool, WorkError> {
    let result = sqlx::query("DELETE FROM tasks WHERE id = $1")
        .bind(task_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use presswork_api::Role;

    use super::*;
    use crate::accounts::{User, create_user};
    use crate::links::create_organization;
    use crate::testing::test_database;

    async fn member(pool: &PgPool, organization: Uuid, email: &str, role: Role) -> User {
        let user = create_user(pool, email, "Someone", "correct horse battery")
            .await
            .unwrap();
        sqlx::query("INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)")
            .bind(organization)
            .bind(user.id)
            .bind(role.as_str())
            .execute(pool)
            .await
            .unwrap();
        user
    }

    fn new_task(title: &str) -> NewTask {
        NewTask {
            title: title.to_owned(),
            ..NewTask::default()
        }
    }

    #[test]
    fn each_stage_has_its_name() {
        for stage in Stage::ALL {
            assert_eq!(Stage::parse(stage.as_str()), Some(stage));
        }
        assert_eq!(Stage::parse("lost"), None);
    }

    #[tokio::test]
    async fn the_stage_of_a_project_changes_and_shows_in_the_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let other = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        let ann = crate::testing::member(&database.pool, press.id, "ann@example.com", "Ann").await;
        let atlas = create_project(&database.pool, press.id, "Atlas")
            .await
            .unwrap();
        let notes = create_project(&database.pool, press.id, "Notes")
            .await
            .unwrap();
        let hidden = create_project(&database.pool, other.id, "Hidden")
            .await
            .unwrap();
        for project in [atlas.id, hidden.id] {
            set_stage(
                &database.pool,
                project,
                &StageChange {
                    stage: Stage::Editing,
                    due_date: None,
                },
            )
            .await
            .unwrap();
        }

        let changed = set_stage(
            &database.pool,
            atlas.id,
            &StageChange {
                stage: Stage::Proofs,
                due_date: Some(date(2027, 3, 1)),
            },
        )
        .await
        .unwrap();
        let listed = stages(&database.pool, press.id, ann).await.unwrap();

        assert_eq!(changed.stage, Stage::Proofs);
        assert_eq!(listed, [changed]);
        assert!(listed.iter().all(|stage| stage.project_id != notes.id));
    }

    #[test]
    fn a_title_needs_1_to_300_characters() {
        assert!(matches!(parse_title("  "), Err(WorkError::InvalidTitle)));
        assert!(matches!(
            parse_title(&"x".repeat(301)),
            Err(WorkError::InvalidTitle)
        ));
        assert_eq!(parse_title(" Proof the cover ").unwrap(), "Proof the cover");
    }

    #[tokio::test]
    async fn a_user_sees_their_organizations_with_their_roles() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let guild = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();
        let ann = member(
            &database.pool,
            press.id,
            "ann@example.com",
            Role::Administrator,
        )
        .await;
        sqlx::query(
            "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, 'member')",
        )
        .bind(guild.id)
        .bind(ann.id)
        .execute(&database.pool)
        .await
        .unwrap();

        let memberships = memberships(&database.pool, ann.id).await.unwrap();

        let summary: Vec<(&str, Role)> = memberships
            .iter()
            .map(|membership| (membership.name.as_str(), membership.role))
            .collect();
        assert_eq!(
            summary,
            [
                ("Binders Guild", Role::Member),
                ("Field Press", Role::Administrator)
            ]
        );
    }

    #[tokio::test]
    async fn projects_belong_to_their_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let guild = create_organization(&database.pool, "Binders Guild")
            .await
            .unwrap();

        let ann = crate::testing::member(&database.pool, press.id, "ann@example.com", "Ann").await;

        let project = create_project(&database.pool, press.id, "Field Notes")
            .await
            .unwrap();
        let renamed = rename_project(&database.pool, project.id, "Field Notes, 2nd edition")
            .await
            .unwrap();

        assert_eq!(
            projects(&database.pool, press.id, ann).await.unwrap(),
            std::slice::from_ref(&renamed)
        );
        assert_eq!(projects(&database.pool, guild.id, ann).await.unwrap(), []);
        assert_eq!(renamed.name, "Field Notes, 2nd edition");
        assert_eq!(
            project_organization(&database.pool, project.id)
                .await
                .unwrap(),
            Some(press.id)
        );
    }

    #[tokio::test]
    async fn tasks_together_get_numbers_in_their_sequence_and_come_all_or_none() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.org", Role::Member).await;
        let notes = create_project(pool, press.id, "Notes").await.unwrap();
        let with_items = NewTask {
            checklist: vec!["Spine".to_owned()],
            ..new_task("Proof the cover")
        };

        let made = create_tasks(pool, notes.id, ann.id, &[with_items, new_task("Print")])
            .await
            .unwrap();
        let refused =
            create_tasks(pool, notes.id, ann.id, &[new_task("Bind"), new_task(" ")]).await;

        assert!(matches!(refused, Err(WorkError::InvalidTitle)));
        assert_eq!(made[1].number, made[0].number + 1);
        assert_eq!(made[0].checklist.as_ref().unwrap()[0].text, "Spine");
        assert_eq!(made[1].checklist, Some(vec![]));
        assert_eq!(tasks(pool, notes.id).await.unwrap(), made);
        let none = create_tasks(pool, notes.id, ann.id, &[]).await;
        assert!(matches!(none, Err(WorkError::TaskCount)));
    }

    #[tokio::test]
    async fn a_new_task_starts_to_do_with_its_fields() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let ann = member(&database.pool, press.id, "ann@example.com", Role::Member).await;
        let project = create_project(&database.pool, press.id, "Field Notes")
            .await
            .unwrap();

        let task = create_task(
            &database.pool,
            project.id,
            ann.id,
            &NewTask {
                title: "Proof the cover".to_owned(),
                description: "Check the **spine** width.".to_owned(),
                assignee_id: Some(ann.id),
                due_date: Some(date(2026, 11, 23)),
                checklist: Vec::new(),
            },
        )
        .await
        .unwrap();

        assert_eq!(task.state, TaskState::ToDo);
        assert_eq!(task.created_by, Some(ann.id));
        assert_eq!(task.assignee_id, Some(ann.id));
        assert_eq!(task.due_date, Some(date(2026, 11, 23)));
        assert_eq!(tasks(&database.pool, project.id).await.unwrap(), [task]);
    }

    #[tokio::test]
    async fn a_task_change_sets_only_the_given_fields() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let ann = member(&database.pool, press.id, "ann@example.com", Role::Member).await;
        let project = create_project(&database.pool, press.id, "Field Notes")
            .await
            .unwrap();
        let task = create_task(
            &database.pool,
            project.id,
            ann.id,
            &NewTask {
                due_date: Some(date(2026, 11, 23)),
                ..new_task("Proof the cover")
            },
        )
        .await
        .unwrap();

        let ChangedTask {
            task: changed,
            previous_assignee,
        } = update_task(
            &database.pool,
            task.id,
            &TaskChange {
                state: Some(TaskState::Done),
                assignee_id: Patch::Set(ann.id),
                due_date: Patch::Clear,
                ..TaskChange::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(changed.title, "Proof the cover");
        assert_eq!(changed.state, TaskState::Done);
        assert_eq!(changed.assignee_id, Some(ann.id));
        assert_eq!(changed.due_date, None);
        assert!(changed.updated_at >= task.updated_at);
        assert_eq!(previous_assignee, None);
        let cleared = update_task(
            &database.pool,
            task.id,
            &TaskChange {
                assignee_id: Patch::Clear,
                ..TaskChange::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(cleared.previous_assignee, Some(ann.id));
        assert_eq!(cleared.task.assignee_id, None);
    }

    #[tokio::test]
    async fn the_open_tasks_of_a_person_come_from_all_projects_by_due_date() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let guild = create_organization(pool, "Binders Guild").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", Role::Member).await;
        let bob = member(pool, press.id, "bob@example.com", Role::Member).await;
        sqlx::query(
            "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, 'member')",
        )
        .bind(guild.id)
        .bind(ann.id)
        .execute(pool)
        .await
        .unwrap();
        let notes = create_project(pool, press.id, "Field Notes").await.unwrap();
        let spring = create_project(pool, guild.id, "Spring List").await.unwrap();
        let mut last = None;
        for (project, title, person, due) in [
            (&notes, "Find a title", Some(ann.id), None),
            (
                &notes,
                "Proof the cover",
                Some(ann.id),
                Some(date(2026, 12, 24)),
            ),
            (
                &spring,
                "Sew the sheets",
                Some(ann.id),
                Some(date(2026, 12, 20)),
            ),
            (
                &notes,
                "Order the paper",
                Some(bob.id),
                Some(date(2026, 12, 1)),
            ),
            (&notes, "Print the proofs", None, Some(date(2026, 12, 1))),
            (
                &notes,
                "Add the plates",
                Some(ann.id),
                Some(date(2026, 12, 1)),
            ),
        ] {
            let task = create_task(
                pool,
                project.id,
                bob.id,
                &NewTask {
                    assignee_id: person,
                    due_date: due,
                    ..new_task(title)
                },
            )
            .await
            .unwrap();
            last = Some(task.id);
        }
        let change = TaskChange {
            state: Some(TaskState::Done),
            ..TaskChange::default()
        };
        update_task(pool, last.unwrap(), &change).await.unwrap();

        let found = assigned_tasks(pool, ann.id).await.unwrap();

        let summary: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|assigned| {
                (
                    assigned.organization_name.as_str(),
                    assigned.project_name.as_str(),
                    assigned.task.title.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("Binders Guild", "Spring List", "Sew the sheets"),
                ("Field Press", "Field Notes", "Proof the cover"),
                ("Field Press", "Field Notes", "Find a title"),
            ]
        );
        assert_eq!(found[0].organization_id, guild.id);

        sqlx::query("DELETE FROM memberships WHERE organization_id = $1 AND user_id = $2")
            .bind(press.id)
            .bind(ann.id)
            .execute(pool)
            .await
            .unwrap();
        let left = assigned_tasks(pool, ann.id).await.unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].task.title, "Sew the sheets");
    }

    #[tokio::test]
    async fn the_members_of_an_organization_come_in_name_order() {
        let Some(database) = test_database().await else {
            return;
        };
        let pool = &database.pool;
        let press = create_organization(pool, "Field Press").await.unwrap();
        let other = create_organization(pool, "Other Press").await.unwrap();
        let ann = member(pool, press.id, "ann@example.com", Role::Member).await;
        member(pool, other.id, "bob@example.com", Role::Member).await;

        let found = members(pool, press.id).await.unwrap();

        assert_eq!(
            found,
            [Member {
                id: ann.id,
                name: ann.name.clone()
            }]
        );
    }

    #[tokio::test]
    async fn an_assignee_must_be_a_member_of_the_organization() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let ann = member(&database.pool, press.id, "ann@example.com", Role::Member).await;
        let outsider = create_user(
            &database.pool,
            "bob@example.com",
            "Bob",
            "correct horse battery",
        )
        .await
        .unwrap();
        let project = create_project(&database.pool, press.id, "Field Notes")
            .await
            .unwrap();
        let task = create_task(
            &database.pool,
            project.id,
            ann.id,
            &new_task("Proof the cover"),
        )
        .await
        .unwrap();

        let created = create_task(
            &database.pool,
            project.id,
            ann.id,
            &NewTask {
                assignee_id: Some(outsider.id),
                ..new_task("Print the proofs")
            },
        )
        .await;
        let changed = update_task(
            &database.pool,
            task.id,
            &TaskChange {
                assignee_id: Patch::Set(outsider.id),
                ..TaskChange::default()
            },
        )
        .await;

        assert!(matches!(created, Err(WorkError::AssigneeNotMember)));
        assert!(matches!(changed, Err(WorkError::AssigneeNotMember)));
    }

    #[tokio::test]
    async fn a_task_knows_its_project_and_creator_until_it_is_deleted() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = create_organization(&database.pool, "Field Press")
            .await
            .unwrap();
        let ann = member(&database.pool, press.id, "ann@example.com", Role::Member).await;
        let project = create_project(&database.pool, press.id, "Field Notes")
            .await
            .unwrap();
        let task = create_task(
            &database.pool,
            project.id,
            ann.id,
            &new_task("Proof the cover"),
        )
        .await
        .unwrap();

        assert_eq!(
            task_owner(&database.pool, task.id).await.unwrap(),
            Some((project.id, Some(ann.id)))
        );
        assert!(delete_task(&database.pool, task.id).await.unwrap());
        assert_eq!(task_owner(&database.pool, task.id).await.unwrap(), None);
        assert!(!delete_task(&database.pool, task.id).await.unwrap());
    }
}
