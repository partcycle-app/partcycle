-- Brand and model had one field in the web app. What the catalog did not know
-- went into `model` as a whole ("DT Swiss ARC 1400"); where it starts with a
-- brand of the catalog, that moves to `brand`. A part that goes by its brand
-- and model keeps doing so, also where the brand is now spelled differently.
WITH typed AS (
    SELECT c.id, c.model, b.brand,
           -- As in catalog_brand_of: any gaps and hyphens between the letters.
           '^[^[:alnum:]]*'
           || regexp_replace(regexp_replace(lower(b.brand), '[^[:alnum:]]', '', 'g'),
                             '(.)(?=.)', '\1[^[:alnum:]]*', 'g')
           || '(?![[:alnum:]])[\s,:-]*' AS pattern
    FROM component c
    CROSS JOIN LATERAL (SELECT catalog_brand_of(c.model) AS brand) b
    WHERE c.type <> 'bike' AND c.brand IS NULL AND c.catalog_item_id IS NULL
      AND b.brand <> 'Generic'
), split AS (
    SELECT id, brand, NULLIF(btrim(regexp_replace(model, pattern, '', 'i')), '') AS model
    FROM typed
)
UPDATE component c
SET brand = s.brand,
    model = s.model,
    name = CASE WHEN c.name = left(c.model, 200) THEN left(concat_ws(' ', s.brand, s.model), 200)
                ELSE c.name END
FROM split s
WHERE s.id = c.id;
