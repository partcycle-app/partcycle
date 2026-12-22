-- What kind of bike it is, so clients can draw the right outline. NULL = not
-- set yet, e.g. bikes created by the Strava import. The values mirror the
-- Rust enum BikeType (crates/domain/src/part.rs).
ALTER TABLE bike_profile
    ADD COLUMN bike_type text
        CHECK (bike_type IN ('road', 'gravel', 'hardtail', 'full_suspension'));
