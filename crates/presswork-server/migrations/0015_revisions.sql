CREATE TABLE revisions (
    id UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    message TEXT NOT NULL CHECK (length(message) BETWEEN 1 AND 200),
    created_by UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX revisions_project ON revisions (project_id, created_at);

CREATE TABLE revision_documents (
    revision_id UUID NOT NULL REFERENCES revisions (id) ON DELETE CASCADE,
    document_id UUID NOT NULL REFERENCES documents (id) ON DELETE CASCADE,
    frontiers BYTEA NOT NULL,
    PRIMARY KEY (revision_id, document_id)
);