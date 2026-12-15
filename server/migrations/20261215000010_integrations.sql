-- Links to accounts at other services that rides come from automatically
-- (Intervals.icu first). One per user and provider, and one user per
-- account, so webhooks (which name the account) find their user.
CREATE TABLE integration (
    user_id       uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    provider      text        NOT NULL CHECK (provider IN ('intervals')),
    -- The account at the provider, e.g. Intervals' athlete id 'i12345'.
    account_id    text        NOT NULL,
    account_name  text,
    -- 'oauth': access token of our registered app (the normal case).
    -- 'api_key': the user's personal API key (self-hosting only).
    method        text        NOT NULL CHECK (method IN ('oauth', 'api_key')),
    -- The token or key, sealed with the server's TOKEN_ENCRYPTION_KEY
    -- (nonce followed by ciphertext). Intervals tokens do not expire, so a
    -- leaked database must not leak working credentials.
    secret        bytea       NOT NULL,
    -- Granted OAuth scopes, e.g. 'ACTIVITY:READ'.
    scope         text,
    connected_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, provider),
    UNIQUE (provider, account_id)
);

-- An OAuth authorisation in progress: `state` ties the provider's redirect
-- back to the user who started it, and the PKCE verifier proves we started it.
CREATE TABLE integration_authorization (
    state          text        PRIMARY KEY,
    user_id        uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    provider       text        NOT NULL,
    code_verifier  text        NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    expires_at     timestamptz NOT NULL DEFAULT now() + interval '10 minutes'
);

CREATE INDEX integration_authorization_user_idx ON integration_authorization (user_id);
CREATE INDEX integration_authorization_expires_idx ON integration_authorization (expires_at);
