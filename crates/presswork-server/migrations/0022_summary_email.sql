ALTER TABLE users ADD COLUMN summary_email TEXT NOT NULL DEFAULT 'daily'
    CHECK (summary_email IN ('off', 'daily', 'weekly'));
ALTER TABLE users ADD COLUMN summary_sent_at TIMESTAMPTZ;
ALTER TABLE notifications ADD COLUMN emailed_at TIMESTAMPTZ;

CREATE INDEX notifications_unsent ON notifications (user_id)
    WHERE read_at IS NULL AND emailed_at IS NULL;
