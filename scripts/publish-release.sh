#!/usr/bin/env bash
# Publishes the ZIP of the CI as the release of a tag. The job "release" runs it in the checkout of the
# tag, with the ZIP there. What kind of release it is, only the tag itself says, through check-tag.sh.
# From the environment: TAG, SHA256 of the ZIP, GITHUB_SHA, GITHUB_REPOSITORY, and GH_TOKEN for gh.
set -euo pipefail

fail() {
    echo "::error::$1" >&2
    exit 1
}

scripts="$(dirname "${BASH_SOURCE[0]}")"

checked="$("$scripts/check-tag.sh" "$TAG")"
version="$(sed -n 's/^version=//p' <<<"$checked")"
kind="$(sed -n 's/^kind=//p' <<<"$checked")"
[[ "$TAG" == "v$version" ]] || fail "The tag $TAG was not checked."
case "$kind" in
test) prerelease=--prerelease latest=--latest=false ;;
full) prerelease=--prerelease=false latest=--latest ;;
*) fail "Nobody knows what kind of release $TAG is." ;;
esac

# The whole name: a tag can be called "origin/main", too. An error is a no as well.
if [[ "$kind" == full ]] &&
    ! git merge-base --is-ancestor "$GITHUB_SHA" refs/remotes/origin/main; then
    fail "The commit of $TAG is not in the branch main. A full release is made only from there."
fi

# Drafts are in this list too.
releases="$(gh api --paginate "repos/$GITHUB_REPOSITORY/releases" --jq '.[].tag_name')"
if grep -Fxq -- "$TAG" <<<"$releases"; then
    fail "The release $TAG exists, maybe as a draft. Use the next number or delete the draft."
fi

check_commit() {
    local commit
    commit="$(gh api "repos/$GITHUB_REPOSITORY/commits/refs/tags/$TAG" --jq .sha)"
    [[ "$commit" == "$GITHUB_SHA" ]] || fail "The tag $TAG was moved to another commit."
}
check_commit

zip="mRemoteX-$version-windows-x64.zip"
mv mRemoteX-windows-x64.zip "$zip"
echo "$SHA256  $zip" >"$zip.sha256"
sha256sum -c "$zip.sha256" || fail "This is not the ZIP of the package job."

notes="$(cat "$scripts/release-notes/$kind.md")"
notes="${notes//"{repository}"/"$GITHUB_REPOSITORY"}"
notes="${notes//"{version}"/"$version"}"
notes="${notes//"{tag}"/"$TAG"}"
notes="${notes//"{zip}"/"$zip"}"
notes="${notes//"{sha256}"/"$SHA256"}"
notes="${notes//"{commit}"/"$GITHUB_SHA"}"
echo "$notes" >notes.md

left="The run stopped after it began a draft of $TAG. If the Releases page shows"
left="$left a draft, it is not public: delete it before the next try."
trap 'echo "::error::$left"' EXIT
gh release create "$TAG" "$zip" "$zip.sha256" \
    --repo "$GITHUB_REPOSITORY" --verify-tag --draft "$prerelease" --latest=false \
    --title "mRemoteX $version" --notes-file notes.md
# The upload takes time, so look at the tag again. GitHub cannot check the tag
# and publish in one step: a moment between these two commands remains.
check_commit
gh release edit "$TAG" --repo "$GITHUB_REPOSITORY" --tag "$TAG" --verify-tag \
    --draft=false "$prerelease" "$latest"
trap - EXIT
