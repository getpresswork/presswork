CREATE TABLE task_comments (
    id UUID PRIMARY KEY,
    task_id UUID NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    author_id UUID REFERENCES users (id) ON DELETE SET NULL,
    text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 10000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX task_comments_task ON task_comments (task_id, created_at);

ALTER TABLE notifications
    ADD COLUMN task_comment_id UUID REFERENCES task_comments (id) ON DELETE CASCADE;
