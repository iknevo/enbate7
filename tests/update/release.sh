#!/bin/sh
# A stand-in for GitHub's releases, for the update check in CI
# (.github/workflows/installers.yml). In the folder $ENBATE7_SERVED:
#
#   release.sh key <new file>         makes another key
#   release.sh certificate            makes the certificate serve.py uses
#   release.sh publish <version> <file> [key]
#                                     makes <file> the latest release, signed
#                                     with [key], or $ENBATE7_RELEASE_KEY
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
address=https://127.0.0.1:8443
cd "$ENBATE7_SERVED"

case "$1" in
  certificate)
    MSYS2_ARG_CONV_EXCL='/CN' openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj "/CN=Enbate7 update check" \
      -addext "subjectAltName=IP:127.0.0.1" -keyout server.key -out server.crt 2>/dev/null
    ;;
  key) openssl genpkey -algorithm ed25519 -out "$2" ;;
  publish)
    # Windows hands over paths with backslashes.
    name=$(basename "$(printf %s "$3" | tr '\\' /)")
    mkdir -p "v$2"
    cp "$3" "v$2/$name"
    ENBATE7_RELEASE_KEY="${4:-$ENBATE7_RELEASE_KEY}" "$here/../../scripts/release-key.sh" sign "$2" "v$2/$name"
    asset() {
      printf '{"name":"%s","state":"uploaded","size":%s,"digest":"sha256:%s","browser_download_url":"%s"}' \
        "$1" "$(wc -c < "v$2/$1" | tr -d ' ')" "$(openssl dgst -sha256 -r "v$2/$1" | cut -d' ' -f1)" "$address/v$2/$1"
    }
    printf '{"tag_name":"v%s","assets":[%s,%s]}' "$2" "$(asset "$name" "$2")" "$(asset "$name.sig" "$2")" > latest.new
    mv latest.new latest.json
    echo "Published $2"
    ;;
esac
