#!/bin/sh
# Prepares a release: sets the version everywhere, commits and creates a signed
# tag. It pushes nothing; the last line says how. See docs/RELEASING.md.
# Usage: packaging/release.sh 0.2.0
set -eu
version=${1:?usage: packaging/release.sh VERSION}
cd "$(dirname "$0")/.."
echo "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo "$version is not a version like 1.2.3" >&2; exit 1; }
[ "$(git branch --show-current)" = main ] || { echo "switch to main first" >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "commit or stash your changes first" >&2; exit 1; }
! git rev-parse -q --verify "refs/tags/v$version" >/dev/null || { echo "v$version exists already" >&2; exit 1; }
grep -q "^## $version - " CHANGELOG.md || { echo "add a \"## $version - DATE\" section to CHANGELOG.md and commit it first" >&2; exit 1; }

metainfo=packaging/io.github.hrishi072.GravityLauncher.metainfo.xml
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" Cargo.toml
sed -i "s/^Version: .*/Version:        $version/" packaging/gravity-launcher.spec
if ! grep -q "<release version=\"$version\"" "$metainfo"; then
    sed -i "s|<releases>|<releases><release version=\"$version\" date=\"$(date +%F)\"/>|" "$metainfo"
fi
cargo update --workspace --quiet
packaging/check-version.sh "$version"
if [ -n "$(git status --porcelain)" ]; then
    git commit --quiet --all --message "chore(release): $version"
fi
git tag --sign "v$version" --message "Gravity Launcher $version"
echo "Ready. Publish with: git push --atomic origin main v$version"
