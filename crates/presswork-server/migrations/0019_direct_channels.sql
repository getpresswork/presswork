ALTER TABLE chat_channels ADD COLUMN direct BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE chat_channels ADD COLUMN members_key TEXT;
ALTER TABLE chat_channels ADD CONSTRAINT chat_channels_direct_key
    CHECK ((direct AND members_key IS NOT NULL AND NOT general) OR (NOT direct AND members_key IS NULL));

DROP INDEX chat_channels_name;
CREATE UNIQUE INDEX chat_channels_name ON chat_channels (organization_id, lower(name)) WHERE NOT direct;
CREATE UNIQUE INDEX chat_channels_members ON chat_channels (organization_id, members_key) WHERE direct;

CREATE TABLE chat_channel_members (
    channel_id UUID NOT NULL REFERENCES chat_channels (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    PRIMARY KEY (channel_id, user_id)
);

CREATE INDEX chat_channel_members_user ON chat_channel_members (user_id);
