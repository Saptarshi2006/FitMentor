#!/bin/sh
set -eu

if [ -z "${REDIS_PASSWORD:-}" ]; then
  echo "REDIS_PASSWORD must be set" >&2
  exit 1
fi

umask 077
redis_config="$(mktemp)"
printf '%s\n' \
  'bind 0.0.0.0 ::' \
  'protected-mode yes' \
  "requirepass $REDIS_PASSWORD" \
  'appendonly yes' \
  'maxmemory 128mb' \
  'maxmemory-policy noeviction' > "$redis_config"

exec redis-server "$redis_config"
