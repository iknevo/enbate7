#!/bin/bash
# Installs an old Enbate7 made for this check (Build Enbate7, "update_test"), and
# has it update itself: never to a release signed by someone else, back again
# from one that can't start, and to the one in dist/new. It does so by itself, as
# Restart to Update would, and by being quit and started again.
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
stopped() { ! running; }
# Whether version $1 is ready for the next start.
waits() {
  local update="$HOME/.local/opt/.Oolha-update-$1"
  [ -s "$update/ready" ] && [ -x "$update/new/enbate7/enbate7" ] && [ ! -e "$update/claimed" ]
}
# Starts it as at login. It doesn't restart into an update without being asked.
start() { ENBATE7_TEST_WAIT=1 "$enbate7" app --hidden >/dev/null 2>&1 & }
quit() {
  within 30 "$enbate7" quit >/dev/null || fail "it does not quit"
  within 40 stopped || fail "it is still open"
}
# Publishes a version $1 that can't start and writes how it was opened to $2.
broken() {
  rm -rf "$work/broken"
  mkdir -p "$work/broken/enbate7"
  cat > "$work/broken/enbate7/enbate7" <<BROKEN
#!/bin/sh
[ "\$1" != --version ] || { echo "enbate7 $1"; exit; }
echo "\$*" >> "$2"
exit 1
BROKEN
  chmod +x "$work/broken/enbate7/enbate7"
  tar -czf "$work/$file" -C "$work/broken" enbate7
  sh "$here/release.sh" publish "$1" "$work/$file"
}
install_old() { ENBATE7_DOWNLOADS="file://$work/downloads" sh "$here/../../site/install.sh"; }
clean() { ! compgen -G "$HOME/.local/opt/.Oolha-update-*" >/dev/null; }

echo "== install the old version"
mkdir "$work/downloads" "$work/unpacked"
cp "$old/$file" "$work/downloads/"
(cd "$work/downloads" && sha256sum "$file" > SHA256SUMS)
install_old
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

echo "== a waiting release that can't start"
quit
# Older than the release after it, which has to be newer than one that failed.
broken 0.0.2 "$work/waiting-opened"
start
within 90 waits 0.0.2 || fail "the update is not ready"
is "$first" || fail "it did not wait for the next start"
[ ! -e "$work/waiting-opened" ] || fail "the update was opened too early"
quit
start
within 60 test -s "$work/waiting-opened" || fail "the next start did not switch to the update"
within 30 is "$first" || fail "the first version did not come back"
# It is offered again, and no start tries it again.
within 90 waits 0.0.2 || fail "the update is not offered any more"
quit
start
sleep 15
is "$first" || fail "the first version did not start"
[ "$(cat "$work/waiting-opened")" = "app --hidden" ] || fail "it was opened as: $(cat "$work/waiting-opened")"
quit

echo "== a release that can't start"
"$enbate7" app >/dev/null 2>&1 &
within 30 "$enbate7" status >/dev/null || fail "the first version does not answer"
broken 9.9.7 "$work/broken-opened"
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

echo "== the new version, at the next start"
# Someone else's computer: this one has switched to it before.
rm -rf "$HOME/.local/share/oolha"
install_old
start
within 90 waits "$latest" || fail "the update is not ready"
is "$first" || fail "it did not wait for the next start"
quit
start
within 60 is "$latest" || fail "the next start did not switch to the new version"
within 60 clean || fail "the old version was left behind"
is "$latest" || fail "the new version did not stay open"
quit
start
within 30 is "$latest" || fail "the new version does not start again"
quit
sh "$here/../../site/install.sh" --uninstall
[ -z "$(ls -A "$HOME/.local/opt")" ] || fail "something was left behind"
echo "Updated from $first to $latest"
