CREATE TABLE checklist_items (
    id UUID PRIMARY KEY,
    task_id UUID NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    position BIGINT GENERATED ALWAYS AS IDENTITY,
    text TEXT NOT NULL,
    done_by UUID REFERENCES users (id) ON DELETE SET NULL,
    done_at TIMESTAMPTZ
);

CREATE INDEX checklist_items_task ON checklist_items (task_id, position);

CREATE TABLE task_templates (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    steps JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX task_templates_name ON task_templates (organization_id, lower(name));
