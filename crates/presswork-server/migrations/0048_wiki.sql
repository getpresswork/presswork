-- The wiki of an organization (D526). The text of a page is a document without a project. All
-- queries about projects start from a project, so a page cannot show in them by mistake.
ALTER TABLE documents
    ADD COLUMN organization_id UUID REFERENCES organizations (id) ON DELETE CASCADE,
    ALTER COLUMN project_id DROP NOT NULL,
    ALTER COLUMN path DROP NOT NULL,
    ADD CONSTRAINT documents_place CHECK (
        (project_id IS NOT NULL AND path IS NOT NULL AND organization_id IS NULL)
        OR (project_id IS NULL AND path IS NULL AND organization_id IS NOT NULL)
    );
CREATE INDEX documents_organization ON documents (organization_id)
    WHERE organization_id IS NOT NULL;

-- A page above that is deleted stays here, so the tree is the same after a restore.
CREATE TABLE wiki_pages (
    id UUID PRIMARY KEY REFERENCES documents (id) ON DELETE CASCADE,
    parent_id UUID REFERENCES wiki_pages (id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    deleted_by UUID REFERENCES users (id) ON DELETE SET NULL,
    CHECK (parent_id <> id)
);
CREATE INDEX wiki_pages_parent ON wiki_pages (parent_id);
