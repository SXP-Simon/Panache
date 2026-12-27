#!/usr/bin/env bash
set -euo pipefail

: "${GITHUB_REPOSITORY:?}" "${TAG:?}" "${SOURCE_SHA:?}"
# Resolve both annotated and lightweight tags to the commit on GitHub.
remote_sha="$(gh api "repos/$GITHUB_REPOSITORY/commits/refs%2Ftags%2F$TAG" --jq .sha)"
if [[ "$remote_sha" != "$SOURCE_SHA" ]]; then
  echo "::error::$TAG no longer points to the checked release commit."
  exit 1
fi

if draft="$(gh release view "$TAG" --repo "$GITHUB_REPOSITORY" --json isDraft,targetCommitish --jq '[.isDraft, .targetCommitish] | @tsv' 2>/dev/null)"; then
  if [[ "$draft" != $'true\t'"$SOURCE_SHA" ]]; then
    echo "::error::$TAG already has a release other than this commit's draft."
    exit 1
  fi
else
  gh release create "$TAG" --repo "$GITHUB_REPOSITORY" --draft --verify-tag --target "$SOURCE_SHA" \
    --title "$TAG" --notes-file release-plan/notes.md
fi

# Keep the same portable checksum list as the preview. All names are relative
# to the directory a user downloads the release into.
export LC_ALL=C
(
  cd release-assets
  sha256sum Flutter-*
  cd ../release-plan
  sha256sum Flutter-source.json
) > release-plan/SHA256SUMS.txt
bash scripts/upload-release-assets.sh "$TAG" 'release-assets/*' 'release-plan/Flutter-source.json' 'release-plan/SHA256SUMS.txt'

# A resumed draft can contain stale or incomplete uploads. Require an exact
# match, including the checksum list itself, before changing the stable channel.
draft_api="$(gh release view "$TAG" --repo "$GITHUB_REPOSITORY" --json apiUrl --jq .apiUrl)"
gh api "$draft_api" | jq -er --arg tag "$TAG" --arg sha "$SOURCE_SHA" '
  select(.draft and (.prerelease | not) and .tag_name == $tag and .target_commitish == $sha) |
  select(all(.assets[]; .state == "uploaded" and (.digest | startswith("sha256:")))) |
  .assets[] | .digest[7:] + "  " + .name
' | sort > release-plan/remote-checksums.txt
(cd release-plan && { cat SHA256SUMS.txt; sha256sum SHA256SUMS.txt; }) | sort | diff -u - release-plan/remote-checksums.txt
gh release edit "$TAG" --repo "$GITHUB_REPOSITORY" --draft=false --latest
