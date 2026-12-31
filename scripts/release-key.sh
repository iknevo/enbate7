#!/bin/sh
# Enbate7's own release key. Windows and Linux files carry no signature the
# system checks, so an installed Enbate7 only takes an update this key signed.
# The private half is in the login keychain of the Mac that makes releases;
# app/enbate7-release-key.txt, built into the app, is the public half.
#
#   scripts/release-key.sh create               makes the key, once
#   scripts/release-key.sh sign <version> <file> writes <file>.sig
#   scripts/release-key.sh check <version> <file> checks <file>.sig
#   scripts/release-key.sh public               prints the key's public half
#   scripts/release-key.sh backup <new file>    copies the private key there
#   scripts/release-key.sh restore <file>       puts a backup in the keychain
#
# Without the key, nobody can update from the app any more: they would have to
# run the install command again, for a version with a new key. Keep a backup
# off this Mac.
#
# ENBATE7_RELEASE_KEY, a private key file, is used instead of the keychain; the
# update check in CI signs its own releases with a throwaway one.
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
public="$root/app/enbate7-release-key.txt"
service=io.github.iknevo.oolha.release-key

fail() {
  echo "$*" >&2
  exit 1
}

# macOS's own openssl can't sign with Ed25519; Homebrew's can.
for openssl in /opt/homebrew/bin/openssl openssl; do
  if "$openssl" version 2>/dev/null | grep -Eq '^OpenSSL [3-9]'; then break; fi
  openssl=
done
[ -n "$openssl" ] || fail "This needs OpenSSL 3 or later: brew install openssl"

umask 077
work=$(mktemp -d "${TMPDIR:-/tmp}/enbate7-key.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

stored() { security find-generic-password -s "$service" >/dev/null 2>&1; }

# Puts the private key in $work/key.pem.
load() {
  if [ -n "${ENBATE7_RELEASE_KEY:-}" ]; then
    cp "$ENBATE7_RELEASE_KEY" "$work/key.pem"
  else
    security find-generic-password -s "$service" -w 2>/dev/null | "$openssl" base64 -d -A > "$work/key.pem"
  fi
  [ -s "$work/key.pem" ] || fail "This computer doesn't have Enbate7's release key."
}

# Keeps $work/key.pem in the keychain. Read from standard input, so the key
# never shows in the list of running programs.
store() {
  printf 'add-generic-password -a enbate7 -s %s -l "Enbate7 release key" -w %s\n' \
    "$service" "$("$openssl" base64 -A -in "$work/key.pem")" | security -i >/dev/null
  stored || fail "The keychain did not take the key."
}

# The public half, as 64 hexadecimal digits: the last 32 bytes of its DER form.
public_half() {
  "$openssl" pkey -in "$work/key.pem" -pubout -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n'
}

# What is signed: the version and the file's name too, so an old release or
# another system's file can't be passed off as this one.
message() {
  sha256=$("$openssl" dgst -sha256 -r "$2" | cut -d' ' -f1)
  printf 'io.github.iknevo.oolha.release.v1\n%s\n%s\n%s\n' "$1" "$(basename "$2")" "$sha256" > "$work/message"
}

case "${1:-}:$#" in
  create:1)
    ! stored || fail "This Mac already has Enbate7's release key."
    [ ! -e "$public" ] || fail "Enbate7 already has a release key, on another Mac. Restore its backup instead."
    "$openssl" genpkey -algorithm ed25519 -out "$work/key.pem"
    store
    # What the keychain gives back, so a key that can't be read is never used.
    load
    umask 022
    printf '%s\n' "$(public_half)" > "$public"
    echo "The public half is in app/enbate7-release-key.txt."
    ;;
  public:1)
    load
    public_half
    echo
    ;;
  sign:3)
    load
    message "$2" "$3"
    "$openssl" pkeyutl -sign -rawin -inkey "$work/key.pem" -in "$work/message" -out "$work/signature"
    umask 022
    cat "$work/signature" > "$3.sig"
    ;;
  check:3)
    # With the public half the app has, whatever the keychain holds.
    { printf '302a300506032b6570032100'; tr -d '\n' < "${ENBATE7_PUBLIC_KEY:-$public}"; } | xxd -r -p > "$work/public.der"
    message "$2" "$3"
    "$openssl" pkeyutl -verify -rawin -pubin -keyform DER -inkey "$work/public.der" \
      -in "$work/message" -sigfile "$3.sig" >/dev/null 2>&1 || fail "$3 is not signed with Enbate7's release key."
    ;;
  backup:2)
    [ ! -e "$2" ] || fail "$2 already exists."
    load
    cp "$work/key.pem" "$2"
    echo "Anyone with $2 can sign updates. Keep it off this Mac, then delete it here."
    ;;
  restore:2)
    ! stored || fail "This Mac already has Enbate7's release key."
    cp "$2" "$work/key.pem"
    [ "$(public_half)" = "$(cat "$public")" ] || fail "$2 is not Enbate7's release key."
    store
    ;;
  *)
    sed -n '2,19p' "$0" >&2
    exit 1
    ;;
esac
