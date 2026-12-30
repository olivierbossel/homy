-- Records of external apps from an imported archive, whose app the household doesn't have. Nobody
-- sees them until the owner installs it.
CREATE TABLE ext_waiting (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    app TEXT NOT NULL,
    space_id UUID NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
    collection TEXT NOT NULL,
    data JSONB NOT NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ext_waiting_app ON ext_waiting (household_id, app);
