-- Claude has costs, so an administrator must set the limit before the first request (D505).
ALTER TABLE organizations ALTER COLUMN claude_monthly_limit SET DEFAULT 0;
UPDATE organizations SET claude_monthly_limit = 0
WHERE id NOT IN (SELECT organization_id FROM claude_requests);
