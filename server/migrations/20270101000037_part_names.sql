-- Parts nobody gave a name of their own go by their brand and model, where
-- known. So far they kept the name of the bike setup ("Front tire") or of
-- their type after the model was filled in.
UPDATE component c
SET name = left(btrim(concat_ws(' ', c.brand, c.model)), 200)
WHERE c.type <> 'bike'
  AND btrim(concat_ws(' ', c.brand, c.model)) <> ''
  AND (c.name IN ('Chain', 'Cassette', 'Tire', 'Rotor', 'Brake pads', 'Brake', 'Front wheel',
                  'Rear wheel', 'Freehub', 'Bearing', 'Wheel bearing', 'Bottom bracket', 'Headset',
                  'Fork', 'Suspension fork', 'Rigid fork', 'Rear shock')
       OR EXISTS (SELECT 1 FROM catalog_build_part p
                  WHERE p.component_type = c.type AND p.name = c.name));
