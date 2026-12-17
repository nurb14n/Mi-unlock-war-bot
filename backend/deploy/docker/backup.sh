#!/usr/bin/env bash
# Backup harian volume miwar (SQLite + sesi) dengan rotasi.
set -euo pipefail

VOLUME="${VOLUME:-docker_miwar-data}"
BACKUP_DIR="${BACKUP_DIR:-/opt/miwar/backups}"
KEEP="${KEEP:-7}"
IMAGE="${IMAGE:-miwar:latest}"

mkdir -p "$BACKUP_DIR"
stamp=$(date +%Y%m%d-%H%M%S)

docker run --rm --user 0 \
    -v "$VOLUME":/data:ro \
    -v "$BACKUP_DIR":/backup \
    --entrypoint tar "$IMAGE" \
    czf "/backup/miwar-$stamp.tgz" -C /data .

# Rotasi: sisakan $KEEP file terbaru.
find "$BACKUP_DIR" -name 'miwar-*.tgz' -type f -printf '%T@ %p\n' \
    | sort -rn | tail -n "+$((KEEP + 1))" | cut -d' ' -f2- | xargs -r rm -f

echo "backup: $BACKUP_DIR/miwar-$stamp.tgz"
