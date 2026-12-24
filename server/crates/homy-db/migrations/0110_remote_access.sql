-- Remote access: the installation's public address and the built-in iroh tunnel.
-- NULL follows the environment (HOMY_PUBLIC_URL, HOMY_REMOTE_TUNNEL, HOMY_IROH_RELAY).
ALTER TABLE instance_settings
    ADD COLUMN public_url     TEXT,
    ADD COLUMN tunnel_enabled BOOLEAN,
    ADD COLUMN relay_mode     TEXT CHECK (relay_mode IN ('default', 'custom', 'disabled')),
    ADD COLUMN relay_url      TEXT;
