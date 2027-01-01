-- An administrator makes roles with switches (D465), and a role can see only assigned
-- projects (D471).
CREATE TABLE roles (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 60),
    permissions TEXT[] NOT NULL DEFAULT '{}',
    -- A member without a role of their own has this one.
    standard BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX roles_name ON roles (organization_id, lower(name));
CREATE UNIQUE INDEX roles_standard ON roles (organization_id) WHERE standard;

ALTER TABLE memberships ADD COLUMN role_id UUID REFERENCES roles (id);
CREATE INDEX memberships_role ON memberships (role_id);
ALTER TABLE invites ADD COLUMN role_id UUID REFERENCES roles (id) ON DELETE SET NULL;

-- The roles of a new organization. An editor can do what each member could do before.
CREATE FUNCTION add_ready_roles(organization UUID) RETURNS VOID LANGUAGE sql AS $$
    INSERT INTO roles (id, organization_id, name, permissions, standard) VALUES
        (gen_random_uuid(), organization, 'Editor',
            ARRAY['see_all_projects', 'edit_text', 'use_library', 'use_chat'], true),
        (gen_random_uuid(), organization, 'Reviewer',
            ARRAY['see_all_projects', 'use_library', 'use_chat'], false),
        (gen_random_uuid(), organization, 'Freelancer', ARRAY['edit_text', 'use_chat'], false)
$$;
SELECT add_ready_roles(id) FROM organizations;

CREATE TABLE project_members (
    project_id UUID NOT NULL REFERENCES all_projects (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (project_id, user_id)
);
CREATE INDEX project_members_user ON project_members (user_id);

CREATE VIEW member_rights AS
SELECT memberships.organization_id, memberships.user_id,
    memberships.role = 'administrator' AS administrator,
    roles.id AS role_id, roles.name AS role_name,
    COALESCE(roles.permissions, '{}') AS permissions
FROM memberships
LEFT JOIN roles ON roles.organization_id = memberships.organization_id
    AND memberships.role <> 'administrator'
    AND (roles.id = memberships.role_id OR (memberships.role_id IS NULL AND roles.standard));

-- Each query that gives something about a project to a person reads this view. So a hidden
-- project cannot show in a list by mistake.
CREATE VIEW project_access AS
SELECT all_projects.id AS project_id, member_rights.*
FROM all_projects
JOIN member_rights ON member_rights.organization_id = all_projects.organization_id
WHERE member_rights.administrator
    OR 'see_all_projects' = ANY (member_rights.permissions)
    OR EXISTS (SELECT FROM project_members
        WHERE project_members.project_id = all_projects.id
        AND project_members.user_id = member_rights.user_id);

-- The public channels can contain the names of all projects. So a person who sees only
-- assigned projects gets only the channels with this person as a member.
CREATE VIEW channel_access AS
SELECT chat_channels.id AS channel_id, member_rights.organization_id, member_rights.user_id
FROM chat_channels
JOIN member_rights ON member_rights.organization_id = chat_channels.organization_id
WHERE (member_rights.administrator OR 'use_chat' = ANY (member_rights.permissions))
    AND CASE WHEN chat_channels.direct OR chat_channels.private
        THEN EXISTS (SELECT FROM chat_channel_members
            WHERE chat_channel_members.channel_id = chat_channels.id
            AND chat_channel_members.user_id = member_rights.user_id)
        ELSE member_rights.administrator
            OR 'see_all_projects' = ANY (member_rights.permissions)
        END;

ALTER TABLE audit_events DROP CONSTRAINT audit_events_action_check;
ALTER TABLE audit_events ADD CONSTRAINT audit_events_action_check
    CHECK (action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed',
        'member_removed', 'permission_requested', 'permission_allowed', 'permission_refused',
        'project_archived', 'project_deleted', 'project_restored',
        'package_archived', 'package_deleted', 'package_restored',
        'role_made', 'role_edited', 'role_deleted', 'project_assigned', 'project_unassigned'));
