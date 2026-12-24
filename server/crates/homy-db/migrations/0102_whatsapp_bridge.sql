-- WhatsApp through a linked spare phone (the WhatsApp bridge) or Meta's Business API.
ALTER TABLE channel_settings
    ADD COLUMN whatsapp_mode TEXT NOT NULL DEFAULT 'cloud' CHECK (whatsapp_mode IN ('cloud', 'bridge')),
    -- The number members message, digits only (known in bridge mode).
    ADD COLUMN whatsapp_number TEXT;
