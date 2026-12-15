-- A user's link to their Intervals.icu account, the automatic source of
-- rides. One per user, and one user per Intervals athlete, so webhooks
-- (which name the athlete) find their user.
CREATE TABLE intervals_connection (
    user_id       uuid        PRIMARY KEY REFERENCES app_user (id) ON DELETE CASCADE,
    athlete_id    text        NOT NULL UNIQUE,
    athlete_name  text,
    -- 'oauth': access token of our registered app (the normal case).
    -- 'api_key': the athlete's personal API key (self-hosting only).
    method        text        NOT NULL CHECK (method IN ('oauth', 'api_key')),
    -- The token or key, sealed with the server's TOKEN_ENCRYPTION_KEY
    -- (nonce followed by ciphertext). Intervals tokens do not expire, so a
    -- leaked database must not leak working credentials.
    secret        bytea       NOT NULL,
    -- Granted OAuth scopes, e.g. 'ACTIVITY:READ'.
    scope         text,
    connected_at  timestamptz NOT NULL DEFAULT now()
);

-- An OAuth authorisation in progress: `state` ties Intervals' redirect back
-- to the user who started it, and the PKCE verifier proves we started it.
CREATE TABLE intervals_authorization (
    state          text        PRIMARY KEY,
    user_id        uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    code_verifier  text        NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz NOT NULL DEFAULT now() + interval '10 minutes'
);

CREATE INDEX intervals_authorization_user_idx ON intervals_authorization (user_id);
CREATE INDEX intervals_authorization_expires_idx ON intervals_authorization (expires_at);
