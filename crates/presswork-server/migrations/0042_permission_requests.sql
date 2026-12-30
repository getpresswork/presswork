CREATE TABLE permission_requests (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission IN ('see_price')),
    reason TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    answer TEXT CHECK (answer IN ('day', 'week', 'refused')),
    answered_by UUID REFERENCES users (id) ON DELETE SET NULL,
    answered_at TIMESTAMPTZ,
    ends_at TIMESTAMPTZ
);

-- A person has one request at a time that waits.
CREATE UNIQUE INDEX permission_requests_waiting
    ON permission_requests (project_id, user_id, permission) WHERE answer IS NULL;
CREATE INDEX permission_requests_ends ON permission_requests (user_id, project_id, ends_at);

ALTER TABLE notifications
    ADD COLUMN permission_request_id UUID REFERENCES permission_requests (id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_target;
ALTER TABLE notifications ADD CONSTRAINT notifications_target
    CHECK (num_nonnulls(ticket_id, message_id, task_id, proof_comment_id, annotation_reply_id,
        permission_request_id) = 1);
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN ('assigned', 'mentioned', 'replied', 'chat_mentioned', 'task_assigned',
        'permission_requested', 'permission_answered'));

ALTER TABLE audit_events DROP CONSTRAINT audit_events_action_check;
ALTER TABLE audit_events ADD CONSTRAINT audit_events_action_check
    CHECK (action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed',
        'member_removed', 'permission_requested', 'permission_allowed', 'permission_refused'));
