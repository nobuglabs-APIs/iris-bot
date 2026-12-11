CREATE TABLE engine_intelligence_refresh_jobs (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL REFERENCES engine_projects(id) ON DELETE CASCADE,
    status TEXT NOT NULL CHECK (status IN ('queued', 'processing', 'completed', 'failed')),
    error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX engine_intelligence_refresh_queue_idx
    ON engine_intelligence_refresh_jobs(created_at)
    WHERE status = 'queued';

CREATE UNIQUE INDEX engine_intelligence_refresh_active_project_idx
    ON engine_intelligence_refresh_jobs(engine_project_id)
    WHERE status IN ('queued', 'processing');
