-- The ISBNs of an organization (D532). A number never goes to a second book, so the title stays
-- here when the project is deleted for good.
CREATE TABLE isbns (
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    digits TEXT NOT NULL CHECK (digits ~ '^97[89][0-9]{10}$'),
    number TEXT NOT NULL CHECK (length(number) BETWEEN 13 AND 40),
    title TEXT CHECK (length(title) BETWEEN 1 AND 300),
    form TEXT CHECK (form IN ('print', 'ebook')),
    project_id UUID REFERENCES all_projects (id) ON DELETE SET NULL,
    taken_at TIMESTAMPTZ,
    taken_by UUID REFERENCES users (id) ON DELETE SET NULL,
    PRIMARY KEY (organization_id, digits),
    CHECK ((taken_at IS NULL) = (title IS NULL)),
    CHECK ((taken_at IS NULL) = (form IS NULL)),
    CHECK (taken_at IS NOT NULL OR (project_id IS NULL AND taken_by IS NULL))
);
CREATE INDEX isbns_free ON isbns (organization_id, digits) WHERE taken_at IS NULL;
CREATE INDEX isbns_project ON isbns (project_id) WHERE project_id IS NOT NULL;

ALTER TABLE audit_events DROP CONSTRAINT audit_events_action_check;
ALTER TABLE audit_events ADD CONSTRAINT audit_events_action_check
    CHECK (action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed',
        'member_removed', 'permission_requested', 'permission_allowed', 'permission_refused',
        'project_archived', 'project_deleted', 'project_restored',
        'package_archived', 'package_deleted', 'package_restored',
        'role_made', 'role_edited', 'role_deleted', 'project_assigned', 'project_unassigned',
        'wiki_page_deleted', 'wiki_page_restored',
        'isbns_added', 'isbn_taken', 'isbn_freed', 'isbn_removed'));
