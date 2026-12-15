-- Activities are slim summaries: no tracks, streams or source files are kept.
-- An imported file is parsed and discarded; only what usage and later wear
-- weighting need stays here.

ALTER TABLE activity
    ADD COLUMN name text,
    -- Start plus elapsed time (pauses included). Stored rather than computed,
    -- since the overlap constraint below needs a plain column.
    ADD COLUMN ended_at timestamptz NOT NULL;

-- E-bikes wear chains, cassettes and tyres like any other ride.
UPDATE component_type
SET counted_activity_types = counted_activity_types || '{e_bike_ride}'::text[]
WHERE 'ride' = ANY (counted_activity_types);

UPDATE component_type
SET counted_activity_types = counted_activity_types || '{e_mtb_ride}'::text[]
WHERE 'mtb_ride' = ANY (counted_activity_types);

ALTER TABLE activity
    ADD CONSTRAINT activity_type_known CHECK (
        type IN ('ride', 'gravel_ride', 'mtb_ride', 'e_bike_ride', 'e_mtb_ride', 'virtual_ride')
    ),
    ADD CONSTRAINT activity_source_known CHECK (
        source IN ('manual', 'fit', 'gpx', 'tcx', 'strava', 'intervals')
    ),
    -- Manual entries have no external id; every imported activity has one,
    -- which makes re-importing the same file or export a no-op.
    ADD CONSTRAINT activity_external_id_present CHECK (
        (source = 'manual') = (external_id IS NULL)
    ),
    ADD CONSTRAINT activity_elevation_non_negative CHECK (elevation >= 0),
    ADD CONSTRAINT activity_start_complete CHECK (
        (start_lat IS NULL) = (start_lon IS NULL)
        AND start_lat BETWEEN -90 AND 90
        AND start_lon BETWEEN -180 AND 180
    ),
    ADD CONSTRAINT activity_interval_valid CHECK (ended_at >= started_at),
    -- One person rides one bike at a time: a user's activities never overlap.
    -- The application resolves clashes first (duplicate or conflict); this
    -- is the safety net.
    ADD CONSTRAINT activity_no_overlap EXCLUDE USING gist (
        user_id WITH =,
        tstzrange(started_at, ended_at) WITH &&
    );

-- Listing newest first and finding duplicates by start time.
CREATE INDEX activity_user_started_idx ON activity (user_id, started_at DESC, id DESC);
