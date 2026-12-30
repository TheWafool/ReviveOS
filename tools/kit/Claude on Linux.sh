#!/bin/sh
# Starts Claude Code from this stick on a PC that runs Linux. Nothing stays on the PC.
# If a double click does nothing: open a terminal here and run  sh "Claude on Linux.sh"
cd "$(dirname "$0")" || exit
here=$PWD; cd "$HOME" || cd /
"$here/revive-kit/revive" kit ai
echo; printf 'Press Enter to close. '; read -r _
