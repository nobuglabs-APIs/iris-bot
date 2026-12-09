-- White-label/branding configuration per project and control-plane adapter
-- surface (scoped gateway grants, plan assignment proxy).

ALTER TABLE gateway_projects
    ADD COLUMN IF NOT EXISTS brand_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS brand_primary_color TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS brand_logo_url TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS brand_custom_css TEXT,
    ADD COLUMN IF NOT EXISTS plan_id TEXT,
    ADD COLUMN IF NOT EXISTS plan_managed BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX IF NOT EXISTS gateway_projects_plan_idx
    ON gateway_projects (plan_id) WHERE plan_id IS NOT NULL;