-- Our waxing intervals no longer rest on somebody else's tests: those compare
-- products and were not made to say how far a chain runs for one rider. The
-- general one for hot wax and for an unknown wax is now the shortest that a
-- maker in the catalog gives, as it already is for drip wax: Cyclowax advises
-- 300 km on road, gravel and trail. So its value stays. No wax has one of
-- ours for the product alone any more, only its maker's.
--
-- `credit` is empty from here on. The version online still reads it; drop it
-- from both tables in a later release.
DELETE FROM catalog_item_recommendation WHERE credit IS NOT NULL;

UPDATE service_rule_template_interval
SET interval_distance = 300000, credit = NULL, source_url = 'https://www.cyclowax.com/pages/faq'
WHERE credit IS NOT NULL;

-- Rules keep the interval they were given, but not these 650 km, which came
-- from nowhere else. They get what the wax on the chain is offered now: its
-- maker's interval, else our general one for its form.
UPDATE service_rule r
SET (interval_source, interval_distance) = (
    SELECT o.source, o.interval_distance
    FROM (
        SELECT 1 AS rank, 'manufacturer' AS source, i.interval_distance
        FROM catalog_item_interval i
        WHERE i.template = 'chain_wax' AND i.catalog_item_id = latest.product_id
      UNION ALL
        SELECT CASE WHEN i.product_subtype IS NULL THEN 3 ELSE 2 END, 'partcycle',
               i.interval_distance
        FROM service_rule_template_interval i
        WHERE i.template = 'chain_wax' AND i.source = 'partcycle' AND i.maker IS NULL
          AND (i.product_subtype IS NULL OR i.product_subtype = latest.subtype)
    ) o
    ORDER BY o.rank LIMIT 1
)
FROM service_rule u
LEFT JOIN LATERAL (
    SELECT e.product_id, p.subtype
    FROM service_event e LEFT JOIN catalog_item p ON p.id = e.product_id
    WHERE e.component_id = u.component_id AND e.kind = 'wax'
    ORDER BY e.performed_at DESC, e.id DESC LIMIT 1
) latest ON true
WHERE u.id = r.id AND r.kind = 'wax'
  AND r.interval_source = 'partcycle' AND r.interval_distance = 650000;
