-- Suggested rules for bottom brackets, and which suggestions are only for
-- some parts of a type.

-- Offered like the others, but not part of what a client sets up for a part
-- in one step: not every part of the type can have it done.
ALTER TABLE service_rule_template
    ADD COLUMN optional boolean NOT NULL DEFAULT false;

INSERT INTO service_rule_template
    (key, component_type, kind, interval_distance, source_url, position, optional)
VALUES
    ('bottom_bracket_check', 'bottom_bracket', 'check', 4000000,
     'https://rotorbike.com/blog/how-long-does-a-bike-bottom-bracket-last-a-complete-guide-to-understanding-its-real-lifespan.html',
     1, false),
    -- Most bottom brackets are sealed and only get replaced.
    ('bottom_bracket_overhaul', 'bottom_bracket', 'overhaul', 5000000,
     'https://ceramicspeed.com/pages/bearing-cleaning-maintenance', 2, true);

INSERT INTO service_rule_template_interval
    (template, source, maker, interval_distance, source_url)
VALUES
    -- No maker says how often to check for play and rough bearings. ROTOR
    -- gives a life of 8,000 to 10,000 km on the road and 4,000 to 5,000 km on
    -- gravel and trails: the first check comes when the shortest is over.
    ('bottom_bracket_check', 'partcycle', NULL, 4000000,
     'https://rotorbike.com/blog/how-long-does-a-bike-bottom-bracket-last-a-complete-guide-to-understanding-its-real-lifespan.html'),
    -- CeramicSpeed, standard and coated bearings: clean and grease every
    -- 5,000 to 10,000 km. In wet conditions 1,000 to 3,000 km.
    ('bottom_bracket_overhaul', 'manufacturer', 'CeramicSpeed', 5000000,
     'https://ceramicspeed.com/pages/bearing-cleaning-maintenance');
