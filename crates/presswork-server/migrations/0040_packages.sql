-- A deleted version keeps its row, because its number must not get different files later.
CREATE TABLE packages (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    description TEXT,
    authors TEXT[] NOT NULL,
    license TEXT,
    repository TEXT,
    compiler TEXT,
    size BIGINT NOT NULL,
    sha256 BYTEA NOT NULL,
    published_by UUID REFERENCES users (id) ON DELETE SET NULL,
    published_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    UNIQUE (organization_id, name, version)
);
