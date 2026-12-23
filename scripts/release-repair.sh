#!/usr/bin/env bash
# Cari draft rilis yang akan dilengkapi satu platform. Dipakai release.yml.
#
#   scripts/release-repair.sh <tag> <target>   ->   tag=...  release_id=...
#
# Hanya draft: rilis yang sudah terbit tidak pernah diubah dari sini.
set -euo pipefail

TAG="${1:-}"
TARGET="${2:-}"
fail() { echo "::error::$1" >&2; exit 1; }

[ -n "$TAG" ] || fail "Choosing a target needs a tag. Leave both at their defaults for a normal release."
[ -n "$TARGET" ] && [ "$TARGET" != "all" ] || fail "Choose the missing platform as the target for ${TAG}."
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || fail "Enter a tag such as v3.39.16."
git rev-parse -q --verify "refs/tags/${TAG}^{commit}" >/dev/null || fail "Tag ${TAG} does not exist."
VERSION="$(git show "refs/tags/${TAG}:src-tauri/tauri.conf.json" | node -p "JSON.parse(require('fs').readFileSync(0, 'utf8')).version")"
[ "v${VERSION}" = "$TAG" ] || fail "Tag ${TAG} contains version ${VERSION}."

FOUND="$(gh api "repos/${GITHUB_REPOSITORY}/releases?per_page=100" \
  --jq "map(select(.tag_name == \"${TAG}\")) | .[0] | select(. != null) | \"\(.id) \(.draft)\"")"
[ -n "$FOUND" ] || fail "There is no draft release for ${TAG}."
[ "${FOUND#* }" = "true" ] || fail "${TAG} is already published, so it is not changed."

echo "tag=${TAG}"
echo "release_id=${FOUND%% *}"
