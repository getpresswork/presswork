ALTER TABLE notifications
    ADD COLUMN proof_comment_id UUID REFERENCES proof_comments (id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_target;
ALTER TABLE notifications ADD CONSTRAINT notifications_target
    CHECK (num_nonnulls(ticket_id, message_id, task_id, proof_comment_id) = 1);
