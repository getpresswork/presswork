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
-- The number is from the sequence of the tasks and the tickets (D228).
-- The words are a copy of the live text for the search and the mentions, and folded has them
-- without capitals and accents. They have all changes up to words_sequence. The server reads
-- the later ones when it needs the words.
CREATE TABLE wiki_pages (
    id UUID PRIMARY KEY REFERENCES documents (id) ON DELETE CASCADE,
    parent_id UUID REFERENCES wiki_pages (id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    number BIGINT NOT NULL CHECK (number > 0),
    words TEXT NOT NULL DEFAULT '',
    folded TEXT NOT NULL DEFAULT '',
    words_sequence BIGINT NOT NULL DEFAULT 0,
    deleted_by UUID REFERENCES users (id) ON DELETE SET NULL,
    CHECK (parent_id <> id)
);
CREATE INDEX wiki_pages_parent ON wiki_pages (parent_id);
CREATE INDEX wiki_pages_number ON wiki_pages (number);

ALTER TABLE audit_events DROP CONSTRAINT audit_events_action_check;
ALTER TABLE audit_events ADD CONSTRAINT audit_events_action_check
    CHECK (action IN ('invite_made', 'invite_revoked', 'invite_accepted', 'role_changed',
        'member_removed', 'permission_requested', 'permission_allowed', 'permission_refused',
        'project_archived', 'project_deleted', 'project_restored',
        'package_archived', 'package_deleted', 'package_restored',
        'role_made', 'role_edited', 'role_deleted', 'project_assigned', 'project_unassigned',
        'wiki_page_deleted', 'wiki_page_restored'));

-- The places that name a number, as ticket_mentions does for the tickets. A text from before
-- this migration cannot name a page, so it needs no row.
CREATE TABLE page_mentions (
    page_id UUID NOT NULL REFERENCES wiki_pages (id) ON DELETE CASCADE,
    number BIGINT NOT NULL CHECK (number > 0),
    PRIMARY KEY (page_id, number)
);
CREATE INDEX page_mentions_number ON page_mentions (number);

CREATE TABLE task_mentions (
    task_id UUID NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    number BIGINT NOT NULL CHECK (number > 0),
    PRIMARY KEY (task_id, number)
);
CREATE INDEX task_mentions_number ON task_mentions (number);

CREATE TABLE task_comment_mentions (
    comment_id UUID NOT NULL REFERENCES task_comments (id) ON DELETE CASCADE,
    number BIGINT NOT NULL CHECK (number > 0),
    PRIMARY KEY (comment_id, number)
);
CREATE INDEX task_comment_mentions_number ON task_comment_mentions (number);

CREATE TABLE message_mentions (
    message_id UUID NOT NULL REFERENCES chat_messages (id) ON DELETE CASCADE,
    number BIGINT NOT NULL CHECK (number > 0),
    PRIMARY KEY (message_id, number)
);
CREATE INDEX message_mentions_number ON message_mentions (number);
