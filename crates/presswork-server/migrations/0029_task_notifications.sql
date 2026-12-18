ALTER TABLE notifications ADD COLUMN task_id UUID REFERENCES tasks (id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN ('assigned', 'mentioned', 'replied', 'chat_mentioned', 'task_assigned'));
ALTER TABLE notifications DROP CONSTRAINT notifications_target;
ALTER TABLE notifications ADD CONSTRAINT notifications_target
    CHECK (num_nonnulls(ticket_id, message_id, task_id) = 1);
