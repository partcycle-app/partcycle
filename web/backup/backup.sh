#!/bin/sh
# Dumps the database in DATABASE_URL, restores the dump into an empty throwaway
# database and only then sends it to UPLOAD_URL: a backup that cannot be restored
# fails here and not on the day it is needed.
set -euo pipefail
: "${DATABASE_URL:?}" "${UPLOAD_URL:?}"

echo "Dumping the database"
pg_dump --format=custom --no-owner --no-privileges --lock-wait-timeout=60s \
	--dbname="$DATABASE_URL" --file=database.dump

echo "Restoring the dump"
# Only for this check, so it listens on a local socket and may lose data.
initdb --pgdata=check --auth=trust --no-sync >/dev/null
pg_ctl --pgdata=check --silent --wait --log=/dev/null \
	--options="-c listen_addresses='' -c unix_socket_directories=/tmp -c fsync=off" start
# These lines of an error can quote the data, which must not get into the log.
pg_restore --host=/tmp --dbname=postgres --no-owner --exit-on-error database.dump 2>&1 |
	sed -E '/^(DETAIL|CONTEXT):/d'

# An empty dump restores without an error as well.
migrations=$(psql --host=/tmp --dbname=postgres --no-align --tuples-only \
	--command='SELECT count(*) FROM _sqlx_migrations')
[ "$migrations" -gt 0 ]

echo "Storing the dump"
checksum=$(sha256sum database.dump | cut -d ' ' -f 1)
curl --silent --show-error --fail --upload-file database.dump \
	--header "Checksum: $checksum" "$UPLOAD_URL"
echo "Done"
