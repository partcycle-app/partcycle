# HTTP API conventions

Every endpoint follows these rules. When a new endpoint doesn't fit them,
change this document in the same pull request.

## Resources and URLs

- URLs name **resources**, never actions: `/v1/sessions`, not `/v1/login`.
- Collections are plural nouns in kebab-case: `/v1/login-codes`, `/v1/service-rules`.
- A single item lives below its collection: `/v1/components/{id}`. IDs are UUIDs.
- Nesting only for true ownership and at most one level:
  `/v1/components/{id}/measurements`.
- `me` and `current` are aliases for the authenticated user and the current
  session: `/v1/users/me`, `/v1/sessions/current`.
- All API routes are versioned under `/v1`. Operational endpoints
  (`/healthz`, `/readyz`) are not part of the API and stay unversioned.

## Methods and status codes

| Method | Use | Success |
| --- | --- | --- |
| `GET` | Read a resource or collection, no side effects | `200` |
| `POST` | Create a resource in a collection | `201` with the created resource |
| `PATCH` | Partial update (JSON merge patch semantics) | `200` with the updated resource |
| `PUT` | Replace a resource completely, only where that is natural | `200` |
| `DELETE` | Remove a resource | `204` without body |

Errors:

| Status | When |
| --- | --- |
| `400` | Body is not valid JSON (`malformed_body`) |
| `401` | Missing or invalid credentials; with `WWW-Authenticate: Bearer` |
| `403` | Authenticated, but the action is not allowed for this user (e.g. admin-only) |
| `404` | Resource does not exist, or belongs to another user (so existence does not leak) |
| `409` | Conflicts with the current state, e.g. overlapping mounts |
| `415` | Request body is not `application/json` |
| `422` | Well-formed JSON that fails validation (`invalid_body`, `invalid_email` …) |
| `429` | Rate limited; with `Retry-After` in seconds |
| `500` | Internal error; details only in the server log |

## Bodies

- JSON only, `snake_case` field names.
- Timestamps are RFC 3339 strings in UTC (`2027-03-01T10:00:00Z`).
- Units are SI as in the database: distances in metres, durations in seconds.
  Clients convert for display.
- Errors are [RFC 9457 problem details](https://www.rfc-editor.org/rfc/rfc9457)
  with `Content-Type: application/problem+json` and a stable `code` for clients:

  ```json
  {"type": "about:blank", "title": "Unauthorized", "status": 401, "code": "invalid_code"}
  ```

  Clients branch on `code`, never on `title`.

## Authentication

- `POST /v1/login-codes {email}` mails a one-time code → `201 {id, expires_at}`.
- `POST /v1/sessions {login_code_id, code}` → `201 {id, user, token, expires_at}`
  and an HttpOnly session cookie.
- Clients send `Authorization: Bearer <token>` (apps) or the cookie (web).
- `DELETE /v1/sessions/current` logs out → `204`.
- `GET /v1/users/me` returns the logged-in user.
