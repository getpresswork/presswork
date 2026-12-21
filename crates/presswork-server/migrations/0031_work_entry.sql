ALTER TABLE works
    ADD COLUMN entry TEXT NOT NULL DEFAULT '' CHECK (length(entry) <= 50000);
