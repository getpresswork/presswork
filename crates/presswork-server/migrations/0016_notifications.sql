ALTER TABLE tickets ADD COLUMN assignee_id UUID REFERENCES users (id) ON DELETE SET NULL;

CREATE TABLE notifications (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('assigned', 'mentioned', 'replied')),
    ticket_id UUID NOT NULL REFERENCES tickets (id) ON DELETE CASCADE,
    comment_id UUID REFERENCES ticket_comments (id) ON DELETE CASCADE,
    actor_id UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at TIMESTAMPTZ
);

CREATE INDEX notifications_user ON notifications (user_id, created_at DESC);
