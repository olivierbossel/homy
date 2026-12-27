-- The default face model becomes InsightFace buffalo_l. Faces are only compared with faces of the same
-- model, so changing it under a household would lose who its people are, and find again the
-- members who keep out. Households with face data stay with the model they have, as their own choice.
INSERT INTO ai_capabilities (household_id, capability, source, model_id)
SELECT h.id, 'faces', 'local', 'faces-buffalo-s'
FROM households h
WHERE (EXISTS (SELECT 1 FROM photo_faces f
               WHERE f.household_id = h.id AND f.model = 'faces-buffalo-s')
       OR EXISTS (SELECT 1 FROM people p
                  WHERE p.household_id = h.id AND p.signature_model = 'faces-buffalo-s'))
  AND NOT EXISTS (SELECT 1 FROM ai_models m
                  WHERE m.id = 'faces-buffalo-s' AND m.status = 'removed')
ON CONFLICT (household_id, capability) DO NOTHING;

-- An admin who deleted the default face model wants none: the new one doesn't come by itself.
INSERT INTO ai_models (id, status)
SELECT 'faces-buffalo-l', 'removed'
FROM ai_models WHERE id = 'faces-buffalo-s' AND status = 'removed'
ON CONFLICT (id) DO NOTHING;
