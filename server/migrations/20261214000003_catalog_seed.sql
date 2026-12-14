-- Initial catalog entries: common chains and chain lubricants.
-- Kept small on purpose; users can suggest further entries later.
-- ON CONFLICT keeps the migration safe if an entry was added by hand before.

INSERT INTO catalog_item (type, brand, model, specs, verified) VALUES
    ('chain', 'Shimano', 'CN-HG54',         '{"speeds": 10}', true),
    ('chain', 'Shimano', 'CN-HG95',         '{"speeds": 10}', true),
    ('chain', 'Shimano', 'CN-HG601',        '{"speeds": 11}', true),
    ('chain', 'Shimano', 'CN-HG701',        '{"speeds": 11}', true),
    ('chain', 'Shimano', 'CN-HG901',        '{"speeds": 11}', true),
    ('chain', 'Shimano', 'CN-M6100',        '{"speeds": 12}', true),
    ('chain', 'Shimano', 'CN-M8100',        '{"speeds": 12}', true),
    ('chain', 'Shimano', 'CN-M9100',        '{"speeds": 12}', true),
    ('chain', 'SRAM',    'PC-1110',         '{"speeds": 11}', true),
    ('chain', 'SRAM',    'PC-1130',         '{"speeds": 11}', true),
    ('chain', 'SRAM',    'PC-1170',         '{"speeds": 11}', true),
    ('chain', 'SRAM',    'NX Eagle',        '{"speeds": 12}', true),
    ('chain', 'SRAM',    'GX Eagle',        '{"speeds": 12}', true),
    ('chain', 'SRAM',    'X01 Eagle',       '{"speeds": 12}', true),
    ('chain', 'SRAM',    'XX1 Eagle',       '{"speeds": 12}', true),
    ('chain', 'SRAM',    'Rival Flattop',   '{"speeds": 12}', true),
    ('chain', 'SRAM',    'Force Flattop',   '{"speeds": 12}', true),
    ('chain', 'SRAM',    'Red Flattop',     '{"speeds": 12}', true),
    ('chain', 'KMC',     'X10',             '{"speeds": 10}', true),
    ('chain', 'KMC',     'X11',             '{"speeds": 11}', true),
    ('chain', 'KMC',     'X12',             '{"speeds": 12}', true),
    ('chain', 'YBN',     'SLA-H11',         '{"speeds": 11}', true),

    ('lubricant', 'Silca',        'Secret Chain Blend',          '{"form": "hot_wax"}',  true),
    ('lubricant', 'Silca',        'Super Secret Chain Coating',  '{"form": "drip_wax"}', true),
    ('lubricant', 'Molten Speed Wax', 'Molten Speed Wax',        '{"form": "hot_wax"}',  true),
    ('lubricant', 'CeramicSpeed', 'UFO Drip',                    '{"form": "drip_wax"}', true),
    ('lubricant', 'Squirt',       'Long Lasting Dry Lube',       '{"form": "drip_wax"}', true),
    ('lubricant', 'Rock N Roll',  'Gold',                        '{"form": "dry"}',      true),
    ('lubricant', 'Finish Line',  'Dry',                         '{"form": "dry"}',      true),
    ('lubricant', 'Finish Line',  'Wet',                         '{"form": "wet"}',      true),
    ('lubricant', 'Muc-Off',      'Dry Lube',                    '{"form": "dry"}',      true),
    ('lubricant', 'Muc-Off',      'Wet Lube',                    '{"form": "wet"}',      true)
ON CONFLICT DO NOTHING;
