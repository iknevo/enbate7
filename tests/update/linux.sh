#!/bin/bash
# Installs an old Enbate7 made for this check (Build Enbate7, "update_test"), and
# has it update itself: never to a release signed by someone else, back again
# from one that can't start, and to the one in dist/new.
#
#   linux.sh <folder with the old release and its key> <folder with the new release>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
old=$(realpath "$1") new=$(realpath "$2")
file=enbate7-linux-x64.tar.gz
work=$(mktemp -d)
export ENBATE7_SERVED="$work/served" ENBATE7_RELEASE_KEY="$old/key.pem"
export HOME="$work/person"
unset XDG_DATA_HOME XDG_CONFIG_HOME
mkdir -p "$HOME" "$ENBATE7_SERVED"
folder="$HOME/.local/opt/enbate7"
enbate7="$HOME/.local/bin/enbate7"
logs="$HOME/.local/share/oolha/logs"

fail() {
  echo "FAILED: $*"
  ls -la "$HOME/.local/opt" "$folder" || true
  "$folder/enbate7" --version || true
  tail -n 80 "$logs"/*.log || true
  exit 1
}
# Waits up to $1 seconds for the rest to succeed.
within() {
  for _ in $(seq "$1"); do if "${@:2}"; then return 0; fi; sleep 1; done
  return 1
}
running() { for exe in /proc/[0-9]*/exe; do [ "$(readlink "$exe" 2>/dev/null)" != "$folder/enbate7" ] || return 0; done; return 1; }
version() { "$folder/enbate7" --version | awk '{ print $NF }'; }
is() { [ "$(version)" = "$1" ] && running; }
refused() { grep -qs "can't be trusted" "$logs"/*.log; }
clean() { ! compgen -G "$HOME/.local/opt/.Oolha-update-*" >/dev/null; }

echo "== install the old version"
mkdir "$work/downloads" "$work/unpacked"
cp "$old/$file" "$work/downloads/"
(cd "$work/downloads" && sha256sum "$file" > SHA256SUMS)
ENBATE7_DOWNLOADS="file://$work/downloads" sh "$here/../../site/install.sh"
first=$(version)
tar -xzf "$new/$file" -C "$work/unpacked"
latest=$("$work/unpacked/enbate7/enbate7" --version | awk '{ print $NF }')
echo "from $first to $latest"

sh "$here/release.sh" certificate
sudo cp "$ENBATE7_SERVED/server.crt" /usr/local/share/ca-certificates/enbate7-update-check.crt
sudo update-ca-certificates >/dev/null
(cd "$ENBATE7_SERVED" && exec python3 "$here/serve.py" >"$work/requests" 2>&1) &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT

echo "== a release someone else signed"
sh "$here/release.sh" key "$work/other.pem"
sh "$here/release.sh" publish 9.9.8 "$new/$file" "$work/other.pem"
"$enbate7" app >/dev/null 2>&1 &
within 60 refused || fail "nothing was refused"
is "$first" || fail "it is not the first version any more"
clean || fail "something of the refused release was unpacked"

echo "== a release that can't start"
mkdir -p "$work/broken/enbate7"
cat > "$work/broken/enbate7/enbate7" <<BROKEN
#!/bin/sh
[ "\$1" != --version ] || { echo "enbate7 9.9.7"; exit; }
echo opened >> "$work/broken-opened"
exit 1
BROKEN
chmod +x "$work/broken/enbate7/enbate7"
tar -czf "$work/$file" -C "$work/broken" enbate7
sh "$here/release.sh" publish 9.9.7 "$work/$file"
"$enbate7" check-for-updates
within 90 test -s "$work/broken-opened" || fail "the broken release was never opened"
# The first version checks again 10 seconds after it is back.
sh "$here/release.sh" publish "$latest" "$new/$file"
within 30 is "$first" || fail "the first version did not come back"

echo "== the new version"
within 120 is "$latest" || fail "it did not update"
within 60 clean || fail "the old version was left behind"
is "$latest" || fail "the new version did not stay open"
cmp "$work/unpacked/enbate7/LICENSE" "$folder/LICENSE" || fail "the licence is an old one"
[ "$("$enbate7" --version | awk '{ print $NF }')" = "$latest" ] || fail "the command is another version"
test -f "$HOME/.local/share/applications/io.github.iknevo.oolha.desktop" || fail "the menu entry is gone"
sh "$here/../../site/install.sh" --uninstall
[ -z "$(ls -A "$HOME/.local/opt")" ] || fail "something was left behind"
echo "Updated from $first to $latest"
