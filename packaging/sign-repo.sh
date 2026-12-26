#!/bin/sh
# Signs every RPM in DIR and turns DIR into a signed zypper repository.
# Usage: SIGNING_KEY="$(gpg --armor --export-secret-keys ...)" sign-repo.sh DIR
# Runs in the image from packaging/Containerfile, only for releases.
set -eu
dir=$1
root=$(cd "$(dirname "$0")/.." && pwd)
GNUPGHOME=$(mktemp -d)
rpmdb=$(mktemp -d)
export GNUPGHOME
trap 'gpgconf --kill gpg-agent; rm -r "$GNUPGHOME" "$rpmdb"' EXIT
printf '%s\n' "$SIGNING_KEY" | gpg --batch --quiet --import
unset SIGNING_KEY

# Users trust the key in site/. Signing with any other key would lock them out.
fingerprint() { gpg --with-colons "$@" | awk -F: '/^fpr/ { print $10; exit }'; }
key=$(fingerprint --list-secret-keys)
published=$(fingerprint --show-keys "$root/site/gravity-launcher.asc")
if [ "$key" != "$published" ]; then
    echo "the signing key $key is not the published key $published" >&2
    exit 1
fi

rpmsign --define "_gpg_name $key" --addsign "$dir"/*.rpm
rpm --dbpath "$rpmdb" --import "$root/site/gravity-launcher.asc"
rpm --dbpath "$rpmdb" --checksig "$dir"/*.rpm

createrepo_c --quiet "$dir"
gpg --batch --yes --armor --local-user "$key" --detach-sign "$dir/repodata/repomd.xml"
cp "$root/site/gravity-launcher.asc" "$dir/repodata/repomd.xml.key"
gpg --verify "$dir/repodata/repomd.xml.asc" "$dir/repodata/repomd.xml"
