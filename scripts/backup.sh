#!/usr/bin/env bash
# Dumps the database in DATABASE_URL to the file named as argument, then
# restores the dump into an empty throwaway database: a backup that cannot be
# restored fails here and not on the day it is needed.
#
# Needs Docker. Runs every night in .github/workflows/backup.yml, whose log is
# public: print nothing about the data or the server.
set -euo pipefail

file=${1:?usage: DATABASE_URL=... scripts/backup.sh <file>}
: "${DATABASE_URL:?}"
# pg_dump must not be older than the server.
image=postgres:19

# Connection errors name the host and the user, which are part of the secret.
if [[ ${GITHUB_ACTIONS:-} == true ]]; then
	authority=${DATABASE_URL#*://}
	authority=${authority%%/*}
	host=${authority##*@}
	echo "::add-mask::${host%%:*}"
	echo "::add-mask::${authority%%:*}"
fi

# Checks the server's certificate against the ones this machine trusts, unless
# the address asks for something else.
ca=/etc/ssl/certs/ca-certificates.crt
docker run --rm --network host --env DATABASE_URL --env SSL_CERT_FILE="$ca" \
	--env PGSSLMODE=verify-full --env PGSSLROOTCERT=system \
	--volume "$ca:$ca:ro" \
	"$image" sh -c \
	'exec pg_dump --format=custom --no-owner --no-privileges --lock-wait-timeout=60s --dbname="$DATABASE_URL"' \
	>"$file"

check=$(docker run --rm --detach --env POSTGRES_PASSWORD=postgres "$image")
trap 'docker rm --force --volumes "$check" >/dev/null' EXIT

# Over TCP: while it sets itself up, the server only listens on its socket.
for _ in {1..60}; do
	docker exec "$check" pg_isready --quiet --host 127.0.0.1 --username postgres && break
	sleep 1
done
docker exec --interactive "$check" \
	pg_restore --username postgres --dbname postgres --no-owner --exit-on-error <"$file"

# An empty dump restores without an error as well.
migrations=$(docker exec "$check" psql --username postgres --no-align --tuples-only \
	--command 'SELECT count(*) FROM _sqlx_migrations')
((migrations > 0))
echo "The backup is complete and can be restored."
