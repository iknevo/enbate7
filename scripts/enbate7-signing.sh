#!/bin/sh
# Sourced by build-app.sh and signing-key.sh. macOS ties microphone and
# Accessibility permissions to an app's signature, and an ad-hoc signature
# changes with every build. A self-signed certificate, made once per Mac, keeps
# the permissions across rebuilds. It lives in its own keychain, never in the
# login keychain.
#
# The one on the Mac that makes releases also signs those, and an installed
# Enbate7 only takes an update it signed (app/enbate7-update-requirement.txt).
# It can't be made again: keep a backup off that Mac (signing-key.sh). One made
# on any other Mac is only good for that Mac's own builds.
enbate7_keychain="$HOME/Library/Keychains/oolha-signing.keychain-db"
enbate7_keychain_password="$HOME/Library/Application Support/oolha-signing/password"

# Creates the certificate if this Mac has none.
enbate7_signing_setup() (
  set -eu
  [ -f "$enbate7_keychain" ] && [ -f "$enbate7_keychain_password" ] && exit 0
  umask 077
  work=$(mktemp -d "${TMPDIR:-/tmp}/enbate7-signing.XXXXXX")
  trap 'rm -rf "$work"' EXIT HUP INT TERM
  mkdir -p "$(dirname "$enbate7_keychain_password")"
  /usr/bin/openssl rand -hex 24 > "$enbate7_keychain_password"
  password=$(cat "$enbate7_keychain_password")
  cat > "$work/cert.conf" <<'CONF'
[req]
distinguished_name = name
x509_extensions = extensions
prompt = no
[name]
CN = Oolha Local Signing
[extensions]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
CONF
  /usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -config "$work/cert.conf" \
    -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
  /usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
    -out "$work/cert.p12" -passout "file:$enbate7_keychain_password"
  security create-keychain -p "$password" "$enbate7_keychain"
  security set-keychain-settings "$enbate7_keychain"
  security unlock-keychain -p "$password" "$enbate7_keychain"
  security import "$work/cert.p12" -k "$enbate7_keychain" -P "$password" -T /usr/bin/codesign >/dev/null
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$enbate7_keychain" >/dev/null
)

# Unlocks the keychain and prints the certificate's SHA-1, codesign's name for it.
enbate7_signing_identity() {
  security unlock-keychain -p "$(cat "$enbate7_keychain_password")" "$enbate7_keychain" || return 1
  security find-certificate -c "Oolha Local Signing" -Z "$enbate7_keychain" | awk '/SHA-1/ { print $NF; exit }'
}
