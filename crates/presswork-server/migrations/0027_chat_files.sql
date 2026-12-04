ALTER TABLE chat_messages ADD COLUMN file_id UUID UNIQUE;
ALTER TABLE chat_messages ADD COLUMN file_name TEXT;
ALTER TABLE chat_messages ADD COLUMN file_type TEXT;
ALTER TABLE chat_messages ADD COLUMN file_size BIGINT;
ALTER TABLE chat_messages ADD CONSTRAINT chat_messages_file CHECK (
    (file_id IS NULL) = (file_name IS NULL)
    AND (file_id IS NULL) = (file_type IS NULL)
    AND (file_id IS NULL) = (file_size IS NULL)
);