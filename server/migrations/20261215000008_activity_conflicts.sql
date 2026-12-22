-- Imported rides that overlap existing activities without being the same
-- ride. They wait here, outside `activity`, until the user keeps them
-- (replacing what they overlap) or drops them. Which activities they clash
-- with is computed on read, so it stays right when those change.
CREATE TABLE activity_conflict (
    id           uuid             PRIMARY KEY DEFAULT uuidv7(),
    user_id      uuid             NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    bike_id      uuid,
    type         text             NOT NULL,
    name         text,
    started_at   timestamptz      NOT NULL,
    ended_at     timestamptz      NOT NULL,
    moving_time  integer          NOT NULL,
    distance     bigint           NOT NULL,
    elevation_gain  integer,
    elevation_loss  integer,
    start_lat    double precision,
    start_lon    double precision,
    source       text             NOT NULL,
    external_id  text             NOT NULL,
    created_at   timestamptz      NOT NULL DEFAULT now(),

    CONSTRAINT activity_conflict_bike_fkey FOREIGN KEY (bike_id, user_id)
        REFERENCES component (id, user_id) ON DELETE SET NULL (bike_id),
    CONSTRAINT activity_conflict_source_external_key UNIQUE (user_id, source, external_id)
);
