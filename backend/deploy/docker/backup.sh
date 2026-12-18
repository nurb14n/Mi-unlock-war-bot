#!/usr/bin/env bash
# Backup harian volume miunlock-war (SQLite + sesi) dengan rotasi.
set -euo pipefail

VOLUME="${VOLUME:-docker_miunlock-war-data}"
BACKUP_DIR="${BACKUP_DIR:-/opt/miunlock-war/backups}"
KEEP="${KEEP:-7}"
IMAGE="${IMAGE:-miunlock-war:latest}"

mkdir -p "$BACKUP_DIR"
stamp=$(date +%Y%m%d-%H%M%S)

docker run --rm --user 0 \
    -v "$VOLUME":/data:ro \
    -v "$BACKUP_DIR":/backup \
    --entrypoint tar "$IMAGE" \
    czf "/backup/miunlock-war-$stamp.tgz" -C /data .

# Rotasi: sisakan $KEEP file terbaru.
find "$BACKUP_DIR" -name 'miunlock-war-*.tgz' -type f -printf '%T@ %p\n' \
    | sort -rn | tail -n "+$((KEEP + 1))" | cut -d' ' -f2- | xargs -r rm -f

echo "backup: $BACKUP_DIR/miunlock-war-$stamp.tgz"
