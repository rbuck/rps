#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

name="$(basename "$PWD")"
ref="${1:-HEAD}"

commit="$(git rev-parse --verify "${ref}^{commit}")"
sha="$(git rev-parse --short=8 "$commit")"
timestamp="$(date -u +%Y%m%dT%H%M%SZ)"

archive="${name}-${timestamp}-${sha}.tgz"

git archive --format=tar.gz \
    --prefix="${name}/" \
    --output="$archive" \
    "$commit"

printf 'Created %s\n' "$archive"
