-- "Remind me later": the user puts a notification off until a later time.
-- What it is about stays as it is (a due rule stays due); only the message
-- comes again, as a new notification made from the current state, if it
-- still applies then.
ALTER TABLE notification
    -- When to show it again; a job is scheduled for that time.
    ADD COLUMN snoozed_until timestamptz,
    -- Only these of its items come again (e.g. the rule ids of a
    -- service_due reminder); NULL: all of them.
    ADD COLUMN snoozed_items uuid[],
    -- When it was shown again (or found to no longer apply). A notification
    -- comes back once; the new one can be snoozed in turn.
    ADD COLUMN resurfaced_at timestamptz,
    -- The snoozed notification this one shows again.
    ADD COLUMN snoozed_from uuid REFERENCES notification (id) ON DELETE SET NULL;

-- Links in a delivered message (e.g. "remind me later" in an email) carry
-- a random token instead of a session; only its SHA-256 is kept.
ALTER TABLE notification_delivery
    ADD COLUMN link_token_hash bytea UNIQUE;
