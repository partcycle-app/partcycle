-- Something we tell a user, kept apart from how it reaches them: a
-- notification is created once, in the same transaction as the change that
-- causes it, and delivered on each channel by a job of its own. A crash
-- before the commit leaves neither; after it, the jobs deliver it.
CREATE TABLE notification (
    id          uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id     uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    -- What happened, e.g. 'service_due'; content holds the details, in the
    -- shape of notifications::Content.
    kind        text        NOT NULL CHECK (
        kind IN ('service_due', 'part_worn', 'activity_conflicts', 'import_finished')
    ),
    content     jsonb       NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX notification_user_idx ON notification (user_id, created_at);

-- One row per channel a notification goes out on. delivered_at is set right
-- after the channel accepted it, so a retried job sends nothing twice
-- (apart from a crash in between, which the stable email Message-ID covers).
CREATE TABLE notification_delivery (
    notification_id  uuid        NOT NULL REFERENCES notification (id) ON DELETE CASCADE,
    channel          text        NOT NULL CHECK (channel IN ('email')),
    delivered_at     timestamptz,
    -- Why the last attempt failed, while it is not delivered.
    error            text,

    PRIMARY KEY (notification_id, channel)
);
