CREATE TABLE project_stages (
    project_id UUID PRIMARY KEY REFERENCES projects (id) ON DELETE CASCADE,
    stage TEXT NOT NULL CHECK (
        stage IN ('manuscript', 'editing', 'typesetting', 'proofs', 'printing', 'published')
    ),
    due_date DATE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
