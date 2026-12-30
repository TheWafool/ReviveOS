#!/bin/bash
# tool.sh: builds only the static program, quickly, and offers it to test PCs as revive-test.
set -e; cd "$(dirname "$0")/.."; o=$HOME/.cache/reviveos/out; (cd revive; cargo fmt; cargo clippy --all-targets -q -- -D warnings)
m=$(jq -r '.tools[-1]' $o/base.json); CC_x86_64_unknown_linux_musl=$m/bin/musl-gcc CFLAGS_x86_64_unknown_linux_musl="-U_FORTIFY_SOURCE -D_FORTIFY_SOURCE=0" cargo build -q --release --target x86_64-unknown-linux-musl -p revive
cp target/x86_64-unknown-linux-musl/release/revive $o/revive-test
