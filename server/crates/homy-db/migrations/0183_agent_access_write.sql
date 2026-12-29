-- New calendars and address books are open to agents, to read and to change. Those that exist keep
-- the access they have: nobody's agent gets more rights over them unless a member gives them.
ALTER TABLE calendars ALTER COLUMN agent_access SET DEFAULT 'write';
ALTER TABLE address_books ALTER COLUMN agent_access SET DEFAULT 'write';
