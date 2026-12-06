CREATE TABLE engine_clusters (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL REFERENCES engine_projects(id) ON DELETE CASCADE,
    centroid JSONB NOT NULL DEFAULT '[]'::jsonb,
    signal_count INTEGER NOT NULL DEFAULT 0 CHECK (signal_count >= 0),
    semantic_score DOUBLE PRECISION NOT NULL DEFAULT 0,
    title TEXT NOT NULL DEFAULT 'Untagged',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (id, engine_project_id)
);

CREATE INDEX engine_clusters_project_last_seen_idx
    ON engine_clusters(engine_project_id, last_seen DESC);

ALTER TABLE engine_signals
    ADD CONSTRAINT engine_signals_id_project_unique UNIQUE (id, engine_project_id);

CREATE TABLE engine_signal_clusters (
    signal_id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL,
    cluster_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (signal_id, engine_project_id)
        REFERENCES engine_signals(id, engine_project_id) ON DELETE CASCADE,
    FOREIGN KEY (cluster_id, engine_project_id)
        REFERENCES engine_clusters(id, engine_project_id) ON DELETE CASCADE
);

CREATE INDEX engine_signal_clusters_project_cluster_idx
    ON engine_signal_clusters(engine_project_id, cluster_id);

CREATE TABLE engine_cases (
    id UUID PRIMARY KEY,
    engine_project_id UUID NOT NULL REFERENCES engine_projects(id) ON DELETE CASCADE,
    cluster_id UUID NOT NULL UNIQUE,
    summary JSONB NOT NULL,
    aggregate JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (cluster_id, engine_project_id)
        REFERENCES engine_clusters(id, engine_project_id) ON DELETE CASCADE
);

CREATE INDEX engine_cases_project_updated_idx
    ON engine_cases(engine_project_id, updated_at DESC);
