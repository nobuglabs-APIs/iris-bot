ALTER TABLE engine_projects
    ADD COLUMN IF NOT EXISTS external_reference TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS engine_projects_external_reference_idx
    ON engine_projects (external_reference);
