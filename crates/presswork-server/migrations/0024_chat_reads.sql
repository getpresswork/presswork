CREATE TABLE chat_reads (
    channel_id UUID NOT NULL REFERENCES chat_channels (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    read_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (channel_id, user_id)
);
