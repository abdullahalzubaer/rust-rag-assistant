#!/bin/sh
# Fetch a pinned public release on demand. Only --live sends input to InnKube.
set -eu
cd "$(dirname "$0")/.."
umask 022
# Only the public data is mounted into the unprivileged container.
mkdir -p .eval/data
release=e0970de1b1207c2a9506adf238e6e1a22037e38a
suite=${1:-}
case "$suite" in
    mtragun) checksum=68053f709c928570718fd2c88455eccf974746f5bfa2206d7fd39b969acb21d4 ;;
    mtrag) checksum=b3dde4076f9f692a99513e424a0a39f57591dbe45600a4c1017aaa7a7edcfaac ;;
    custom) ;;
    *) echo "Usage: $0 (mtragun | mtrag | custom) [--model ALIAS|all] [--live] [--agent-first-k 1..5] [--limit N] [--offset N] [--ids LIST]" >&2; exit 2 ;;
esac
shift
live=false
for arg in "$@"; do
    if [ "$arg" = --live ]; then live=true; fi
done
if [ "$suite" != custom ]; then
    file=".eval/data/$suite-$release.jsonl"
    if [ ! -f "$file" ]; then
        url="https://raw.githubusercontent.com/IBM/mt-rag-benchmark/$release/$suite-human/generation_tasks/reference.jsonl"
        curl -fsSL --retry 2 "$url" -o "$file.part"
        printf '%s  %s\n' "$checksum" "$file.part" | sha256sum -c - >&2
        mv "$file.part" "$file"
    fi
    printf '%s  %s\n' "$checksum" "$file" | sha256sum -c - >&2
    version="$suite-$release"
    set -- mtrag "/data/${file##*/}" "$@"
else
    version="custom-$(sha256sum backend/src/eval/custom.json | cut -d' ' -f1)"
    set -- custom "$@"
fi
revision=$(git describe --always --dirty 2>/dev/null || echo unknown)
docker compose build backend >&2
if [ "$live" = true ]; then docker compose up -d qdrant >&2; fi
docker compose run --rm --no-deps -T -v "$PWD/.eval/data:/data:ro" \
    -e "FOLIO_REVISION=$revision" -e "FOLIO_DATASET_VERSION=$version" \
    backend eval "$@"
