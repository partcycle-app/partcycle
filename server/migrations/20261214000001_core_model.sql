-- Core model: users, component types, components, bikes, mounts, activities.
-- Usage (distance, moving time) is never stored on a component. It is computed
-- on read from activities and mount intervals, see crates/api/src/usage.rs.
--
-- Requires PostgreSQL 19 or newer (checked at startup, see crates/api/src/lib.rs).

-- Needed so exclusion constraints can combine uuid/text equality with range overlap.
CREATE EXTENSION IF NOT EXISTS btree_gist;

CREATE TABLE app_user (
    id          uuid        PRIMARY KEY DEFAULT uuidv7(),
    email       text        NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX app_user_email_key ON app_user (lower(email));

-- Kinds of components. Keys are stable identifiers used in code. Whether a
-- part is worn out is decided by measurements (see measurement), not by
-- distance.
CREATE TABLE component_type (
    key                     text   PRIMARY KEY,
    -- Activity types that count towards this type's usage (e.g. tyres ignore
    -- indoor rides; e-bikes wear chains, cassettes and tyres like any ride).
    counted_activity_types  text[] NOT NULL
);

INSERT INTO component_type (key, counted_activity_types) VALUES
    ('bike',     '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride,virtual_ride}'),
    ('chain',    '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride,virtual_ride}'),
    ('cassette', '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride,virtual_ride}'),
    ('tire',     '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('rotor',    '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}'),
    ('pads',     '{ride,gravel_ride,mtb_ride,e_bike_ride,e_mtb_ride}');

CREATE TABLE component (
    id                uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id           uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    type              text        NOT NULL REFERENCES component_type (key),
    name              text        NOT NULL,
    brand             text,
    model             text,
    purchased_at      date,
    price             numeric(10, 2),
    -- Usage before the first imported activity (metres / seconds).
    initial_distance     bigint   NOT NULL DEFAULT 0
        CHECK (initial_distance BETWEEN 0 AND 1000000000),
    initial_moving_time  bigint   NOT NULL DEFAULT 0
        CHECK (initial_moving_time BETWEEN 0 AND 360000000),
    retired_at        timestamptz,
    notes             text,
    created_at        timestamptz NOT NULL DEFAULT now(),

    -- Target of foreign keys that also name the owner, so that nothing can
    -- point at a component of another user.
    CONSTRAINT component_id_user_key UNIQUE (id, user_id)
);

CREATE INDEX component_user_idx ON component (user_id);

-- Extra data for components of type 'bike'. A bike is a component without a parent.
CREATE TABLE bike_profile (
    component_id  uuid  PRIMARY KEY REFERENCES component (id) ON DELETE CASCADE
);

-- Where rides without a bike go; NULL = no default bike.
ALTER TABLE app_user
    ADD COLUMN default_bike_id uuid,
    ADD CONSTRAINT app_user_default_bike_fkey
        FOREIGN KEY (default_bike_id, id) REFERENCES component (id, user_id)
        ON DELETE SET NULL (default_bike_id);

-- Which bike the gear of a source stands for, so its rides find their bike.
-- Several gears may stand for one bike, e.g. after a rename at the source.
CREATE TABLE gear_mapping (
    user_id  uuid  NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    -- As in activity.source.
    source   text  NOT NULL CHECK (source IN ('strava', 'intervals')),
    -- The bike's id at the source.
    gear_id  text  NOT NULL,
    bike_id  uuid  NOT NULL,

    PRIMARY KEY (user_id, source, gear_id),
    CONSTRAINT gear_mapping_bike_fkey FOREIGN KEY (bike_id, user_id)
        REFERENCES component (id, user_id) ON DELETE CASCADE
);

CREATE INDEX gear_mapping_bike_idx ON gear_mapping (bike_id);

-- A component hangs on another component for a time interval.
-- unmounted_at NULL means the mount is still open.
CREATE TABLE mount (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    -- Owner of both, see the foreign keys.
    user_id       uuid        NOT NULL,
    child_id      uuid        NOT NULL,
    parent_id     uuid        NOT NULL,
    -- A slot of the parent's type (table slot, see the slots migration).
    slot          text        NOT NULL,
    mounted_at    timestamptz NOT NULL,
    unmounted_at  timestamptz,

    CONSTRAINT mount_child_fkey FOREIGN KEY (child_id, user_id)
        REFERENCES component (id, user_id) ON DELETE CASCADE,
    CONSTRAINT mount_parent_fkey FOREIGN KEY (parent_id, user_id)
        REFERENCES component (id, user_id) ON DELETE CASCADE,
    CONSTRAINT mount_not_self CHECK (child_id <> parent_id),
    CONSTRAINT mount_interval_valid CHECK (unmounted_at IS NULL OR unmounted_at > mounted_at),
    -- A component is mounted at most once at any point in time.
    CONSTRAINT mount_child_no_overlap EXCLUDE USING gist (
        child_id WITH =,
        tstzrange(mounted_at, unmounted_at) WITH &&
    ),
    -- A slot on a parent is occupied at most once at any point in time.
    CONSTRAINT mount_slot_no_overlap EXCLUDE USING gist (
        parent_id WITH =,
        slot WITH =,
        tstzrange(mounted_at, unmounted_at) WITH &&
    )
);

-- Cycles (a component hanging below itself) and that the slot exists on the
-- parent's type and takes the child's type are checked by the application.

CREATE INDEX mount_parent_idx ON mount (parent_id);

CREATE TABLE activity (
    id           uuid             PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid             NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    -- NULL = not assigned to a bike yet (shown in an "unassigned" list).
    bike_id      uuid,
    type         text             NOT NULL,
    started_at   timestamptz      NOT NULL,
    moving_time  integer          NOT NULL CHECK (moving_time >= 0),  -- seconds
    distance     bigint           NOT NULL CHECK (distance >= 0),     -- metres
    elevation_gain  integer,                                          -- metres climbed
    elevation_loss  integer,                                          -- metres descended
    start_lat    double precision,
    start_lon    double precision,
    source       text             NOT NULL,  -- manual, fit, gpx, tcx, strava, intervals
    external_id  text,
    created_at   timestamptz      NOT NULL DEFAULT now(),

    CONSTRAINT activity_bike_fkey FOREIGN KEY (bike_id, user_id)
        REFERENCES component (id, user_id) ON DELETE SET NULL (bike_id),
    CONSTRAINT activity_source_external_key UNIQUE (user_id, source, external_id)
);

CREATE INDEX activity_bike_started_idx ON activity (bike_id, started_at);
