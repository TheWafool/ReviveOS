#!/bin/bash
# snapshot.sh: builds the ISO from the last commit, in a copy of the project, so that open edits do not get into it.
set -e; cd "$(dirname "$0")/.."; w=$HOME/.cache/reviveos/snapshot
[ -d "$w" ] && git -C "$w" checkout -q --detach "$(git rev-parse HEAD)" || git worktree add -q --detach "$w" HEAD
cd "$w"; nice tools/build.sh "$HOME/.cache/reviveos/out"
