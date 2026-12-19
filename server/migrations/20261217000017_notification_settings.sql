-- Which channels a user wants notifications on. Everything is on by
-- default; rows hold only what the user changed, so new kinds and channels
-- start with their default for everyone.

-- A channel as a whole, e.g. all email off.
CREATE TABLE notification_channel_setting (
    user_id  uuid    NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    channel  text    NOT NULL CHECK (channel IN ('email')),
    enabled  boolean NOT NULL,

    PRIMARY KEY (user_id, channel)
);

-- One kind of notification on one channel, e.g. no service_due emails. A
-- kind goes out on a channel only if both the channel and this are on.
CREATE TABLE notification_kind_setting (
    user_id  uuid    NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    kind     text    NOT NULL CHECK (
        kind IN ('service_due', 'part_worn', 'activity_conflicts', 'import_finished')
    ),
    channel  text    NOT NULL CHECK (channel IN ('email')),
    enabled  boolean NOT NULL,

    PRIMARY KEY (user_id, kind, channel)
);
