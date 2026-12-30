#!/bin/sh
# Stands in for Claude Code in dictate.sh: keeps what it was given in $OUT.
printf '%s\n' "$@" > "$OUT/claude-arguments.txt"
cat > "$OUT/claude-heard.txt"
echo "ENGLISH FROM CLAUDE"
