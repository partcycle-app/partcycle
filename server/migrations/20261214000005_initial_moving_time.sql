-- Store a component's usage before the first imported activity in seconds,
-- like every other duration, instead of whole hours. The API exposes it as
-- `initial_moving_time`.

ALTER TABLE component RENAME COLUMN initial_hours TO initial_moving_time;
ALTER TABLE component ALTER COLUMN initial_moving_time TYPE bigint;
UPDATE component SET initial_moving_time = initial_moving_time * 3600;
ALTER TABLE component RENAME CONSTRAINT component_initial_hours_check TO component_initial_moving_time_check;
