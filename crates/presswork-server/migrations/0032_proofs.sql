CREATE TABLE proofs (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    token_hash BYTEA NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL,
    closed_at TIMESTAMPTZ
);

CREATE INDEX proofs_project ON proofs (project_id, created_at);

CREATE TABLE proof_pages (
    proof_id UUID NOT NULL REFERENCES proofs (id) ON DELETE CASCADE,
    number INTEGER NOT NULL CHECK (number > 0),
    text TEXT NOT NULL,
    width INTEGER,
    height INTEGER,
    PRIMARY KEY (proof_id, number)
);

CREATE TABLE proof_comments (
    id UUID PRIMARY KEY,
    proof_id UUID NOT NULL REFERENCES proofs (id) ON DELETE CASCADE,
    page INTEGER NOT NULL,
    x DOUBLE PRECISION CHECK (x BETWEEN 0 AND 1),
    y DOUBLE PRECISION CHECK (y BETWEEN 0 AND 1),
    author_name TEXT NOT NULL CHECK (length(author_name) BETWEEN 1 AND 80),
    text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 5000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (proof_id, page) REFERENCES proof_pages (proof_id, number) ON DELETE CASCADE,
    CHECK ((x IS NULL) = (y IS NULL))
);

CREATE INDEX proof_comments_proof ON proof_comments (proof_id, page, created_at);
