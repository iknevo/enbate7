#!/bin/sh
# Reads RELEASE_NOTES.md, which says what changed in each version. A release is
# refused without its notes: they go on GitHub, where the app finds them.
#
#   scripts/release-notes.sh <version>   print that version's lines, as in 4.4.0
#   scripts/release-notes.sh check       say what is wrong in the whole file, and
#                                        whether Cargo.toml's version has notes
set -eu

usage() {
  sed -n '2,7p' "$0" >&2
  exit 1
}

[ "$#" = 1 ] || usage
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
notes="$root/RELEASE_NOTES.md"
[ -f "$notes" ] || { echo "RELEASE_NOTES.md is missing." >&2; exit 1; }

if [ "$1" != check ]; then
  printf '%s\n' "$1" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+' || usage
  lines=$(awk -v heading="## $1" '
    /^#/ { wanted = $0 == heading; next }
    wanted && /^- / { print }
  ' "$notes")
  [ -n "$lines" ] || {
    echo "RELEASE_NOTES.md has nothing under \"## $1\": say there what changed in $1." >&2
    exit 1
  }
  printf '%s\n' "$lines"
  exit 0
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
# Some awks count bytes, so each character beyond ASCII becomes one "x" first.
LC_ALL=C tr -d '\200-\277' < "$notes" | LC_ALL=C tr '\300-\377' '[x*]' | LC_ALL=C awk -v version="$version" '
  function problem(line, text) {
    print "RELEASE_NOTES.md:" line ": " text
    problems++
  }
  function end_section() {
    if (section && !bullets) problem(section, "nothing is listed under this heading")
  }
  # Whether version a is newer than b.
  function newer(a, b,   x, y, i) {
    split(a, x, "."); split(b, y, ".")
    for (i = 1; i <= 3; i++) if (x[i] + 0 != y[i] + 0) return x[i] + 0 > y[i] + 0
    return 0
  }
  NR == 1 {
    if (!/^# [^ ]/) problem(NR, "the first line should be a title, \"# \" and its words")
    else next
  }
  /^#/ {
    end_section()
    if (!section && !about) problem(NR, "a paragraph saying what this file is should come first")
    section = NR
    bullets = 0
    name = substr($0, 4)
    if ($0 == "## Next") {
      if (headings) problem(NR, "\"## Next\" should be the first heading, and there only once")
    } else if ($0 ~ /^## (0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$/) {
      if (name in seen) problem(NR, name " is already at line " seen[name])
      else {
        seen[name] = NR
        if (last != "" && newer(name, last)) problem(NR, name " is newer than " last ", so it should be above it")
        last = name
      }
    } else problem(NR, "a heading should be \"## \" and a version such as 4.4.0, or \"## Next\"")
    headings++
    next
  }
  /^$/ { next }
  !section { about = 1; next }
  !/^- / { problem(NR, "only lines starting with \"- \" belong under a version, each on one line"); next }
  {
    bullets++
    text = substr($0, 3)
    if (length($0) > 120) problem(NR, length($0) " characters, where 120 fit")
    if (text ~ /^ *$/) problem(NR, "says nothing")
    else if (text ~ /^ / || text ~ / $/ || text ~ /[\t\r]/) problem(NR, "has spaces at an end, or a tab or carriage return")
    if (text ~ /[`*_<>]|\[|\]|~~|:\/\// || text ~ /^ *([-+#]|[0-9]+[.)]) /) problem(NR, "should be plain text, with no Markdown or links")
  }
  END {
    end_section()
    if (!(version in seen)) problem(NR, "Cargo.toml says " version ", which has no \"## " version "\" here")
    if (problems) exit 1
    print "RELEASE_NOTES.md: no problems"
  }
'
