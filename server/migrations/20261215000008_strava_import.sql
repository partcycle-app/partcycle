-- A Strava bulk export between upload and the user's bike mapping.
-- Holds the parsed ride summaries for a day at most; the archive itself is
-- never stored. Applying the import (or its expiry) deletes the row.
CREATE TABLE strava_import (
    id          uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id     uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    status      text        NOT NULL DEFAULT 'processing'
                            CHECK (status IN ('processing', 'ready', 'failed')),
    -- Problem code when status = 'failed'.
    error       text,
    bikes       jsonb,
    rides       jsonb,
    not_rides   integer,
    unreadable  integer,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL DEFAULT now() + interval '1 day',

    CONSTRAINT strava_import_ready_has_data CHECK (
        status <> 'ready' OR (bikes IS NOT NULL AND rides IS NOT NULL)
    )
);

CREATE INDEX strava_import_user_idx ON strava_import (user_id);
CREATE INDEX strava_import_expires_idx ON strava_import (expires_at);
