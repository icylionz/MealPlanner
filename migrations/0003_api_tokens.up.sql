-- Personal access tokens for the MCP endpoint. Like a session, a token
-- remembers which household it is working in.
CREATE TABLE api_tokens (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id          uuid NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    name                text NOT NULL,
    token_hash          text NOT NULL UNIQUE,
    active_household_id uuid REFERENCES households (id) ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    last_used_at        timestamptz
);
CREATE INDEX api_tokens_account_idx ON api_tokens (account_id);
