ALTER TABLE organizations ADD COLUMN next_number BIGINT NOT NULL DEFAULT 1;
ALTER TABLE tasks ADD COLUMN number BIGINT;
ALTER TABLE tickets ADD COLUMN number BIGINT;

CREATE TEMPORARY TABLE numbered ON COMMIT DROP AS
SELECT kind, id, organization_id,
       row_number() OVER (PARTITION BY organization_id ORDER BY created_at, id) AS number
FROM (
    SELECT 'task' AS kind, tasks.id, projects.organization_id, tasks.created_at
    FROM tasks JOIN projects ON projects.id = tasks.project_id
    UNION ALL
    SELECT 'ticket' AS kind, tickets.id, projects.organization_id, tickets.created_at
    FROM tickets
    JOIN documents ON documents.id = tickets.document_id
    JOIN projects ON projects.id = documents.project_id
) items;

UPDATE tasks SET number = numbered.number
FROM numbered WHERE numbered.kind = 'task' AND numbered.id = tasks.id;

UPDATE tickets SET number = numbered.number
FROM numbered WHERE numbered.kind = 'ticket' AND numbered.id = tickets.id;

UPDATE organizations SET next_number = 1 + COALESCE(
    (SELECT max(number) FROM numbered WHERE numbered.organization_id = organizations.id), 0);

ALTER TABLE tasks ALTER COLUMN number SET NOT NULL;
ALTER TABLE tickets ALTER COLUMN number SET NOT NULL;
CREATE INDEX tasks_number ON tasks (number);
CREATE INDEX tickets_number ON tickets (number);

CREATE TABLE ticket_mentions (
    comment_id UUID NOT NULL REFERENCES ticket_comments (id) ON DELETE CASCADE,
    number BIGINT NOT NULL CHECK (number > 0),
    PRIMARY KEY (comment_id, number)
);

CREATE INDEX ticket_mentions_number ON ticket_mentions (number);
