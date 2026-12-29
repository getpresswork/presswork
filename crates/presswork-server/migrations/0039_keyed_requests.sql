-- The requests that made a new item and had a key. A repeated request gets the first answer.
CREATE TABLE keyed_requests (
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    key UUID NOT NULL,
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Without an answer, the first request still runs or it was interrupted.
    status SMALLINT,
    answer BYTEA,
    PRIMARY KEY (user_id, key),
    CHECK ((status IS NULL) = (answer IS NULL))
);

CREATE INDEX keyed_requests_started_at ON keyed_requests (started_at);
