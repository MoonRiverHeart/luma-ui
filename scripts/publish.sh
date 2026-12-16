#!/usr/bin/env bash
set -euo pipefail
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
(cd dist && sha256sum --check --strict SHA256SUMS)
repo="repos/$GITHUB_REPOSITORY"
if [[ "$GITHUB_REF_TYPE" == tag ]]; then
    [[ "$GITHUB_REF_NAME" == "$TAG" ]]
    [[ "$(gh api "$repo/commits/$TAG" --jq .sha)" == "$GITHUB_SHA" ]]
    args=(--verify-tag)
else
    [[ "$GITHUB_REF" == refs/heads/main ]]
    # Manual releases may create a new tag, never move an existing one.
    refs=$(gh api "$repo/git/matching-refs/tags/$TAG" --jq '.[].ref')
    if grep -Fxq "refs/tags/$TAG" <<< "$refs"; then
        echo "Tag $TAG already exists. Re-run its original workflow instead." >&2
        exit 1
    fi
    args=(--target "$GITHUB_SHA")
fi

notes="$RUNNER_TEMP/notes.md"
awk -v title="# Luma UI $TAG" '/^# / {show=($0 == title); next} show' CHANGELOG.md > "$notes"
test -s "$notes" || { echo "Missing release notes for $TAG" >&2; exit 1; }
gh release create "$TAG" "${args[@]}" --title "Luma UI $TAG" --notes-file "$notes" dist/*
gh api "$repo/releases/tags/$TAG" --jq 'select(.draft==false and .prerelease==false) |
    .assets[] | select(.state=="uploaded") | [.digest,.name] | @tsv' |
    sed -e 's/^sha256://' -e 's/\t/  /' | sort > "$RUNNER_TEMP/remote-sums"
(cd dist && sha256sum *) | sort | diff -u - "$RUNNER_TEMP/remote-sums"
[[ "$(gh api "$repo/commits/$TAG" --jq .sha)" == "$GITHUB_SHA" ]]
echo "[$TAG]($GITHUB_SERVER_URL/$GITHUB_REPOSITORY/releases/tag/$TAG)" >> "$GITHUB_STEP_SUMMARY"
