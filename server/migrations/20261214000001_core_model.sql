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

-- Catalog of component kinds with defaults. Keys are stable identifiers used in code.
CREATE TABLE component_type (
    key                     text   PRIMARY KEY,
    -- Default wear limit in metres, null if the type has no distance-based limit.
    default_limit           bigint,
    -- Slots this type can occupy on its parent, empty if it mounts without a slot.
    allowed_slots           text[] NOT NULL DEFAULT '{}',
    -- Activity types that count towards this type's usage (e.g. tyres ignore indoor rides).
    counted_activity_types  text[] NOT NULL
);

INSERT INTO component_type (key, default_limit, allowed_slots, counted_activity_types) VALUES
    ('bike',     NULL,      '{}',             '{ride,gravel_ride,mtb_ride,virtual_ride}'),
    ('wheelset', NULL,      '{}',             '{ride,gravel_ride,mtb_ride,virtual_ride}'),
    ('chain',    3000000,   '{}',             '{ride,gravel_ride,mtb_ride,virtual_ride}'),
    ('cassette', 10000000,  '{}',             '{ride,gravel_ride,mtb_ride,virtual_ride}'),
    ('tire',     4000000,   '{front,rear}',   '{ride,gravel_ride,mtb_ride}'),
    ('rotor',    NULL,      '{front,rear}',   '{ride,gravel_ride,mtb_ride}'),
    ('pads',     NULL,      '{front,rear}',   '{ride,gravel_ride,mtb_ride}');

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
    initial_distance  bigint      NOT NULL DEFAULT 0 CHECK (initial_distance >= 0),
    initial_hours     integer     NOT NULL DEFAULT 0 CHECK (initial_hours >= 0),
    retired_at        timestamptz,
    notes             text,
    created_at        timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX component_user_idx ON component (user_id);

-- Extra data for components of type 'bike'. A bike is a component without a parent.
CREATE TABLE bike_profile (
    component_id       uuid    PRIMARY KEY REFERENCES component (id) ON DELETE CASCADE,
    is_default         boolean NOT NULL DEFAULT false,
    strava_gear_id     text,
    intervals_gear_id  text
);

-- At most one default bike per user is enforced in the application layer for now,
-- since user_id lives on component.

-- A component hangs on another component for a time interval.
-- unmounted_at NULL means the mount is still open.
CREATE TABLE mount (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    child_id      uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    parent_id     uuid        NOT NULL REFERENCES component (id) ON DELETE CASCADE,
    slot          text,
    mounted_at    timestamptz NOT NULL,
    unmounted_at  timestamptz,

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
    ) WHERE (slot IS NOT NULL)
);

-- Cycles (a component hanging below itself) and slot validity against
-- component_type.allowed_slots are checked by the application.

CREATE INDEX mount_parent_idx ON mount (parent_id);

CREATE TABLE activity (
    id           uuid             PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid             NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    -- NULL = not assigned to a bike yet (shown in an "unassigned" list).
    bike_id      uuid             REFERENCES component (id) ON DELETE SET NULL,
    type         text             NOT NULL,
    started_at   timestamptz      NOT NULL,
    moving_time  integer          NOT NULL CHECK (moving_time >= 0),  -- seconds
    distance     bigint           NOT NULL CHECK (distance >= 0),     -- metres
    elevation    integer,                                             -- metres
    start_lat    double precision,
    start_lon    double precision,
    source       text             NOT NULL,  -- manual, fit, gpx, strava, intervals
    external_id  text,
    created_at   timestamptz      NOT NULL DEFAULT now(),

    CONSTRAINT activity_source_external_key UNIQUE (user_id, source, external_id)
);

CREATE INDEX activity_bike_started_idx ON activity (bike_id, started_at);
