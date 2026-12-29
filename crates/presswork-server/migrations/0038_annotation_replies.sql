CREATE TABLE annotation_replies (
    id UUID PRIMARY KEY,
    annotation_id UUID NOT NULL REFERENCES annotations (id) ON DELETE CASCADE,
    author_id UUID REFERENCES users (id) ON DELETE SET NULL,
    text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 4000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX annotation_replies_annotation ON annotation_replies (annotation_id, created_at);

ALTER TABLE notifications
    ADD COLUMN annotation_reply_id UUID REFERENCES annotation_replies (id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_target;
ALTER TABLE notifications ADD CONSTRAINT notifications_target
    CHECK (num_nonnulls(ticket_id, message_id, task_id, proof_comment_id, annotation_reply_id) = 1);
