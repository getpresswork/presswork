ALTER TABLE chat_channels ADD COLUMN private BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE chat_channels ADD CONSTRAINT chat_channels_private
    CHECK (NOT (private AND (direct OR general)));
