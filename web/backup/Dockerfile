# Runs one backup and stops, see index.ts.

# Not older than the hosted database, or pg_dump refuses to read it.
FROM postgres:19-alpine
# Its own wget cuts off binary files.
RUN apk add --no-cache curl
COPY --chmod=755 backup.sh /usr/local/bin/
# Checks the server's certificate, unless DATABASE_URL asks for something else.
ENV PGSSLMODE=verify-full PGSSLROOTCERT=/etc/ssl/certs/ca-certificates.crt
# PostgreSQL does not start as root.
USER postgres
WORKDIR /tmp
ENTRYPOINT ["backup.sh"]
