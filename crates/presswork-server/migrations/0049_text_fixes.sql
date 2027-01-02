CREATE TABLE text_fixes (
    id UUID PRIMARY KEY,
    file_id UUID NOT NULL REFERENCES library_files (id) ON DELETE CASCADE,
    page INTEGER NOT NULL CHECK (page >= 1),
    place INTEGER NOT NULL CHECK (place >= 0),
    was TEXT NOT NULL CHECK (length(was) BETWEEN 1 AND 1000),
    words TEXT NOT NULL CHECK (length(words) <= 1000),
    author_id UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX text_fixes_page ON text_fixes (file_id, page);

-- The text from the recognition, if "text" has corrections.
ALTER TABLE library_pages ADD COLUMN recognized TEXT;
