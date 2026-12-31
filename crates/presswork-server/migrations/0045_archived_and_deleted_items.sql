-- The server keeps a deleted project for one year, and an administrator can restore it (D509).
-- All queries read the view, so a deleted project cannot show in a list by mistake.
ALTER TABLE projects RENAME TO all_projects;
ALTER TABLE all_projects
    ADD COLUMN state TEXT NOT NULL DEFAULT 'active'
        CHECK (state IN ('active', 'archived', 'deleted')),
    ADD COLUMN state_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ADD COLUMN state_by UUID REFERENCES users (id) ON DELETE SET NULL;
CREATE VIEW projects AS SELECT * FROM all_projects WHERE state <> 'deleted';

ALTER TABLE packages
    ADD COLUMN state TEXT NOT NULL DEFAULT 'active'
        CHECK (state IN ('active', 'archived', 'deleted')),
    ADD COLUMN state_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ADD COLUMN state_by UUID REFERENCES users (id) ON DELETE SET NULL,
    -- A version that is deleted for good keeps its row, because its number must not get
    -- different files later.
    ADD COLUMN has_files BOOLEAN NOT NULL DEFAULT true;
UPDATE packages SET state = 'deleted', state_at = deleted_at, has_files = false
WHERE deleted_at IS NOT NULL;
ALTER TABLE packages DROP COLUMN deleted_at;

ALTER TABLE audit_events DROP CONSTRAINT audit_events_action_check;
ALTER TABLE audit_events ADD CONSTRAINT audit_events_action_check
    CHECK (action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed',
        'member_removed', 'permission_requested', 'permission_allowed', 'permission_refused',
        'project_archived', 'project_deleted', 'project_restored',
        'package_archived', 'package_deleted', 'package_restored'));
