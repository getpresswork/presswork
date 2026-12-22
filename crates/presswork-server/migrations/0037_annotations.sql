CREATE TABLE annotations (
    id UUID PRIMARY KEY,
    edition_id UUID NOT NULL REFERENCES editions (id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page >= 1),
    areas REAL[] NOT NULL CHECK (cardinality(areas) % 4 = 0),
    quote TEXT NOT NULL CHECK (length(quote) <= 10000),
    note TEXT NOT NULL CHECK (length(note) <= 4000),
    shared BOOLEAN NOT NULL,
    author_id UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX annotations_edition ON annotations (edition_id, page);
