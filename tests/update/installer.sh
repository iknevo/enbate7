#!/bin/bash
# Checks site/install.sh with small stand-ins for the app: the finished app, the
# Nix flake, going from one to the other, and removing both.
#
# On Linux with Nix it uses that Nix. Anywhere else, such as on a Mac, it
# pretends to be Linux and to have Nix. Only a Mac with Apple silicon also checks
# installing the Mac app, in a folder of the test's own.
#
#   installer.sh [another install.sh to check]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
installer=$(realpath "${1:-$here/../../site/install.sh}")
work=$(mktemp -d)
work=$(realpath "$work")
sleeper=
locked=
disk=
clean() {
  [ -z "$sleeper" ] || kill "$sleeper" 2>/dev/null || true
  [ -z "$locked" ] || rm -rf "$locked"
  [ -z "$disk" ] || { umount "$work/disk"; hdiutil detach -quiet "$disk"; } || true
  chmod -R u+w "$work"
  rm -rf "$work"
}
trap clean EXIT
own_path=$PATH
mkdir "$work/tools" "$work/downloads" "$work/flake"

fail() {
  echo "FAILED: $*"
  cat "$work/output" || true
  ls -laR "$HOME/.local" || true
  exit 1
}
tool() { cat > "$work/tools/$1"; chmod +x "$work/tools/$1"; }

echo "== the Mac app has to be signed as an update does"
signed=$(sed -n "s/^requirement='\(.*\)'\$/\1/p" "$installer")
if [ "$signed" != "$(cat "$here/../../app/enbate7-update-requirement.txt")" ]; then
  echo "FAILED: install.sh asks for another signature than app/enbate7-update-requirement.txt: $signed"
  exit 1
fi

computer="$(uname -s) $(uname -m)"
if [ "$(uname -s)" != Linux ]; then
  tool uname <<< $'#!/bin/sh\nif [ "$1" = -m ]; then echo x86_64; else echo Linux; fi'
  tool getconf <<< $'#!/bin/sh\necho glibc 2.39'
fi
if ! command -v nix >/dev/null; then
  echo "Nix is not installed: using a stand-in"
  # Only what install.sh asks of it. Each version is one folder in the store.
  tool nix <<'NIX'
#!/bin/bash
set -eu
[ "$1 $3" = "--extra-experimental-features build" ] || { echo "unexpected: nix $*" >&2; exit 1; }
shift 3
print= profile=
while [ $# -gt 1 ]; do
  case "$1" in
    --refresh|--no-link) ;;
    --print-out-paths) print=1 ;;
    --profile) profile=$2; shift ;;
    *) echo "unexpected: $1" >&2; exit 1 ;;
  esac
  shift
done
case "$1" in
  path:*)
    flake=${1#path:}
    [ -e "$flake/flake.nix" ] || { echo "error: no flake" >&2; exit 1; }
    built="$STORE/$(cat "$flake/version")-enbate7"
    mkdir -p "$built"
    sh "$flake/build.sh" "$built" "$(cat "$flake/version")" ;;
  *) built=$1 ;;
esac
if [ -n "$profile" ]; then
  number=$(($(find "$(dirname "$profile")" -name 'profile-*-link' | wc -l) + 1))
  ln -s "$built" "$profile-$number-link"
  ln -sfn "profile-$number-link" "$profile"
fi
[ -z "$print" ] || echo "$built"
NIX
  export STORE="$work/store"
fi
export PATH="$work/tools:$own_path"

# The flake, laid out as flake.nix does.
cat > "$work/flake/build.sh" <<'BUILD'
mkdir -p "$1/bin" "$1/libexec/enbate7"
printf '#!/bin/sh\necho "enbate7 %s"\n' "$2" > "$1/libexec/enbate7/enbate7"
printf '#!/bin/sh\nexec "%s/libexec/enbate7/enbate7" "$@"\n' "$1" > "$1/bin/enbate7"
chmod +x "$1/bin/enbate7" "$1/libexec/enbate7/enbate7"
BUILD
cat > "$work/flake/flake.nix" <<'FLAKE'
{
  outputs = { self }: {
    packages = builtins.listToAttrs (map (system: {
      name = system;
      value.default = derivation {
        name = "enbate7";
        inherit system;
        builder = "/bin/sh";
        PATH = "/usr/bin:/bin";
        args = [ "-c" ''exec /bin/sh ${./build.sh} "$out" "$version"'' ];
        version = builtins.replaceStrings [ "\n" ] [ "" ] (builtins.readFile ./version);
      };
    }) [ "x86_64-linux" "aarch64-linux" ]);
  };
}
FLAKE
# The builder above uses the computer's own mkdir and chmod.
export NIX_CONFIG="sandbox = false"
cp -R "$work/flake" "$work/fork"
echo 1.0 > "$work/flake/version"
echo 7.0 > "$work/fork/version"
flake="path:$work/flake"

# The finished app.
mkdir -p "$work/app/enbate7"
printf '#!/bin/sh\necho "enbate7 download"\n' > "$work/app/enbate7/enbate7"
chmod +x "$work/app/enbate7/enbate7"
tar -czf "$work/downloads/enbate7-linux-x64.tar.gz" -C "$work/app" enbate7
# Writes the checksums of the files in the folder $1, as a release has them.
sums() {
  (cd "$1" && if command -v sha256sum >/dev/null; then sha256sum ./*.*; else shasum -a 256 ./*.*; fi |
    sed 's|\./||' > "$work/sums" && mv "$work/sums" SHA256SUMS)
}
sums "$work/downloads"

export ENBATE7_DOWNLOADS="file://$work/downloads"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME ENBATE7_INSTALL ENBATE7_FLAKE
# Not NixOS, whatever this computer is, until a test says so.
export ENBATE7_NIXOS_FILE="$work/NIXOS"
# Starts over as a person with nothing installed.
person() {
  echo "== $1"
  export HOME="$work/person-$((count += 1))"
  bin="$HOME/.local/bin" opt="$HOME/.local/opt" profile="$HOME/.local/state/enbate7/profile"
  entry="$HOME/.local/share/applications/io.github.iknevo.oolha.desktop"
  mkdir -p "$bin" "$HOME/.local/share/oolha"
  echo mine > "$HOME/.local/share/oolha/history"
}
count=0
install() { env "$@" sh "$installer" >"$work/output" 2>&1; }
remove() { sh "$installer" --uninstall >"$work/output" 2>&1; }
runs() { [ "$("$bin/enbate7")" = "enbate7 $1" ] || fail "the command is not $1"; }
gone() {
  for path in "$bin/enbate7" "$bin/oolha" "$opt/enbate7" "$opt/oolha" "$profile" "$entry"; do
    if [ -e "$path" ] || [ -L "$path" ]; then fail "$path was left behind"; fi
  done
  [ "$(cat "$HOME/.local/share/oolha/history")" = mine ] || fail "the history is gone"
}

person "having Nix is not a reason to use it"
install ENBATE7_FLAKE="path:$work/missing" || fail "it did not install"
runs download
[ ! -L "$profile" ] || fail "it used Nix"
remove || fail "it was not removed"
gone

person "Nix, from a copy called Oolha"
mkdir -p "$opt/oolha"
cp "$work/app/enbate7/enbate7" "$opt/oolha/oolha"
ln -s "$opt/oolha/oolha" "$bin/oolha"
install ENBATE7_INSTALL=nix ENBATE7_FLAKE="$flake" || fail "it did not install"
runs 1.0
[ "$("$bin/oolha")" = "enbate7 1.0" ] || fail "the oolha command is another version"
[ ! -e "$opt/oolha" ] || fail "the old copy is still there"
grep -qF "Exec=\"$bin/enbate7\"" "$entry" || fail "the menu entry starts something else"

echo "== a plain run updates it with Nix"
echo 2.0 > "$work/flake/version"
install ENBATE7_FLAKE="$flake" || fail "it did not update"
runs 2.0

echo "== another flake is used for an update too"
install ENBATE7_FLAKE="path:$work/fork" || fail "it did not update"
runs 7.0

echo "== a failed build changes nothing"
if install ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
runs 7.0

echo "== back to the finished app, which stays"
install ENBATE7_INSTALL=download || fail "it did not install"
runs download
[ "$("$bin/oolha")" = "enbate7 download" ] || fail "the oolha command is another version"
[ ! -L "$profile" ] || fail "the Nix profile is still there"
install || fail "it did not update"
runs download
remove || fail "it was not removed"
gone

person "removing what Nix installed"
install ENBATE7_INSTALL=nix ENBATE7_FLAKE="$flake" || fail "it did not install"
remove || fail "it was not removed"
gone
if remove; then fail "it removed nothing, and did not say so"; fi

person "NixOS uses Nix without being asked, over a finished app that can't start"
install || fail "it did not install"
runs download
touch "$ENBATE7_NIXOS_FILE"
install ENBATE7_FLAKE="$flake" || fail "it did not install"
[ -L "$profile" ] || fail "it did not use Nix"
[ ! -e "$opt/enbate7" ] || fail "the finished app is still there"
runs 2.0
if install ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
if grep -q "ENBATE7_INSTALL=download" "$work/output"; then fail "it suggests an app that can't start"; fi
install ENBATE7_INSTALL=download || fail "it did not install"
runs download
remove || fail "it was not removed"
gone
rm "$ENBATE7_NIXOS_FILE"

for way in download nix; do
  person "commands of the person's own stay: $way"
  echo mine > "$bin/enbate7"
  echo mine > "$bin/oolha"
  install ENBATE7_INSTALL=$way ENBATE7_FLAKE="$flake" || fail "it did not install"
  remove || fail "it was not removed"
  if [ "$(cat "$bin/enbate7" "$bin/oolha")" != $'mine\nmine' ]; then fail "they were changed"; fi
done

person "Nix builds the latest release, and nothing when there is none to find"
mkdir "$work/latest"
# Answers with the page in $PAGE, or fails as curl does when there is none.
printf '#!/bin/sh\n[ -n "$PAGE" ] || exit 22\nprintf %%s "$PAGE"\n' > "$work/latest/curl"
printf '#!/bin/sh\necho "nix $*" >&2\nexit 1\n' > "$work/latest/nix"
chmod +x "$work/latest/curl" "$work/latest/nix"
releases=https://github.com/iknevo/enbate7/releases
asked() { install PATH="$work/latest:$PATH" ENBATE7_INSTALL=nix "$@"; }
if asked PAGE="$releases/tag/v9.8.7"; then fail "it did not notice"; fi
grep -q "^nix .* github:iknevo/enbate7/v9\.8\.7$" "$work/output" || fail "it did not build the latest release"
for page in "" "$releases" "$releases/tag/v9.8.7?other"; do
  if asked PAGE="$page"; then fail "it did not notice"; fi
  grep -q "latest version could not be found" "$work/output" || fail "it did not say why"
  if grep -q "^nix " "$work/output"; then fail "it built something else"; fi
done
if asked PAGE="" ENBATE7_FLAKE=github:someone/else; then fail "it did not notice"; fi
grep -q "^nix .* github:someone/else$" "$work/output" || fail "it did not build the flake it was given"

# Puts a folder where nothing can run (noexec) in $locked: one Linux has, or on a
# Mac a disk of its own.
find_locked() {
  if [ "${computer% *}" = Darwin ]; then
    mkdir "$work/disk"
    hdiutil create -quiet -size 20m -fs HFS+ -volname enbate7-test "$work/disk.dmg"
    disk=$(hdiutil attach -nomount "$work/disk.dmg" 2>/dev/null | awk '/HFS/ { print $1 }')
    mount -t hfs -o noexec,nobrowse "$disk" "$work/disk"
  fi
  for place in "$work/disk" /run/lock /dev/shm; do
    locked=$(mktemp -d "$place/enbate7-test.XXXXXX" 2>/dev/null) || continue
    cp "$work/app/enbate7/enbate7" "$locked/program"
    if [ ! -x "$locked/program" ] && ! "$locked/program" 2>/dev/null; then return; fi
    rm -rf "$locked"
  done
  locked=
}
find_locked
if [ -n "$locked" ]; then
  person "a temporary folder that programs can't run from"
  install TMPDIR="$locked" || fail "it did not install"
  runs download
  # The same program, packed without being one.
  mkdir "$work/broken"
  cp -R "$work/app/enbate7" "$work/broken"
  chmod -x "$work/broken/enbate7/enbate7"
  tar -czf "$work/broken/enbate7-linux-x64.tar.gz" -C "$work/broken" enbate7
  sums "$work/broken"
  if install TMPDIR="$locked" ENBATE7_DOWNLOADS="file://$work/broken"; then fail "it did not notice"; fi
  grep -q "not what was expected" "$work/output" || fail "it stopped for another reason"
  runs download

  person "a home that programs can't run from"
  mkdir -p "$locked/home/.local/opt/enbate7"
  echo old > "$locked/home/.local/opt/enbate7/enbate7"
  if install HOME="$locked/home"; then fail "it did not notice"; fi
  grep -q "doesn't let programs run" "$work/output" || fail "it did not say why"
  [ "$(cat "$locked/home/.local/opt/enbate7/enbate7")" = old ] || fail "the old copy is gone"
  [ ! -e "$locked/home/.local/opt/enbate7.new" ] || fail "the new copy was left behind"
elif [ -n "${CI:-}" ]; then
  fail "no folder here stops programs from running, so that was not checked"
else
  echo "Not checked: a folder that programs can't run from, as there is none here"
fi

if [ "$computer" = "Darwin arm64" ]; then
  # A small app with Enbate7's identifier, signed by nobody: what anyone can make.
  forged="$work/mac/Enbate7.app/Contents"
  mkdir -p "$forged/MacOS" "$work/mac-downloads"
  cp /usr/bin/true "$forged/MacOS/enbate7"
  plutil -create xml1 "$forged/Info.plist"
  plutil -insert CFBundleIdentifier -string io.github.iknevo.oolha "$forged/Info.plist"
  plutil -insert CFBundleExecutable -string enbate7 "$forged/Info.plist"
  codesign --force --sign - "$work/mac/Enbate7.app" 2>/dev/null
  codesign --verify --deep --strict "$work/mac/Enbate7.app" || fail "the stand-in is not a whole app"
  ditto -c -k --keepParent "$work/mac/Enbate7.app" "$work/mac-downloads/Enbate7-macos-arm64.zip"
  sums "$work/mac-downloads"
  install_mac() {
    env PATH="$own_path" ENBATE7_DOWNLOADS="file://$work/mac-downloads" ENBATE7_NO_OPEN=1 \
      ENBATE7_FOLDER="$HOME/Applications" sh "$1" >"$work/output" 2>&1
  }

  person "a Mac app that someone else signed"
  mkdir -p "$HOME/Applications/Enbate7.app"
  echo old > "$HOME/Applications/Enbate7.app/old"
  if install_mac "$installer"; then fail "it did not notice"; fi
  grep -q "isn't the one Enbate7's maker signed" "$work/output" || fail "it stopped for another reason"
  [ -e "$HOME/Applications/Enbate7.app/old" ] || fail "the old app is gone"

  # Only Enbate7's certificate makes an app that install.sh takes, so this asks a
  # copy of it for the identifier alone. install.sh itself has no way to ask less.
  echo "== a Mac app with the signature it asks for"
  sed "/^requirement=/s/ and certificate leaf = .*/'/" "$installer" > "$work/any-signer.sh"
  install_mac "$work/any-signer.sh" || fail "it did not install"
  [ ! -e "$HOME/Applications/Enbate7.app/old" ] || fail "the old app is still there"
  cmp "$forged/MacOS/enbate7" "$HOME/Applications/Enbate7.app/Contents/MacOS/enbate7" || fail "it installed another app"
else
  echo "Not checked: installing the Mac app, which needs a Mac with Apple silicon"
fi

if [ -d /proc/self ]; then
  person "a failed build leaves the open app open"
  mkdir -p "$opt/enbate7"
  cp "$(command -v sleep)" "$opt/enbate7/enbate7"
  "$opt/enbate7/enbate7" 300 &
  sleeper=$!
  if install ENBATE7_INSTALL=nix ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
  kill -0 "$sleeper" || fail "it was closed"
  grep -q "could not build" "$work/output" || fail "it stopped for another reason"
fi
echo "All good"
