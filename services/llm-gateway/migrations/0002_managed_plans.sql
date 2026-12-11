-- Managed LLM plans: fair-use limits, model tiers, and internal cost accounting.
--
-- A plan describes what a managed project may consume: a daily and monthly
-- token budget, a request rate, the maximum size of a single answer, the
-- models it may use, and the internal cost the platform pays for it. Plans
-- are defined by the operator (or a control plane) and assigned per project.

CREATE TABLE IF NOT EXISTS llm_plans (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    daily_token_limit BIGINT NOT NULL DEFAULT 0,
    monthly_token_limit BIGINT NOT NULL DEFAULT 0,
    requests_per_minute INTEGER NOT NULL DEFAULT 0,
    max_tokens_per_request INTEGER NOT NULL DEFAULT 0,
    allowed_models JSONB NOT NULL DEFAULT '[]'::jsonb,
    prompt_micros_per_1k BIGINT NOT NULL DEFAULT 0,
    completion_micros_per_1k BIGINT NOT NULL DEFAULT 0,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO llm_plans (
    id, label, daily_token_limit, monthly_token_limit, requests_per_minute,
    max_tokens_per_request, allowed_models, prompt_micros_per_1k, completion_micros_per_1k
) VALUES
    ('free', 'Free', 20000, 200000, 5, 800, '[]'::jsonb, 150, 600),
    ('starter', 'Starter', 200000, 2000000, 20, 2000, '[]'::jsonb, 150, 600),
    ('pro', 'Pro', 1000000, 10000000, 60, 4000, '[]'::jsonb, 300, 1200)
ON CONFLICT (id) DO NOTHING;

CREATE TABLE IF NOT EXISTS llm_project_plans (
    project_id UUID PRIMARY KEY,
    plan_id TEXT NOT NULL REFERENCES llm_plans(id) ON DELETE CASCADE,
    model_override TEXT NOT NULL DEFAULT '',
    -- When true the request is served by the operator's managed provider
    -- credentials instead of the project's own key.
    managed BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS llm_project_plans_plan_idx
    ON llm_project_plans (plan_id);

-- Fixed-window counters shared by every LLM Gateway instance.
CREATE TABLE IF NOT EXISTS llm_rate_limits (
    project_id UUID NOT NULL,
    scope TEXT NOT NULL,
    window_started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    count INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project_id, scope)
);

ALTER TABLE llm_usage ADD COLUMN IF NOT EXISTS plan_id TEXT NOT NULL DEFAULT '';
ALTER TABLE llm_usage ADD COLUMN IF NOT EXISTS cost_micros BIGINT NOT NULL DEFAULT 0;
