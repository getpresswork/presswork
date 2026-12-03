ALTER TABLE chat_messages ADD COLUMN reply_to UUID REFERENCES chat_messages (id) ON DELETE CASCADE;

CREATE INDEX chat_messages_reply_to ON chat_messages (reply_to) WHERE reply_to IS NOT NULL;
