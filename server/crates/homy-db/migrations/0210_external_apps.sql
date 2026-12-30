-- External apps: packages that come with Homy and run in a sealed frame. Built-in apps are not here.
CREATE TABLE ext_installations (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    -- `publisher.name`, the id of a package.
    app TEXT NOT NULL,
    -- What the owner granted, such as `todo:write`: never more than the package asked for then.
    granted TEXT[] NOT NULL DEFAULT '{}',
    enabled BOOLEAN NOT NULL DEFAULT true,
    installed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (household_id, app)
);

CREATE TABLE ext_members (
    installation_id UUID NOT NULL REFERENCES ext_installations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    -- NULL: nobody chose. On for adults, off for children.
    enabled BOOLEAN,
    -- What the member allows with their own data. NULL: not asked yet.
    allowed TEXT[],
    PRIMARY KEY (installation_id, user_id)
);

-- What an open app works with, for one member and session.
CREATE TABLE ext_tokens (
    token_hash BYTEA PRIMARY KEY,
    -- `call`: the API of external apps. `frame`: the files of the package, in the frame's address.
    kind TEXT NOT NULL CHECK (kind IN ('call', 'frame')),
    installation_id UUID NOT NULL REFERENCES ext_installations(id) ON DELETE CASCADE,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    session_id UUID NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX ext_tokens_expires ON ext_tokens (expires_at);

CREATE TABLE ext_records (
    id UUID PRIMARY KEY,
    household_id UUID NOT NULL REFERENCES households(id) ON DELETE CASCADE,
    installation_id UUID NOT NULL REFERENCES ext_installations(id) ON DELETE CASCADE,
    space_id UUID NOT NULL REFERENCES spaces(id),
    collection TEXT NOT NULL,
    data JSONB NOT NULL,
    -- Goes up with each change, so that nobody writes over a change they haven't seen.
    version INT NOT NULL DEFAULT 1,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ext_records_list ON ext_records (installation_id, collection, space_id, id);
CREATE INDEX ext_records_space ON ext_records (space_id);
CREATE TRIGGER ext_records_updated BEFORE UPDATE ON ext_records FOR EACH ROW EXECUTE FUNCTION set_updated_at();
