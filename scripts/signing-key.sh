#!/bin/sh
# Backs up the certificate that signs Enbate7 for the Mac, with its private key.
# enbate7-signing.sh made it, and it is only on the Mac that makes releases.
#
#   scripts/signing-key.sh backup <new file>   copies it there, with a passphrase
#   scripts/signing-key.sh restore <file>      puts a backup on a Mac without one
#
# Without the certificate, nobody can update from the Mac app any more: they
# would have to run the install command again, and allow the microphone and
# Accessibility again. Keep a backup off this Mac, and its passphrase elsewhere.
#
# A backup is the certificate's keychain and that keychain's password, encrypted.
# Exporting only the key would stop for a macOS dialog that asks for the
# password, which nobody knows by heart.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
. "$root/scripts/enbate7-signing.sh"

fail() {
  echo "$*" >&2
  exit 1
}

# Encrypts or decrypts standard input. openssl asks for the passphrase itself,
# so it never shows in the list of running programs.
cipher() { /usr/bin/openssl enc "$@" -aes-256-cbc -md sha256 -pbkdf2 -iter 600000; }

umask 077
work=$(mktemp -d "${TMPDIR:-/tmp}/enbate7-signing.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

case "${1:-}:$#" in
  backup:2)
    [ ! -e "$2" ] || fail "$2 already exists."
    [ -f "$enbate7_keychain" ] && [ -f "$enbate7_keychain_password" ] ||
      fail "This Mac doesn't have Enbate7's signing certificate."
    sha1=$(enbate7_signing_identity)
    [ -n "$sha1" ] || fail "The signing certificate could not be read."
    cp "$enbate7_keychain" "$work/keychain-db"
    cp "$enbate7_keychain_password" "$work/password"
    tar -cf "$work/backup.tar" -C "$work" keychain-db password
    echo "Choose a passphrase for the backup."
    cipher -e -salt -in "$work/backup.tar" -out "$work/backup" || fail "The backup was not made."
    cp "$work/backup" "$2"
    echo "Anyone with $2 and its passphrase can sign updates. Keep it off this Mac, then delete it here."
    ;;
  restore:2)
    if [ -e "$enbate7_keychain" ] || [ -e "$enbate7_keychain_password" ]; then
      fail "This Mac already has a signing certificate."
    fi
    [ -f "$2" ] || fail "$2 is not there."
    if ! cipher -d -in "$2" -out "$work/backup.tar" ||
      ! tar -xf "$work/backup.tar" -C "$work" keychain-db password 2>/dev/null; then
      fail "The passphrase is wrong, or $2 is not a backup."
    fi
    mkdir -p "$(dirname "$enbate7_keychain")" "$(dirname "$enbate7_keychain_password")"
    if ! cp "$work/keychain-db" "$enbate7_keychain" ||
      ! cp "$work/password" "$enbate7_keychain_password" ||
      ! sha1=$(enbate7_signing_identity) || [ -z "$sha1" ]; then
      rm -f "$enbate7_keychain" "$enbate7_keychain_password"
      fail "The certificate in $2 could not be put back."
    fi
    ;;
  *)
    sed -n '2,14p' "$0" >&2
    exit 1
    ;;
esac

# The same as app/enbate7-update-requirement.txt has, or installed copies would
# refuse what this certificate signs.
expected=$(sed -n 's/.*H"\([0-9a-f]*\)".*/\1/p' "$root/app/enbate7-update-requirement.txt" | tr a-f A-F)
if [ "$sha1" = "$expected" ]; then
  echo "It is the certificate installed copies of Enbate7 expect. Its SHA-1:"
else
  echo "Installed copies of Enbate7 expect another certificate, $expected. The SHA-1 of this one:"
fi
echo "$sha1"
