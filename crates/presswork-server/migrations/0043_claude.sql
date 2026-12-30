ALTER TABLE organizations
    ADD COLUMN claude_monthly_limit INTEGER NOT NULL DEFAULT 500 CHECK (claude_monthly_limit >= 0);
ALTER TABLE memberships ADD COLUMN claude BOOLEAN NOT NULL DEFAULT false;

-- The cost is the highest possible one while the request runs. After that, it is the real one.
CREATE TABLE claude_requests (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations (id) ON DELETE CASCADE,
    user_id UUID REFERENCES users (id) ON DELETE SET NULL,
    project_id UUID REFERENCES projects (id) ON DELETE SET NULL,
    reader TEXT NOT NULL CHECK (reader IN ('quick', 'careful')),
    state TEXT NOT NULL DEFAULT 'runs' CHECK (state IN ('runs', 'done', 'no_table', 'too_long',
        'refused', 'busy', 'account', 'failed')),
    cost BIGINT NOT NULL CHECK (cost >= 0),
    model TEXT,
    input_tokens BIGINT,
    output_tokens BIGINT,
    -- The server keeps the table for one day.
    answer JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at TIMESTAMPTZ
);
CREATE INDEX claude_requests_costs ON claude_requests (organization_id, created_at);

ALTER TABLE permission_requests DROP CONSTRAINT permission_requests_permission_check;
ALTER TABLE permission_requests ADD CONSTRAINT permission_requests_permission_check
    CHECK (permission IN ('see_price', 'use_claude'));
