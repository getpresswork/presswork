CREATE TABLE audit_events (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    actor_id UUID REFERENCES users (id) ON DELETE SET NULL,
    actor_name TEXT,
    action TEXT NOT NULL CHECK (
        action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed', 'member_removed')
    ),
    subject TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX audit_events_organization ON audit_events (organization_id, created_at DESC);