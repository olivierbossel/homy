-- Default calendars were all made violet, so Family's looked like a member's own. A space's default
-- calendar now takes its space's color. Personal ones keep theirs, and so does any color but violet.
UPDATE calendars c SET color = s.color, updated_at = now()
FROM spaces s
WHERE s.id = c.space_id AND c.is_default AND c.color = 'violet' AND s.kind <> 'personal'
  AND s.color <> 'violet';
