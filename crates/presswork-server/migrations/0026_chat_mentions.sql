ALTER TABLE notifications ALTER COLUMN ticket_id DROP NOT NULL;
ALTER TABLE notifications ADD COLUMN message_id UUID REFERENCES chat_messages (id) ON DELETE CASCADE;
ALTER TABLE notifications DROP CONSTRAINT notifications_kind_check;
ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN ('assigned', 'mentioned', 'replied', 'chat_mentioned'));
ALTER TABLE notifications ADD CONSTRAINT notifications_target
    CHECK ((ticket_id IS NULL) <> (message_id IS NULL));
