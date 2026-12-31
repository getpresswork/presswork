-- A draft is a project in which a team writes the next version of a package (D510).
ALTER TABLE all_projects
    ADD COLUMN package TEXT,
    -- The newest version whose changes the draft contains.
    ADD COLUMN package_base TEXT,
    ADD CONSTRAINT all_projects_draft_check CHECK ((package IS NULL) = (package_base IS NULL));
CREATE INDEX all_projects_package_index ON all_projects (organization_id, package)
    WHERE package IS NOT NULL;
CREATE OR REPLACE VIEW projects AS SELECT * FROM all_projects WHERE state <> 'deleted';
