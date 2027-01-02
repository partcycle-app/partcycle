# HTTP API conventions

Every endpoint follows these rules. When a new endpoint doesn't fit them,
change this document in the same pull request.

## Pragmatic REST

We apply REST pragmatically, not dogmatically.

Strict, always:

- Resources are plural nouns, with the right methods and status codes.
- Errors are RFC 9457 problem details.
- Everything is versioned under `/v1`.
- Collections use cursor pagination (see below).
- The OpenAPI description is the contract between server and clients.

Pragmatic, where it serves clients better:

- **Actions that are not a real resource** get a clear endpoint of their own
  instead of being squeezed into CRUD, e.g. `POST /v1/components/{id}/replace`
  (unmount the old part, mount the new one, in one transaction) or
  `POST /v1/activities/import` (upload activity files).
- **Nested read responses**: a screen should need one call, not many. A bike
  can come with its component tree and usage in a single response.
- **No HATEOAS**: responses carry IDs, not hypermedia links.

## Resources and URLs

- URLs name **resources**: `/v1/sessions`, not `/v1/login`. Actions only as
  described under _Pragmatic REST_.
- Collections are plural nouns in kebab-case: `/v1/login-codes`, `/v1/service-rules`.
- A single item lives below its collection: `/v1/components/{id}`. IDs are UUIDs.
- Nesting only for true ownership and at most one level:
  `/v1/components/{id}/measurements`.
- A **namespace** groups the collections of a self-contained area that has,
  or will get, its own access rules (e.g. readable without an account,
  separate caching or rate limits): `/v1/catalog/items`,
  `/v1/catalog/types`. The namespace itself is not a resource. Today only
  the catalog qualifies; everything that belongs to a user stays flat.
- `me` and `current` are aliases for the authenticated user and the current
  session: `/v1/users/me`, `/v1/sessions/current`.
- All API routes are versioned under `/v1`. Operational endpoints
  (`/healthz`, `/readyz`) are not part of the API and stay unversioned.

## Methods and status codes

| Method   | Use                                                       | Success                         |
| -------- | --------------------------------------------------------- | ------------------------------- |
| `GET`    | Read a resource or collection, no side effects            | `200`                           |
| `POST`   | Create a resource in a collection                         | `201` with the created resource |
| `PATCH`  | Partial update (JSON merge patch semantics)               | `200` with the updated resource |
| `PUT`    | Replace a resource completely, only where that is natural | `200`                           |
| `DELETE` | Remove a resource                                         | `204` without body              |

Errors:

| Status | When                                                                                                                                                                                                     |
| ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `400`  | Body is not valid JSON (`malformed_body`)                                                                                                                                                                |
| `401`  | Missing or invalid credentials; with `WWW-Authenticate: Bearer`                                                                                                                                          |
| `403`  | Authenticated, but the action is not allowed for this user (e.g. admin-only)                                                                                                                             |
| `404`  | Resource does not exist, or belongs to another user (so existence does not leak); also for ids that are not UUIDs                                                                                        |
| `409`  | Conflicts with the current state, e.g. overlapping mounts                                                                                                                                                |
| `413`  | Upload too large (`payload_too_large`)                                                                                                                                                                   |
| `415`  | Request body is not `application/json` (or `multipart/form-data` for uploads)                                                                                                                            |
| `422`  | Well-formed JSON that fails validation (`invalid_body`, `invalid_email` …), or invalid query parameters (`invalid_query`, `invalid_cursor`)                                                              |
| `429`  | Rate limited; with `Retry-After` in seconds                                                                                                                                                              |
| `500`  | Internal error; details only in the server log                                                                                                                                                           |
| `502`  | A service we depend on (e.g. Intervals.icu) failed; try again (`provider_unavailable`)                                                                                                                   |
| `503`  | A feature this server is not set up for (e.g. `integrations_not_configured`); the request may work on another server. Or no room for the moment (`import_storage_full`, `uploads_busy`); try again later |

## Bodies

- JSON only, `snake_case` field names.
- Timestamps are RFC 3339 strings in UTC (`2027-03-01T10:00:00Z`).
  Years outside of 1900 to 2199 are refused (`422 invalid_body`).
- Calendar days without a time (e.g. a purchase date) are `YYYY-MM-DD`.
- Units are SI as in the database: distances in metres, durations in seconds.
  Clients convert for display, following the user's `unit_system`.
- Responses always have every field, `null` where there is no value; only
  errors leave out what they don't have.
- Money is a decimal string with up to two decimals (`"49.99"`), never a float.
- `PATCH` bodies are JSON merge patches: a missing field stays as it is,
  `null` clears it.
- Errors are [RFC 9457 problem details](https://www.rfc-editor.org/rfc/rfc9457)
  with `Content-Type: application/problem+json` and a stable `code` for clients:

  ```json
  {
    "type": "about:blank",
    "title": "Unauthorized",
    "status": 401,
    "code": "invalid_code"
  }
  ```

  Clients branch on `code`, never on `title`.

## Pagination

Collections are paginated with an opaque cursor:
`GET /v1/activities?limit=50&cursor=...` returns
`{"items": [...], "next_cursor": "..."}`; `next_cursor` is `null` on the last
page. `limit` defaults to 50 and is capped at 200. Clients never build or parse
cursors.

## OpenAPI

The OpenAPI 3.1 description is the contract for the web and mobile clients.
It is generated from the handler annotations in the server code
([utoipa](https://github.com/juhaku/utoipa)) and checked in as
[`openapi.json`](openapi.json). A test compares both, so CI fails when they
drift. After changing an endpoint, regenerate the file in `server/` with:

```sh
UPDATE_OPENAPI=1 cargo test --test openapi
```

A running server also serves it at `GET /v1/openapi.json`.

## Errors in clients

`POST /v1/client-errors {name, message, stack?, page?, version}` reports an error that
happened in the web app → `204`. It goes to the server's log and is not stored, so there
is nothing to return. It works without a session, holds up to 16 KB, and is limited to 30
reports an hour for a client (as for login codes) and 300 altogether; beyond that `429`.

## Authentication

- `POST /v1/login-codes {email}` mails a one-time code → `201 {id, expires_at}`.
  Per hour there are 5 codes for an address and client, 15 for an address,
  30 for a client (an IPv4 address or IPv6 /64) and 500 altogether; beyond
  that `429` with `Retry-After`. Codes already sent keep working. A server
  for a closed group (`ALLOWED_EMAILS`) answers other addresses with `403`
  `not_invited`.
- `POST /v1/sessions {login_code_id, code, unit_system?, token_in?}` →
  `201 {id, user, token, expires_at}`. With `token_in: cookie` (web pages)
  the token comes in an HttpOnly cookie instead and `token` is `null`, so
  scripts never see it.
- Clients send `Authorization: Bearer <token>` (apps) or the cookie (web).
- Web pages at another address cannot call the API, except the web app's
  (`WEB_URL`), whose requests carry the cookie (CORS). The cookie is
  `SameSite=Lax`, so both must share a domain, like `app.example.com` and
  `api.example.com`.
- `DELETE /v1/sessions/current` logs out → `204`; `DELETE /v1/sessions` does
  so on all devices.
- `GET /v1/users/me` returns the logged-in user.

### Export and deletion

`GET /v1/users/me/export` returns everything stored about the user as a ZIP:
`partcycle.json` with all tables in one document, the same tables as
`csv/<table>.csv`, and a `README.txt` that explains them. Units are those of
the API. `format` in the JSON goes up when a table or column is renamed,
removed or changes its meaning, not when one is added. Secrets are left out,
and so is a Strava export that was not applied yet (it is deleted after a day).

`DELETE /v1/users/me` deletes the account at once and for good → `204`: all
data in the database, uploaded files that still wait, all sessions, and our
access to linked accounts at the provider (OAuth). There is no undo, so clients
ask first; the web app has the user type their email address. The same address
can sign up again and starts from nothing.

A new table with data of users must be exported and must go with the user
(`ON DELETE CASCADE`); `server/crates/api/tests/account.rs` checks both.

### User settings

`PATCH /v1/users/me` changes account-wide settings and returns the user.
So far that is `unit_system`, `metric` (km) or `imperial` (mi): a display
preference for all of the user's devices and for texts the server writes
(emails, later push). The API itself always stays metric.

A new account takes `unit_system` from the first login
(`POST /v1/sessions`), where clients pass the device's locale; without it,
the region of the first `Accept-Language` entry decides (`imperial` for US,
LR, MM, else `metric`). Later logins ignore it.

Per-device preferences such as the theme stay on the client.

### Notification settings

`GET` and `PATCH /v1/users/me/notification-settings` hold which channels
the user gets notifications on. Email is the only channel so far; push
comes as another key next to it.

```json
{
  "channels": { "email": { "enabled": true } },
  "kinds": {
    "service_due": { "email": true },
    "part_worn": { "email": true },
    "activity_conflicts": { "email": true },
    "import_finished": { "email": false }
  }
}
```

- `channels.<channel>.enabled` switches a channel as a whole (all email off).
- `kinds.<kind>.<channel>` switches one kind on one channel. It applies only
  while the channel is enabled; clients show it as off otherwise.
- A notification goes out on a channel only if both are on. Otherwise it is
  still stored, just not sent. Turning a channel or kind off also stops
  notifications already queued for it.
- Channels default to on. Kinds the user has to act on (`service_due`,
  `part_worn`, `activity_conflicts`) default to on, mere news (`import_finished`) to off.
  Only changes are stored, so new kinds start at their default.
- `PATCH` is a JSON merge patch and returns all settings; `null` resets a
  setting to its default. Unknown channels, kinds or fields are
  `422 invalid_body`.

### Remind me later

`POST /v1/notifications/{id}/snooze {"until": ..., "items": [...]?}` puts
a notification off until `until` (15 minutes to 30 days ahead;
`422 invalid_until`): all of it, or only some `items` (for `service_due`
the `rule_id`s of `content.items`, for `part_worn` their `component_id`s,
for `activity_conflicts` their `conflict_id`s; `422 invalid_items` for
others). The
user dealt with the rest. Nothing else changes: a due service rule stays
due (to push the rule itself back, see [deferrals](#service-rules)). At
that time the notification comes again on the user's channels as a new
notification made from the current state, e.g. only the chosen rules that
are still due, with their usage by then, or not at all if nothing applies
any more. Snoozing again before then replaces the time and items; once it
came back, `409 already_resurfaced` (snooze the new one).
`DELETE /v1/notifications/{id}/snooze` undoes it (the undo in the
confirmation toast). Kinds to act on (`service_due`,
`part_worn`, `activity_conflicts`) can be snoozed, news cannot (`409 not_snoozable`).

`GET /v1/notifications/{id}` returns `content` (tagged by `kind`, the
items with their ids; see [Kinds](#notification-kinds)), `snoozable`, `snoozed_until`, `snoozed_items`,
`resurfaced_at` and `snooze_count` (how often what it says was snoozed
before).

#### Notification kinds

Content is data, never text: each channel words it in the user's language
and units (the email uses the user's `unit_system`).

| Kind                 | When                                                                    | `content`                                                                                                                                                                                                         |
| -------------------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `service_due`        | Hourly reminder job, see [Reminders](#service-rules)                    | `items`: `rule_id`, `component_id`, `component`, `bike`, `kind`, `counted_from`, `distance`, `moving_time`, `days` used and the `interval_distance`, `interval_moving_time`, `interval_days` (deferrals included) |
| `part_worn`          | A measurement reaches the wear limit, see [Measurements](#measurements) | `items`: `component_id`, `component`, `bike`, `measurement`, `value`, `limit`, `unit`                                                                                                                             |
| `activity_conflicts` | A background sync (Intervals.icu) parks rides it has not parked before  | `source`, `items`: `conflict_id`, `name`, `started_at`, `distance`                                                                                                                                                |
| `import_finished`    | A Strava export finished reading                                        | `import_id`, `source` (`strava_export`), `outcome`: `{"status": "ready", "bikes", "rides"}` or `{"status": "failed", "error"}`                                                                                    |

Uploads and the Strava apply step answer with their conflicts directly, so
they send no `activity_conflicts`. A snoozed `activity_conflicts` comes
back with the entries still open.

Presets are the client's, because they depend on the channel and the
user's time zone; the API only takes the resulting time. Suggested:

| Where             | Presets                                                         |
| ----------------- | --------------------------------------------------------------- |
| Email (link page) | Tomorrow, In 3 days, In 1 week                                  |
| Push              | In 1 hour, Tomorrow (only while `snooze_count` is 0), In 3 days |

Push action buttons snooze everything; the sheet lets the user pick
single parts (`items`).

The snooze lives in the core; channels only offer the action. An email
links to `WEB_URL/notifications/{id}/snooze?token=...`, a web page that
shows the parts (`GET` with `?token=`) and posts the choice with `token`
instead of a session. The token is random per delivery (only its hash is
stored), works only for that notification and for 60 days.

The same token unsubscribes: `POST /v1/notifications/{id}/unsubscribe?token=...`
turns the notification's kind off on the channel it came on, like the switch in
the settings, and `DELETE` turns it on again. The address is in the email's
`List-Unsubscribe` header, so mail apps can offer their own button (RFC 8058).
`GET` changes nothing and leads to the web page that asks first.

Push will offer both as actions.

## Bikes and components

Everything that can be mounted is a component, the bike included. Usage
(`distance`, `moving_time`) is never stored; every response computes it from
activities and mount intervals.

- `GET /v1/component-types` lists the kinds of components and the slots
  each one offers to the components mounted on it. The type keys are a
  fixed vocabulary (enum `ComponentType` in OpenAPI), since code decides
  by them, and so are the subtypes (`Subtype`); standards stay data.
- `/v1/bikes` are the components of type `bike`. `GET /v1/bikes/{id}` returns
  the bike with the tree of components currently mounted on it, each with its
  usage, ordered by slot, so a bike screen needs one call. At most one bike is the default
  (`is_default`); setting it on one bike clears it on the others.
  `bike_type` (`road`, `gravel`, `hardtail`, `full_suspension`, or `null`
  until set, e.g. on an imported bike) tells clients which outline to
  draw.
- `GET /v1/bikes/{id}/log` is the history of the bike and of every part
  mounted on it now, newest first and paged: services, measurements (also
  those taken at a service, with its `service_id`), and mount changes
  (`mounted`, `unmounted`, and `replaced` where the part took another's slot
  at the same moment; it names the old part). Entries are told apart by
  `kind`. The history belongs to the parts and travels with them: a part
  that moves to another bike takes its entries along, and `bike` on each
  entry names the bike it was on at the time (`null` in stock). The log is
  computed on read, nothing is stored twice; entries are changed through
  their own resources (`/v1/services`, `/v1/measurements`, `/v1/mounts`).
- `/v1/components` are all other parts. `POST` can mount the new component
  in the same call (`mount: {parent_id, slot, mounted_at}`), or put it in the
  place of another one (`replaces: {component_id, at, retire}`), and bring its
  service rules along (`rules`, each like the body of
  [`POST /v1/service-rules`](#service-rules) without `component_id`). It is
  all or nothing.
- `retired_at` is for things that are gone but were ridden: they keep their
  distance and history and leave lists, reminders and stock. Setting it closes
  the open mounts of the component and of everything mounted on it at that
  time; `null` brings a component back to stock.
- `POST /v1/bikes/{id}/retire {at, parts}` retires a bike in one step. `parts`
  says what becomes of those on it: `stock`, or `retired` with it (a bike that
  was sold). It stops being the default bike.
- `POST /v1/bikes/{id}/restore` undoes that: the bike is back with the parts
  that came off at that moment, except those used elsewhere, retired on their
  own or replaced since.
- `DELETE` is for entries made by mistake. It also removes the services,
  measurements and mounts, so parts lose the distance they rode on a deleted
  bike or wheel; rides stay, without a bike.

### Mounts

A mount says "component X hung on Y from A until B" (`unmounted_at` `null`
while it is still there). Nesting and rotation between bikes are the same
mechanism, and usage follows the tree: a cassette on a rear wheel counts the
rides of whichever bike the wheel is on.

An unmounted component is in stock; whatever hangs on it comes along.
Everyday changes are actions, each in one transaction:

| Endpoint                                                        | Effect                                                                                                                   |
| --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `POST /v1/components/{id}/mount {parent_id, slot, at}`          | Mounts a component from stock (`already_mounted` otherwise)                                                              |
| `POST /v1/components/{id}/unmount {at}`                         | Ends the current mount; the component goes to stock                                                                      |
| `POST /v1/components/{id}/replace {replacement_id, at, retire}` | Puts a component of the same type from stock in its place (chain rotation, worn part); `retire` also retires the old one |
| `POST /v1/components/{id}/disassemble {at}`                     | Unmounts everything below the component (any depth, bikes too) and returns those parts                                   |

Moving a part to another bike is `unmount` then `mount`, and both may use the
same `at`: mount intervals are half-open, so a ride starting at exactly that
time counts once, for the new place.

`/v1/mounts` (`POST`, `GET`, `PATCH`, `DELETE`) records and corrects history;
`GET /v1/components/{id}/mounts` lists it, newest first. Correcting the
`mounted_at` of a part that replaced another one with `move_replaced: true`
moves the end of the replaced part's mount along (and its retirement, if it was
retired in that swap), so the two neither overlap nor leave a gap. With
`move_parts: true` the parts on it that went on at the same moment, at any
depth, move to the new time too, as the tyre came with the wheel. A part that
was elsewhere in between, or whose place was taken, keeps its time.

A part can be older than the one it hangs on: a cassette moves to a new rear
wheel, and nobody has to enter the old one. The time before is a mount of its
own: directly on the bike, ended when the new wheel came, and with `slot: null`,
as its place is unknown. Only an ended mount directly on a bike may have no
slot. Where such a mount meets the next one on the same bike, nothing happened
to the part, so the bike's log has no entry for it, and the later mount says
`on_bike_since`. Setting that with `PATCH` records, moves or (with `null`) deletes
the earlier mount; a corrected `mounted_at`, also through `move_parts`, moves
its end along. A part mounted on a wheel in stock, e.g. the tyre of a spare
wheel, has just the one mount and counts from when the wheel is on a bike.
Two parts of the same type without a slot are not checked against each other.

Every other mount names a slot of the parent. Slots are defined per parent type
(table `slot`, listed by `GET /v1/component-types`): a bike has
`rear_wheel`, `front_wheel`, `chain`, `bottom_bracket`, `headset`,
`brake_front`, `brake_rear`, `pads_front`, `pads_rear`, `fork` and, on full suspension bikes only,
`rear_shock`. Only what really moves together is nested, so the front wheel
hangs on the bike and stays when the fork is swapped. A rear wheel
has `tire`, `cassette`, `freehub`, `rotor`, `bearing_left`, `bearing_right`. Each slot takes one component of one type, so "two bearings"
are two slots.

Rules (codes in parentheses): the slot must exist on the parent's type
(`invalid_slot`) and take the component's type (`slot_type_mismatch`); a component hangs in one place at a time (`mount_overlap`)
and a slot holds one component at a time (`slot_occupied`); nothing hangs
below itself (`mount_cycle`); bikes are never mounted (`bike_not_mountable`);
retired components are not mounted after their retirement (`component_retired`).

Some bike slots exist only on some bike types, listed as the slot's
`bike_types` (`null` = every type): `rear_shock` only on `full_suspension`.
On other bikes, and on bikes without a `bike_type`, such a slot does not
exist (`invalid_slot`). Changing `bike_type` while a part is mounted in a
slot the new type lacks is `409 slot_in_use`; unmount it first.

### Subtypes and serviceable parts

A component may have a `subtype` from its type's catalog subtypes (e.g.
fork: `air`, `coil`, `rigid`; `unknown_subtype` otherwise); it defaults to
the catalog entry's. Every component carries `serviceable`, derived from
type and subtype and never stored: whether the part gets maintenance
(service rules and templates, services other than `replace`, a marker on
the bike drawing). A rigid fork is not serviceable: it is tracked
(distance, swaps, history) and holds the front wheel, but rules on it are
`422 not_serviceable`, its templates list is empty, and services other than
`replace` are `422 kind_not_allowed`. Changing a part's subtype to one that
is not serviceable while it has rules is `409 rules_exist`.
`GET /v1/component-types` lists `serviceable` per type and, where a subtype
differs, `subtype_overrides` (`subtype`, `serviceable`, `service_kinds`).

## Catalog

Under the `/v1/catalog` namespace: a shared, read-only catalog of models and consumables that components and
services point to (`catalog_item_id`, `product_id`).

- `GET /v1/catalog/items` lists or searches entries, sorted by brand and
  model, cursor paginated. Filters: `type`, `subtype`, `category`, `q` (part of brand
  and model, or an exact manufacturer part number), `interface`
  (`kind:standard`, e.g. `bearing_size:6902`) and `generic`. A user sees
  verified entries and their own suggestions. `GET /v1/catalog/items/{id}`.
- Each entry has `subtype` (e.g. `cartridge` vs `cup_and_cone` bearing,
  `drip_wax` lubricant), `category` (the riding it is made for: `road`,
  `gravel` or `mtb`; only tires and brakes have one), `mpn` (manufacturer part number), `specs` (other
  data such as bearing dimensions), `interfaces`, `service_intervals` and
  `wear_limits`.
- **Generic entries** (`generic: true`, brand `Generic`) stand for any part
  of a kind, e.g. "6902 cartridge bearing" or "12-speed XD cassette", for
  users who don't know the exact model.
- **Interfaces** are standards where parts meet: `bearing_size`, `axle`,
  `wheel_size`, `freehub_body`, `chain_speed`, `rotor_mount`, `rotor_size`,
  `bb_shell`, `headset_upper`, `headset_lower`. An interface with `slot`
  `null` is the part's own (this bearing is a 6902); with a slot it is what
  the part offers there (this hub takes 6902 bearings in `bearing_left`).
  Each slot in `/v1/component-types` lists the `interface_kinds` that must
  match. This is groundwork: nothing checks compatibility yet.
  `GET /v1/catalog/interface-kinds` lists the kinds and their standards,
  `GET /v1/catalog/types` the catalog types and their subtypes.
- **Service intervals** are the maker's guidance for an entry, each refining
  a service rule template (see [Templates](#service-rules)).
- **Wear limits** (`kind`, `threshold`, `source_url`, `approved_tool`) are the maker's own,
  where they differ from the general ones, e.g. 0.8 % for SRAM Eagle and
  Flattop chains or 1.7 mm for its HS2 rotors (see [Measurements](#measurements)).
- **Builds** (`GET /v1/catalog/builds`, filter `bike_type`) are bikes as
  they come: a `bike_type` and its `parts`, each with a `path` of slot keys
  from the bike (`front_wheel/tire`), `type`, `subtype`, an optional
  `catalog_item_id`, a `name` and `optional` (offered, but only added on
  request, e.g. wheel bearings). Generic builds, one per bike type, back the
  setup guide; builds of real bikes can follow. `POST /v1/bikes` with
  `build: {id, omit, include, rules, starts, makes, mounted_at}` creates the bike with
  those parts mounted and the service rules in `rules`, a list of
  `{part, template, last_service_at}` with `part` a path or `null` for the
  bike, all or nothing. Each rule also takes the `interval_source`, `kind` and
  intervals of `POST /v1/service-rules`, for another interval than the
  template's or a service without one. Without `rules` there are none: the user picks them. A rule counts
  everything its part has ridden, or with `last_service_at` from then: that
  service is recorded, too. Leaving out a part leaves out what is mounted on it. Errors: `unknown_build`, `build_mismatch` (`bike_type`
  differs from the build's), `unknown_part`, and those of creating a rule.
  What the bike had ridden before (`initial_distance`,
  `initial_moving_time`) counts for its parts too.
  Parts that are older or newer than the others go into `starts`, a list of
  `{path, mounted_at, initial_distance, initial_moving_time}`: a part counts
  the rides from its own `mounted_at` on, plus what it had ridden before,
  also if the part it hangs on is newer (`on_bike_since`, see Mounts).
  Parts mounted on it start with it unless they are listed themselves.
  `makes`, a list of `{path, brand, model, catalog_item_id}`, says what parts
  are. It takes the place of the build's `catalog_item_id`, and brand and model
  become the part's name. Rules take the intervals that fit them. Errors are
  those of `POST /v1/components`, and `unknown_part`.
- `POST /v1/bikes/{id}/build {id, omit, include, rules, starts, makes, since}` does the same
  for a bike that has no parts, e.g. one from an import, and sets its
  `bike_type`. `since` says what the parts have been through: `first_ride`
  (everything the bike has ridden, or since the last part before them came
  off) or `now` (they are new, except those in `starts`; the rules of the bike
  itself start now, too). A bike with parts is `409 has_parts`.

## Maintenance

### Services

A service is maintenance done on a bike or component at a point in time:
`kind`, `performed_at`, an optional `product_id` (a
consumable from the catalog such as the wax used; `unknown_product`,
`product_not_consumable`) and `notes`.

A waxing can also say how the chain was before it: `condition_before`
(`still_smooth`, `getting_dry`, `noisy`, or `null`) and `wet_before` (ridden in
the wet since the last waxing). That is about the waxing before this one: with
the product of that one and the distance since, it tells how long a wax
really lasts. Clients ask once the service is saved and add the answer with
`PATCH`. Other kinds refuse both (`422 condition_not_allowed`), and both are
dropped when a waxing is corrected to another kind.

Service kinds are a fixed list (unknown ones are `422 invalid_body`):

| Kind                             | What                                                  |
| -------------------------------- | ----------------------------------------------------- |
| `wax`, `lube`                    | Chain treatment                                       |
| `clean`                          | Cleaning (drivetrain, bike)                           |
| `sealant_refresh`                | Tubeless sealant topped up or replaced                |
| `brake_bleed`                    | Hydraulic brakes bled                                 |
| `pad_check`                      | Brake pads inspected                                  |
| `check`                          | Any other inspection                                  |
| `replace`                        | The part replaced (on rules: when to replace it)      |
| `truing`                         | Wheel trued, spoke tension checked                    |
| `hub_service`, `freehub_service` | Hub or freehub cleaned and greased                    |
| `overhaul`                       | Full service (bike, bottom bracket, bearings …)       |
| `lower_leg_service`              | Fork lowers off, seals cleaned, bath oil changed      |
| `air_can_service`                | Rear shock air can off, seals cleaned and greased     |
| `damper_service`                 | Full fork or shock service: damper and spring rebuilt |

Each component type allows only the kinds that fit it, fixed in code
(`ServiceKind::allowed_on`) and listed as `service_kinds` in
`GET /v1/component-types`; services and rules of other kinds are
`422 kind_not_allowed` (no wax on a rotor). The same entry names the
type's `measurement` and whether clients offer to record it on its own
(`measure_alone`; pad thickness is taken at a `pad_check` instead), and
per service kind the units its rules may count in, the main one first
(`interval_units`).

| Component type                         | Service kinds                                             |
| -------------------------------------- | --------------------------------------------------------- |
| `bike`                                 | `clean`, `check`, `overhaul`                              |
| `brake`                                | `brake_bleed`, `check`, `overhaul`, `replace`             |
| `chain`                                | `wax`, `lube`, `clean`, `replace`                         |
| `cassette`, `rotor`                    | `clean`, `check`, `replace`                               |
| `tire`                                 | `sealant_refresh`, `check`, `replace`                     |
| `pads`                                 | `pad_check`, `replace`                                    |
| `front_wheel`, `rear_wheel`            | `truing`, `hub_service`, `check`, `replace`               |
| `freehub`                              | `freehub_service`, `clean`, `replace`                     |
| `bearing`, `bottom_bracket`, `headset` | `check`, `overhaul`, `replace`                            |
| `fork`                                 | `lower_leg_service`, `damper_service`, `check`, `replace` |
| `rear_shock`                           | `air_can_service`, `damper_service`, `check`, `replace`   |
| any other                              | `check`, `replace`                                        |

- `POST /v1/services` records one. `measurements` in the same body are
  taken at the service, e.g. chain elongation when waxing, and get its time.
  `replacement_id` names a part of the same type from stock that takes the
  place of the serviced one at that moment, like
  [`replace`](#mounts): both are recorded, or neither.
- `GET /v1/components/{id}/services` lists the history, newest first
  (filter `kind`). Works for bikes too.
- `GET`, `PATCH`, `DELETE /v1/services/{id}`. Deleting a service keeps the
  measurements taken at it.

### Service rules

A service rule is recurring maintenance on a bike or component, e.g. "wax
the chain every 500 km": `kind` (the service kind that resets it) and up to
three intervals, `interval_distance` (metres), `interval_moving_time`
(seconds) and `interval_days`. It is due at whichever is reached first
(`no_interval` without any). Each kind has units it counts in, the main one
first: distance for wear from riding (`wax`, `lube`, `clean`, `pad_check`,
`check`, `replace`, `overhaul`), days where time alone ages it
(`sealant_refresh`, `brake_bleed`), distance or days for wheel work
(`truing`, `hub_service`, `freehub_service`: km by default, a maker's time
interval allowed), and moving time or days for suspension
(`lower_leg_service`, `air_can_service`, `damper_service`: makers give ride
hours, often "or yearly"). A rule needs an interval in one of its kind's units
(`422 unit_interval_missing`); the first one it has is its
`push_back_unit`. One rule per component and kind
(`409 rule_exists`). A rule without `kind` and without `template` is
`422 no_kind`.

A rule counts from the latest service of its kind on the component; before
the first one everything counts that the component has been through, with its
`initial_distance` and `initial_moving_time`: a hub added with 12,000 km and
no service is due at once. `counted_from` is then its first mount (of a bike:
its first ride or part), which the days interval counts from. A `starts_at`
starts the count at that time instead; `null` goes back. Usage since
then follows the component through mounts and moves like all usage, with
the component type's `counted_activity_types`. Every response carries the
computed `status`: `counted_from`, `last_service_id`, `distance` and
`moving_time` since then, `remaining_distance` and `remaining_moving_time`
(negative when overdue), `due_by` for the days interval, `limiting` (the
interval closest to due), `progress` (the
largest share of an interval used up, `1.0` = due), `due` and `noted_dry`
(see below).

- `GET /v1/service-rules` lists them most urgent first (highest
  `progress`), always on one page. Filters: `component_id`, `due`.
- `POST /v1/service-rules/batch {rules}` creates up to 50, all or none.
- `POST /v1/service-rules`, `GET`/`PATCH`/`DELETE /v1/service-rules/{id}`.
  `notify` (default `true`) sends a reminder when the rule becomes due.
  Deleting a rule keeps the services and deferrals of its kind, and a new rule
  counts from them. A new rule is not the old one, though (guidance as of now,
  no intervals to switch back to): to offer an undo, delete only once it is over.

**Interval sources.** A rule has up to three intervals to choose from, listed
in `options`, each with its `source`:

- `manufacturer`: a maker's guidance, with `maker` and `source_url`. It is only
  offered for the maker's own parts, and only where it gives an interval: a
  Halo interval has no place on a DT Swiss wheel. For waxing and sealant the
  brand of the product used last counts, not that of the chain or tire.
- `partcycle`: our recommendation, `source_url` says what it is based on.
  There is always one for the kinds that have a template.
- `own`: set by the user.

`scope` says what a value of the first two holds for. The most specific wins:

- `model`: for one [catalog](#catalog) entry, `based_on`: the product of the
  latest service of the kind, else the component's own model
  (`catalog_item_id`).
- `brand`: for all of a brand. The brands are a fixed list in the catalog. A
  component without a catalog entry is of the brand that its `brand` and
  `model` start with, whatever the case, gaps and hyphens ("DTSwiss",
  "dt-swiss ARC 1400"). In words of the user's own it gets the brand's value at
  most, never that of a model.
- `general`: for every part, only ours. Clients say that it is a rough guide.

`product_subtype` says for which form of the product it is, e.g. `drip_wax`:
who does not name the wax can log the generic hot or drip wax.

Not every rule has all three. Exactly one is active, `interval_source`, and
only it makes the rule due. `PATCH` with `{"interval_source": "partcycle"}`
switches (`422 source_without_interval` if there is none); the user's own
interval is kept to switch back to with `own`. Sending `interval_*` makes
them the user's own; fields left out keep their active value, so to replace
the interval send all three, `null` for those not wanted. Values together
with another source than `own` are `422 intervals_not_own`. Changing `kind`
alone makes the intervals the user's own too.

A rule keeps the values it was given: guidance that changes later, or a new
product, never moves it. Its `interval_*` then differ from the active
source's option, which clients offer as an update; sending the same
`interval_source` again takes it. The same goes for a brand or model set later:
its values are offered, the interval stays. A rule with a maker's interval that
is not offered any more (another brand, another wax) shows as `partcycle`.

**Templates.** `GET /v1/service-rule-templates` (filter `component_type`)
lists suggested rules with their `options`, those that hold for every brand.
`specific` has what a brand or a model (`catalog_item_id`) is offered instead,
for a part still to be added. The template's own `interval_*` and
`interval_source` are what a new rule starts with: the manufacturer's, unless
only ours counts in the kind's main unit (hubs wear by riding, but makers give
months).

| Template                                               | Manufacturer                                                          | PartCycle, general                                           |
| ------------------------------------------------------ | --------------------------------------------------------------------- | ------------------------------------------------------------ |
| `chain_wax`                                            | by product; Silca 480 km for its hot waxes, 160 km for its drip waxes | 300 km, after Cyclowax; 160 km after a drip wax, after Silca |
| `tire_sealant`                                         | by product, 30 to 180 days; Stan's 90 days                            | 90 days, after Stan's                                        |
| `brake_bleed`                                          | 730 days (SRAM's brakes with mineral oil: DB, Motive, Maven)          | 365 days, after SRAM's brakes with DOT fluid                 |
| `pads_check`                                           |                                                                       | 500 km: pads wear with braking, not time                     |
| `*_wheel_true` (check spoke tension and true)          | 3,200 km (Halo)                                                       | 3,200 km, after Halo                                         |
| `*_wheel_hub_service`                                  | 365 days (DT Swiss)                                                   | 10,000 km                                                    |
| `freehub_service`                                      | 180 days (DT Swiss)                                                   | 5,000 km, half the hub's like the maker's time               |
| `fork_lower_leg_service`, `rear_shock_air_can_service` | 50 ride hours (RockShox)                                              | 50 ride hours, after RockShox                                |
| `fork_damper_service`, `rear_shock_damper_service`     | 125 ride hours (FOX), 200 (RockShox Deluxe and Super Deluxe)          | 125 ride hours, after FOX                                    |

Our waxing intervals are a rough start: the shortest that a maker in the
catalog gives for a hot wax and for a drip wax. How long a wax really lasts
depends on the rider, the road and the dust, so no wax has one of ours for the
product alone. While the wax is not known, the value for hot waxes holds.

Sealants have their maker's value where it gives one, of a range the lower
end: 30 days for Orange Seal Regular, 180 for Silca. The others (e.g.
Vittoria, Hutchinson) only have ours.

Bottom brackets have no template: how long they last and whether they can be
opened differs too much between models. As for any part, the user can set a
rule with an interval of their own.

The makers' "or yearly" for suspension can be added as `interval_days`.
Clients offer templates when a part is added, and later on parts without a
rule; nothing is created automatically. `POST /v1/service-rules` with `"template": "chain_wax"` takes
`kind` and the intervals from it; `interval_source` picks another option, and
intervals in the request replace the template's as the user's own
(`unknown_template`, `template_mismatch` for another component type). With
`component_id` the list holds the templates for that component, with the
intervals for its brand and model.

**Checked, still fine (deferrals).** When the user inspects a part and it
is still fine, `POST /v1/service-rules/{id}/deferrals` pushes the rule's
due point back for its current cycle by a fixed amount in the rule's
`push_back_unit` (`extend_distance`, `extend_moving_time` or
`extend_days`; any other is `422 wrong_unit`). The rule's other intervals
move by the same share. Clients offer presets in that unit: kilometres or
miles for distance, weeks or months for days (sealant: `extend_days` 7,
14, 30). An
interval that is already overdue first catches up to now, so the rule is
not due afterwards. Deferrals add to the intervals in `status.deferred`
(`count`, `distance`, `moving_time`, `days`) until the next service of the
rule's kind; the intervals themselves stay. `201` returns the deferral with
the rule's new state in `rule`.

A deferral is an inspection record of the component and kind, not of the
rule: it keeps the intervals and usage at that point (`interval_*`,
`used_distance`, `used_moving_time`) and `notes`, and survives deleting the
rule. That is the data to refine intervals later.
`GET /v1/service-rules/{id}/deferrals` lists them, newest first;
`DELETE /v1/service-rule-deferrals/{id}` undoes one.

Whether a rule may move depends on the kind of rule (component type and
service kind), shown as `deferral` on every rule:

- `allowed`: any number of times.
- `limited`: safety-relevant work (`brake_bleed`) moves at most half of
  each interval per cycle in total (`409 deferral_limit`).
- `measure_instead`: wear only shows with a tool or is settled by a limit,
  so a `replace`, `check` or `pad_check` rule on a chain, rotor or tyre takes a measurement
  (`measured_by`, e.g. `chain_elongation`) instead
  (`409 measure_instead`); for a check, recorded with a service of the
  rule's kind, which resets it.

Brake pads can be judged by eye: such rules are `allowed` and still name
`measured_by` (`pad_thickness`), so clients offer measuring next to
"checked, still fine". Tyre tread is settled by measuring against a limit
(`tread_depth`, `measure_instead`), never pushed back.

A rule whose `starts_at` lies ahead cannot move (`409 rule_not_started`).

**Sounds dry (dry notes).** The user can hear that a chain needs wax before
the interval says so. `POST /v1/service-rules/{id}/dry-notes` (no body, only
for `wax`, else `422 kind_not_allowed`) makes the rule due from then on, until
the next waxing. The interval and `progress` stay as they are. `201` returns
the rule; `status.noted_dry` has the note's `id`, `noted_at` and the
`distance` and `moving_time` ridden in the cycle by then. One per cycle
(`409 already_noted`), and the rule cannot be pushed back meanwhile
(`409 noted_dry`). `DELETE /v1/dry-notes/{id}` undoes it. Like a deferral, a
note belongs to the component and kind and survives deleting the rule.

**Reminders.** A background job checks every hour. Each user gets at most
one email per run, listing every rule with `notify` on a component that is
not retired, which is due and was not reminded in its current cycle. A
cycle starts at `counted_from`, so a rule is reminded once until a service
resets it, however long it stays overdue. If a correction makes it not due after
all (what the part had ridden before, a deleted ride), it is reminded again when
it is due. Changing a rule's intervals or
`starts_at` starts a new cycle, and so does a deferral for reminders: the
rule is reminded again once it reaches its new due point. The email is sent by a job of its own,
retried with backoff (up to 10 tries) if the mail server fails, and goes out
once even if the server crashes mid-run. Reminders go by the intervals alone:
a dry note sends none, the user knows already. Reminders are notifications of
kind `service_due` and follow the user's
[notification settings](#notification-settings).

### Measurements

Measured wear, the basis for the forecast later. Each `kind` belongs to one
component type and has a fixed `unit` that follows from the kind (it is
not stored):

| Kind               | Component type | Unit      |
| ------------------ | -------------- | --------- |
| `chain_elongation` | `chain`        | `percent` |
| `tread_depth`      | `tire`         | `mm`      |
| `pad_thickness`    | `pads`         | `mm`      |
| `rotor_thickness`  | `rotor`        | `mm`      |

`value` is a JSON number (stored with three decimals); implausible values
are `invalid_value`, a kind on the wrong component type
`measurement_kind_mismatch`. `tool` says how it was measured
(`checker_tool`, `reference_chain`, `caliper` …). Chain elongation from a
comparison with a new chain is the difference in length over the full chain
in percent; clients do that arithmetic. `pad_thickness` is the friction
material only, without the backing plate, since plates differ between
pads: measured with a caliper as pad with plate minus plate alone, which
clients can ask for as two values and subtract.

**Worn out.** Like the interval of a service rule, a wear limit comes from
one of three sources, listed in the `limits` of a component's `wear`:

- `manufacturer`: the maker's for the catalog entry (`wear_limits`, SRAM Eagle
  and Flattop chains 0.8 %, its HS2 rotors 1.7 mm), else the one its brand gives for all its parts of
  the kind, as for service intervals (Shimano: `pad_thickness` 0.5 mm, `rotor_thickness` 1.5 mm). With
  `approved_tool` it only holds when measured with a tool the maker approves,
  listed at `source_url`.
- `partcycle`: our recommendation, for any maker's part. `chain_elongation`
  0.5 % for 11-speed and more, 0.75 % up to 10 speeds (Park Tool; the speeds
  come from the chain's catalog entry, 0.5 % without one), `pad_thickness`
  0.5 mm and `rotor_thickness` 1.5 mm (after Shimano). `tread_depth` has none.
- `own`: set by the user.

`scope` is that of the service intervals.

Exactly one is active, `limit_source`, and only it makes the part worn: the
one the user chose, else the manufacturer's, else ours.
`PATCH /v1/components/{id}/wear-limits/{kind}` with `{"source": "partcycle"}`
switches (`422 source_without_limit` if there is none) and
`{"threshold": 0.65}` sets the user's own, which becomes active. It is kept to
switch back to with `own`; `"threshold": null` removes it. A value together
with another source is `422 limit_not_own`. The answer is the `wear` as it is
now. Switching can make a part worn at once, without a notification.

When a new
measurement (alone or with a service) is the latest of its kind and
reaches the limit for the first time on that part, the user gets a
`part_worn` notification (on by default, can be snoozed per part). Later
measurements while still worn send nothing; a snoozed one comes back only
while the part is in use and still worn. Corrections (`PATCH`) do not
notify.

- `POST /v1/measurements` records one without a service; `GET
/v1/measurements/{id}` reads one.
- `GET /v1/components/{id}/measurements` lists them, newest first (filter
  `kind`), each with the `service_id` it was taken at, if any.
- `PATCH`, `DELETE /v1/measurements/{id}`; the kind cannot change.
- `GET /v1/components/{id}` carries `wear`: per measurement kind of the
  part's type that has a measurement or a limit, the active `limit`, its
  `limit_source`, the `limits` to choose from, the `first` and `latest`
  measurement (each with the `distance` ridden by then), `worn`, the `direction` the value moves
  (`grows` for chain elongation, `shrinks` for thicknesses) and
  `new_value` where a new part's value is fixed (`0` for chain
  elongation). Clients draw a bar from `new_value` (else `first`) to
  `limit`. Lists leave it out.
- `GET /v1/components/{id}/usage-history` returns `points`: the component's
  usage at each moment of its history (services, measurements, start and
  end of its mounts and of its time on a bike), oldest first. Clients match
  them by time, e.g. to draw wear over the distance ridden. A ride counts
  once it has started, and at the same time the event comes first. `bikes`
  lists where it was from when to when, through whatever it hung on.
  Computed on read.

## Activities

An activity is one ride as a slim summary: `started_at`, `distance`,
`moving_time`, `elevation_gain` and `elevation_loss` (metres climbed and
descended, `null` if unknown; descent matters for brake wear), `type`, `bike_id`, an optional `name`, the
`start` point (for the weather later) and its `source` with `external_id`.
Tracks, streams and imported files are never stored; files are parsed and
discarded. Usage of bikes and components is computed from these rows.

- `type` is one of `ride`, `gravel_ride`, `mtb_ride`, `e_bike_ride`,
  `e_mtb_ride`, `virtual_ride`. Component types decide which types they count
  (`counted_activity_types`), e.g. tyres ignore `virtual_ride`.
- `GET /v1/activities` lists newest first. Filters: `bike_id`,
  `unassigned=true`, `from` (inclusive) and `to` (exclusive) on `started_at`.
- `POST /v1/activities` records a ride by hand (`source: manual`). Without
  `bike_id` it goes to the default bike, if there is one; `bike_id: null`
  leaves it unassigned.
- `elapsed_time` (seconds, pauses included) defaults to `moving_time` and is
  never shorter.
- `PATCH /v1/activities/{id}` assigns it to another bike (`bike_id`, `null`
  unassigns) or corrects fields. Imported activities keep `source` and
  `external_id`.
- `DELETE /v1/activities/{id}` removes it.

**No overlaps.** One person rides one bike at a time, so a user's activities
never overlap in time, whatever their source or bike. An activity occupies
`[started_at, started_at + elapsed_time)`; back to back is fine. A database
exclusion constraint backs this up. When a new or moved activity overlaps
others:

- **Same ride** (duplicate): the same `source` and `external_id`, or a single
  overlapping activity whose interval shares at least 90 % (intersection over
  union) and whose distance differs by at most 5 % or 200 m. Imports skip it
  silently and report it; `POST`/`PATCH` answer `409 duplicate_activity`.
- **Otherwise** a conflict the user decides: `POST`/`PATCH` answer
  `409 activity_overlap`. Both 409s list the clashing ids in `conflicts`.
  `POST` with `replace_overlapping: true` keeps the new activity and deletes
  the ones it overlaps.

### What a ride did to the parts

`GET /v1/activities/{id}/effects` answers `{"parts": [...]}`: the bike and
every part mounted on it when the ride started, at any depth, also those that
hang elsewhere today. The bike comes first and parents before their parts
(`parent_id`, `slot`). A ride without a bike has no parts. Each part has

- `counted`: the distance and moving time it counted, `null` if its type does
  not count this type of ride (tyres on a `virtual_ride`),
- `usage_after`: its usage up to and including the ride,
- `rules`: its service rules that count distance or moving time, closest to
  due first, each with its status `before` and `after` the ride (the `status`
  of a service rule). A ride made a service due if `due` is false before and
  true after.

Everything is as of the ride: an old ride shows the cycle it was in, with the
services and push-backs made up to its start. `reset_by` is the service that
ended that cycle later. Days are counted up to the start of the ride in both
states, so they differ only by the ride. Rules that count days only, rules that
started after the ride and rules of parts that did not count it are left out.
Intervals are today's, earlier ones are not kept. Nothing of this is stored, so
moving a ride to another bike or correcting it needs no recalculation.

### Importing files

`POST /v1/activities/import` takes `multipart/form-data` with one `files`
part per file: FIT, GPX or TCX, plain or gzipped (`.fit.gz`). A request
holds up to 100 MiB, 2000 files and 2 GiB unpacked (`413` beyond that); a file
up to 64 MiB unpacked and 100 rides (`file_too_large`). A user's uploads are
worked one after the other. When many users upload at once, a request waits up
to 30 seconds for its turn, then gets `503 uploads_busy`. The format is detected from the content, not the name. Optional parts:
`bike_id` puts every ride of the upload on that bike, `unassigned=true` leaves
them without one; otherwise they go to the default bike.

Files are parsed and dropped. A FIT file yields one ride per session (so a
multisport file gives its cycling legs); a TCX file one per `<Activity>`; a GPX
file one ride. GPX distance, moving time (legs faster than 3.6 km/h) and
elevation gain and loss (3 m hysteresis) are computed from the track; FIT
session totals and TCX lap totals (time, distance) are taken as recorded. Non-cycling sports are
skipped. `external_id` is the SHA-256 of the decompressed file.

The response is `200` with counts and one result per ride or unreadable file:
`created`, `duplicate` (with the existing `activity_id`), `conflict` (with a
`conflict_id`, see below), `skipped` (`not_a_ride`) or `failed`
(`unsupported_file`, `invalid_file`, `no_timestamps`, `file_too_large`,
`invalid_values`). Uploading the same files again only reports duplicates.

### Conflicts to resolve

An imported ride that overlaps other activities without being the same ride
is not stored as an activity. It waits in `/v1/activity-conflicts` (the "to
resolve" list) until the user decides; one import never asks per ride.

- `GET /v1/activity-conflicts` lists them, oldest first, each with the
  `incoming` ride and the `existing` activities it overlaps right now.
- `GET /v1/activity-conflicts/count` only says how many there are, e.g. for a
  badge.
- `POST /v1/activity-conflicts/{id}/accept` keeps the incoming ride: it
  deletes the overlapping activities and stores the ride (`201`, the activity).
- `DELETE /v1/activity-conflicts/{id}` keeps the existing activities and drops
  the incoming ride.

Importing the same ride again while its conflict is open updates that entry
instead of adding another. Merging two recordings into one is not supported
yet.

### Strava bulk export

History from Strava comes from the user's own data export ("Download your
account data"), imported once; the Strava API is not used. Later rides come
from files or other services. A second export later only adds what is new.

1. `POST /v1/strava-imports` with `multipart/form-data`, part `file`: the
   export ZIP as is (up to 1 GiB by default, else `413 payload_too_large`).
   `GET /v1/strava-imports/limits` names the server's limit as `max_bytes`.
   The `media` folder (photos and videos, most of the size) is never read, so
   the user may delete it from a ZIP that is too large.
   The server stores it until a background job has read it;
   the answer is `202` with `status: processing`. One import per user is
   uploaded and read at a time: another upload meanwhile gets
   `409 import_running`. Room is set aside when an upload
   starts (its `Content-Length`, else the largest size allowed); without
   enough of it, the upload gets `503 import_storage_full`: try again later.
   `GET /v1/strava-imports` lists the user's imports that wait to be read or
   applied, newest first, so a client can pick one up again.

   Better, a client reads the export on the user's device and sends only what
   it holds: `POST /v1/strava-imports/parsed` with `bikes`, `rides`,
   `not_rides` and `unreadable` as JSON (up to 32 MiB). The answer is `201`
   with `status: ready`, so step 2 falls away, and there is no notification.
   The web app does this with the server's own reader
   (`server/crates/import`), compiled to WebAssembly, and uploads the ZIP only
   if that fails. A native app can use the same crate.

2. `GET /v1/strava-imports/{id}` until `status` is `ready`, showing
   `progress` (`files_done` of `files_total` original files) meanwhile, or
   `failed` with `error`: `not_a_zip`, `no_activities_csv`,
   `unknown_csv_layout`, `export_too_large` (more than 50,000 rides, 1,000
   bikes or 20 GiB unpacked), `upload_lost` (upload again), `internal` (the
   server could not finish reading it: it crashed while reading it twice,
   or it took over 30 minutes). The
   `summary` lists the bikes of the export (`bikes.csv` plus gear seen on
   rides) with ride count, distance, first and last ride and a
   `suggested_bike_id` (same Strava gear id as before, or the same name), and
   counts rides, `already_imported`, `conflicts`, `without_gear`,
   `not_rides`, `unreadable` (original files that could not be read) and
   `implausible` (rides with impossible values, left out).
   Reading the export ends with an `import_finished` notification (off by
   default), so the user may leave meanwhile.
3. `POST /v1/strava-imports/{id}/apply` with one mapping per Strava bike that
   has rides: `{"key", "action": "assign", "bike_id"}`, `{"key", "action":
"create", "retired": false, "bike_type": "gravel"}` (`bike_type` may be
   `null` or absent) or `{"key", "action": "unassigned"}`, plus
   `without_gear` (a bike id or `null`). Rides are stored by the overlap rule:
   duplicates skipped, conflicts parked in `/v1/activity-conflicts`. Mapped and
   created bikes remember the Strava gear id. If the user has no default bike,
   the created, not retired bike with the latest ride becomes the default.
   The import is then gone; `DELETE /v1/strava-imports/{id}` drops it
   unapplied, and unapplied imports expire after a day.

Only `activities.csv`, `bikes.csv` and the original files of rides are read,
those in parallel; the archive is deleted once read, and nothing of the
original files is stored. Headers and activity
types are localised: columns are found by English or German name, otherwise
by position in the current layout. CSV dates are UTC; where an original file
exists it supplies the exact start time and the start point. Distance, moving
and elapsed time and elevation come from the CSV's raw columns (metres,
seconds; elevation gain and loss). Activity types in an unknown language fall back to the original
file; without one, such rows are left out rather than risk a run on a bike.

### Integrations

Integrations are links to accounts at other services that rides come from
automatically. Each provider has its own resource under
`/v1/integrations/{provider}`; the only provider so far is `intervals`
(Intervals.icu). `GET /v1/integrations` lists every provider with the ways
this server offers to link it (`methods`: `oauth`, `api_key`; empty: not
offered) and the user's `connection` (`null`: not linked). An unknown
provider is a `404`. One-off imports such as the Strava export are not
integrations; they have resources of their own (`/v1/strava-imports`).

A user links one account per provider, and an account links to one user
(`409 account_already_linked`). Linking goes through OAuth with PKCE:

1. `POST /v1/integrations/{provider}/authorizations` → `201 {authorize_url,
state, expires_at}`. The client opens `authorize_url`; the flow is valid
   for ten minutes.
2. The provider redirects to the server's configured redirect URI (a page
   of the web app, `/integrations/intervals/callback`) with `code` and
   `state`. The page passes both on:
   `PUT /v1/integrations/{provider} {"method": "oauth", "state", "code"}` →
   `200` with the connection. `state` is single use and belongs to the user
   and provider that started the flow (`422 invalid_state` otherwise); a
   code the provider refuses gives `422 provider_rejected`.

Where the server allows it (self-hosting), `PUT /v1/integrations/{provider}
{"method": "api_key", "api_key"}` links with a personal API key instead
(`409 api_key_not_allowed` otherwise). A server without
`TOKEN_ENCRYPTION_KEY` answers `503 integrations_not_configured`, one
without an OAuth app for the provider `503 oauth_not_configured`. When the
provider does not answer properly: `502 provider_unavailable`.

`GET /v1/integrations/{provider}` shows the linked account (`provider`,
`account_id`, `account_name`, `method`, `scope`, `connected_at`; `404` if
none), the sync state and the account's bikes at the provider (`gear`, read
when linking and at every sync; components, shoes and other gear are left
out). `DELETE /v1/integrations/{provider}` unlinks and revokes our app's
access at the provider; imported rides stay. Tokens and keys are stored
encrypted (XChaCha20-Poly1305, bound to the user).

**Setup and sync.** A new link is in `status: setup`: nothing is imported
until the user maps the bikes with `POST /v1/integrations/{provider}/setup`
→ `202`:

```json
{
  "bikes": [
    { "key": "b1", "action": "assign", "bike_id": "..." },
    { "key": "b2", "action": "create", "retired": true, "bike_type": "road" },
    { "key": "b3", "action": "unassigned" }
  ],
  "without_gear": "<bike id or null>",
  "history_from": "2025-01-01"
}
```

The mapping has the same shape as the Strava import's: `key` is the bike's
`key` in `gear` (the provider's gear id). Each bike shows a `suggested_bike_id` (same name) while unmapped. The link
turns `active` and a full sync from `history_from` (`null`: everything) runs
in the background. Mapping again later, e.g. for a new bike, moves the rides
that sit where the old mapping put them or nowhere; rides moved by hand
stay. A ride's bike: mapped gear → that bike (several gears
may share one), no gear → `without_gear`,
unmapped gear → none (the bike's `unassigned_rides` counts them). Codes:
`unknown_bike_key`, `duplicate_bike_key`, `unknown_bike`.

New rides arrive by webhook: the provider posts to `POST /v1/webhooks/{provider}`
(public, checked by the provider's shared secret: `403 invalid_webhook_secret`;
`404` where the server has no secret for it). Every event about an activity
queues a sync of that account's last days; bursts within a minute fold into
one. Besides that, active links sync every six hours;
`POST /v1/integrations/{provider}/sync`
→ `202` asks for one now (`409 setup_required` before the setup). A sync
rereads a few days before the last one, so late uploads and edits arrive.
Rides follow the overlap rule (duplicates skipped, overlaps parked in
`/v1/activity-conflicts`); rides already imported are updated in place
(name, numbers, type; times only if they still fit; the bike only if the
gear changed and the ride was where the old gear put it). Rides the user
deletes or whose conflict they drop are not brought back. Only the summary
is stored. Rides a sync parks anew come with an `activity_conflicts`
notification. Rides a provider has but may not pass on are only counted
(`withheld_rides`). If the provider revokes access, syncing stops with
`sync_error: unauthorized` until the user links again.

#### Intervals.icu

Intervals.icu is the automatic source of rides: it collects them straight
from Garmin, Wahoo, COROS and other devices, and we read them from there.
Rides that reach Intervals only through its Strava connection are withheld
by Intervals' API (Strava's terms), so history from Strava comes from the
Strava bulk export instead. The account id is Intervals' athlete id.

Rides that Intervals got from Strava come back as empty stubs; they are only
counted (`withheld_rides`) so the app can explain why they are missing.
Besides the summary we keep where Intervals got the ride (`origin`, e.g.
`GARMIN_CONNECT`) and the recording device (`device_name`): Intervals' API
terms ask to keep that attribution, Garmin's in particular. Intervals' list
carries no start point.

Intervals' webhook payload is `{"secret", "events": [{"athlete_id", "type",
"timestamp"}]}`; `ACTIVITY_*` events trigger a sync, others are ignored.
