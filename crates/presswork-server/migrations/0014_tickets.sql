CREATE TABLE tickets (
    id UUID PRIMARY KEY,
    document_id UUID NOT NULL REFERENCES documents (id) ON DELETE CASCADE,
    anchor_start BYTEA NOT NULL CHECK (length(anchor_start) BETWEEN 1 AND 256),
    anchor_end BYTEA NOT NULL CHECK (length(anchor_end) BETWEEN 1 AND 256),
    quote TEXT NOT NULL CHECK (length(quote) <= 2000),
    state TEXT NOT NULL CHECK (state IN ('open', 'resolved')),
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX tickets_document ON tickets (document_id, created_at);

CREATE TABLE ticket_comments (
    id UUID PRIMARY KEY,
    ticket_id UUID NOT NULL REFERENCES tickets (id) ON DELETE CASCADE,
    author_id UUID REFERENCES users (id) ON DELETE SET NULL,
    text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 10000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX ticket_comments_ticket ON ticket_comments (ticket_id, created_at);