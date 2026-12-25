#!/usr/bin/env bash
# Runs the whole app on this machine with example data: Postgres and Mailpit
# in Docker, the API with cargo, the web app with Vite. Used by the Makefile.
#
#   scripts/demo.sh           start; creates the demo data on the first run
#   scripts/demo.sh --reset   throw the demo data away and create it again
#   scripts/demo.sh --lan     also reachable from phones in the same network
#
# The demo has a database of its own (partcycle_demo); `partcycle`, which you
# develop with, is never touched.
set -euo pipefail
cd "$(dirname "$0")/.."

db=partcycle_demo
email=demo@example.com
api_url=http://localhost:8080
web_url=http://localhost:5173
mail_url=http://localhost:8025

reset=false
lan=false
for arg in "$@"; do
  case "$arg" in
    --reset) reset=true ;;
    --lan) lan=true ;;
    *) echo "usage: $0 [--reset] [--lan]" >&2; exit 2 ;;
  esac
done

say() { printf '\n==> %s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

for tool in docker cargo node pnpm curl; do
  command -v "$tool" >/dev/null || fail "$tool is missing; see the requirements in README.md"
done

# Another API on the port would get the demo data into its database.
for port in 8080 5173; do
  if (exec 3<>"/dev/tcp/localhost/$port") 2>/dev/null; then
    fail "port $port is in use; stop the API or web app running there first"
  fi
done

# Only the web app opens up to the network. It passes API calls on, so the API,
# Postgres and Mailpit stay on this machine.
web_host=localhost
if $lan; then
  web_host=0.0.0.0
  # This machine's address on the way out; connecting UDP sends nothing.
  ip=$(node -e '
    const socket = require("node:dgram").createSocket("udp4");
    socket.on("error", () => process.exit(1));
    socket.connect(9, "192.0.2.1", () => {
      console.log(socket.address().address);
      socket.close();
    });
  ') || fail "found no network to share the app in"
  web_url="http://$ip:5173"
fi

say "Postgres and Mailpit"
docker compose --profile e2e up -d --wait db mailpit

in_db() { docker compose exec -T db "$@"; }
drop_db() { in_db dropdb -U postgres --if-exists --force "$db"; }

api_pid=
seeding=false
cleanup() {
  status=$?
  trap - EXIT INT TERM
  if [ -n "$api_pid" ]; then
    kill "$api_pid" 2>/dev/null || true
    wait "$api_pid" 2>/dev/null || true
  fi
  # Half the data would look like all of it on the next start.
  if $seeding; then
    echo "The demo data is incomplete, removing it." >&2
    drop_db || true
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

if $reset; then
  say "Removing the demo data"
  drop_db
fi

say "API (the first build takes a few minutes)"
# From server/, where rust-toolchain.toml pins the toolchain.
(cd server && cargo build -p api)

if [ "$(in_db psql -U postgres -Atc "SELECT 1 FROM pg_database WHERE datname = '$db'")" != 1 ]; then
  seeding=true
  in_db createdb -U postgres "$db"
fi

(
  cd server
  export DATABASE_URL="postgres://postgres:${POSTGRES_PASSWORD:-postgres}@localhost:5432/$db"
  export LISTEN_ADDR=127.0.0.1:8080
  export SMTP_URL=smtp://localhost:1025 MAIL_FROM='PartCycle <noreply@localhost>'
  export WEB_URL="$web_url" COOKIE_SECURE=false
  # Reminders arrive in Mailpit within a minute instead of an hour.
  export REMINDER_CHECK_SECS=60 RUST_LOG="${RUST_LOG:-warn}"
  exec cargo run --quiet -p api
) &
api_pid=$!
until curl -fsS "$api_url/readyz" >/dev/null 2>&1; do
  kill -0 "$api_pid" 2>/dev/null || fail "the API did not start"
  sleep 0.5
done

say "Web app"
(cd web && pnpm install --frozen-lockfile)

if $seeding; then
  say "Demo data"
  (cd web && API_URL="$api_url" MAILPIT_URL="$mail_url" DEMO_EMAIL="$email" node scripts/demo.ts)
  seeding=false
fi

if $lan; then
  cat <<EOF

  Open the app on a phone in the same network. Anyone in it can, so use this
  at home only. If the page does not load, check the firewall for port 5173.
EOF
fi
cat <<EOF

  App      $web_url
  Sign in  $email, the code arrives in Mailpit
  Mailpit  $mail_url
  Stop     Ctrl+C (the data stays; make demo-reset starts over)

EOF
(cd web && API_URL="$api_url" pnpm dev --host "$web_host" --port 5173 --strictPort)
