-- Passwordless login with a one-time code sent by email, and sessions.
-- Passkeys and social logins follow in later migrations.

-- One row per requested login code. Only a hash of the code is stored.
-- Rows are kept after use for rate limiting; old rows can be deleted any time.
CREATE TABLE login_code (
    id           uuid        PRIMARY KEY DEFAULT uuidv7(),
    -- As entered; matched case-insensitively against app_user.email.
    email        text        NOT NULL,
    code_hash    bytea       NOT NULL,
    attempts     integer     NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    created_at   timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL,
    consumed_at  timestamptz
);

CREATE INDEX login_code_email_created_idx ON login_code (lower(email), created_at);

-- A logged-in device. The client holds a random token, the server only its SHA-256 hash.
CREATE TABLE session (
    id            uuid        PRIMARY KEY DEFAULT uuidv7(),
    user_id       uuid        NOT NULL REFERENCES app_user (id) ON DELETE CASCADE,
    token_hash    bytea       NOT NULL UNIQUE,
    user_agent    text,
    created_at    timestamptz NOT NULL DEFAULT now(),
    last_seen_at  timestamptz NOT NULL DEFAULT now(),
    expires_at    timestamptz NOT NULL
);

CREATE INDEX session_user_idx ON session (user_id);
