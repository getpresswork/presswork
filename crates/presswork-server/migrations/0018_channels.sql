CREATE TABLE chat_channels (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    general BOOLEAN NOT NULL DEFAULT false,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX chat_channels_name ON chat_channels (organization_id, lower(name));
CREATE UNIQUE INDEX chat_channels_general ON chat_channels (organization_id) WHERE general;

INSERT INTO chat_channels (id, organization_id, name, general)
SELECT gen_random_uuid(), id, 'general', true FROM organizations;

ALTER TABLE chat_messages ADD COLUMN channel_id UUID REFERENCES chat_channels (id) ON DELETE CASCADE;

UPDATE chat_messages SET channel_id = chat_channels.id
FROM chat_channels
WHERE chat_channels.organization_id = chat_messages.organization_id AND chat_channels.general;

ALTER TABLE chat_messages ALTER COLUMN channel_id SET NOT NULL;
CREATE INDEX chat_messages_channel ON chat_messages (channel_id, sent_at);
