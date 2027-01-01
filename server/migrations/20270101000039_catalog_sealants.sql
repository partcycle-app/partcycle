-- Tubeless sealants: the common ones their makers sell today, for any kind of
-- bike, and how long each lasts according to its maker. As for waxes, the
-- lower end of a range counts, so a reminder rather comes early.

INSERT INTO catalog_brand (name) VALUES
    ('Bontrager'), ('Continental'), ('Effetto Mariposa'), ('Hutchinson'),
    ('Joe''s No Flats'), ('milKit'), ('Orange Seal'), ('Peaty''s'),
    ('Schwalbe'), ('Vittoria')
ON CONFLICT DO NOTHING;

CREATE TEMPORARY TABLE sealant_seed (brand text, model text, days integer, source_url text)
    ON COMMIT DROP;

INSERT INTO sealant_seed (brand, model, days, source_url) VALUES
    -- "Cleaning and replenishing every three months".
    ('Continental', 'RevoSealant', 90,
     'https://www.continental-tires.com/products/b2c/tire-knowledge/tire-knowledge-mtb.html'),
    -- "Add fresh sealant every 3-6 months".
    ('Joe''s No Flats', 'Super Sealant', 90,
     'https://www.joes-no-flats.com/Products/598/Joe%27s-Super-Sealant'),
    -- Swap it "every 4-6 months".
    ('Muc-Off', 'MTB Tubeless Sealant', 120,
     'https://us.muc-off.com/blogs/articles/5-steps-to-revamping-your-tubeless-sealant-the-muc-off-method'),
    -- "Lasts 3-6 months".
    ('Muc-Off', 'Road & Gravel Tubeless Sealant', 90,
     'https://us.muc-off.com/products/road-gravel-tubeless-sealant'),
    -- Average life 30 to 45 days, Endurance 60 to 120 days.
    ('Orange Seal', 'Regular', 30,
     'https://cdn.shopify.com/s/files/1/1700/9831/files/OS_product_info_sheet2.pdf'),
    ('Orange Seal', 'Endurance', 60,
     'https://cdn.shopify.com/s/files/1/1700/9831/files/OS_product_info_sheet2.pdf'),
    -- "We recommend checking your sealant every three months".
    ('Peaty''s', 'Holeshot Biofibre', 90,
     'https://peatys.co.uk/products/tubeless-sealant'),
    -- Active for "about 2,000 km or 2-7 months".
    ('Schwalbe', 'Doc Blue', 60,
     'https://www.schwalbe.com/en/technology-faq/tubeless/'),
    -- "Should be reinstalled every 6 months".
    ('Silca', 'Ultimate Tubeless Sealant', 180,
     'https://silca.cc/products/ultimate-tubeless-sealant'),
    -- Two to three months. Original and Rolled Gold have Stan's value for
    -- all its sealants, every three months (service_rule_template_interval).
    ('Stan''s', 'Race Day', 60,
     'https://stans-etkmsbgxoap.gorgias.help/en-US/how-long-will-the-sealant-last-in-my-tire-440960'),
    ('Stan''s', 'Original', NULL, NULL),
    ('Stan''s', 'Rolled Gold', NULL, NULL),
    -- From three months in the worst case to more than six.
    ('Effetto Mariposa', 'Végétalex', 90,
     'https://www.effettomariposa.eu/en-us/collections/sealants/products/vegetalex-bicycle-tyre-sealant'),
    -- No interval from the maker found.
    ('Effetto Mariposa', 'Caffélatex', NULL, NULL),
    ('Bontrager', 'TLR Tire Sealant', NULL, NULL),
    ('Finish Line', 'FiberLink Tubeless Sealant', NULL, NULL),
    ('Hutchinson', 'Protect''Air Max', NULL, NULL),
    ('milKit', 'Tubeless Sealant', NULL, NULL),
    ('Vittoria', 'Universal Tubeless Tire Sealant', NULL, NULL),
    -- For riders whose sealant is not listed.
    ('Generic', 'Tubeless sealant', NULL, NULL);

INSERT INTO catalog_item (type, brand, model, verified, generic)
SELECT 'sealant', brand, model, true, brand = 'Generic' FROM sealant_seed;

INSERT INTO catalog_item_interval (catalog_item_id, template, interval_days, source_url)
SELECT i.id, 'tire_sealant', s.days, s.source_url
FROM sealant_seed s
JOIN catalog_item i ON i.type = 'sealant' AND i.brand = s.brand AND i.model = s.model
WHERE s.days IS NOT NULL;
