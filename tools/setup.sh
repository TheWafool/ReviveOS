#!/bin/bash
# setup.sh: gets everything the build needs besides programs. Safe to run again; it only does what is missing.
set -euo pipefail
cd "$(dirname "$0")/.."; . tools/own.sh
c=$HOME/.cache/reviveos; out=$c/out; key=${KEY:-$HOME/.config/reviveos/catalog-key.pem}; mkdir -p "$out"
say() { printf '\n%s\n' "$*"; }
need=(cargo rustup nix-instantiate jq openssl mkfs.fat mcopy zstd curl python3 cc); [ -z "${own:-}" ] || need+=(bwrap)
missing=(); for p in "${need[@]}"; do command -v "$p" > /dev/null || missing+=("$p"); done
[ ${#missing[@]} = 0 ] || { say "These programs are missing: ${missing[*]}. On ReviveOS: pkg install revive-devtools"; exit 1; }

say "Rust"
rustup show active-toolchain > /dev/null 2>&1 || rustup default stable
rustup target add x86_64-unknown-linux-musl

say "Nixpkgs"
url=$(cat tools/nixpkgs.url)
if [ "$(cat "$c/nixpkgs.from" 2>/dev/null)" = "$url" ] || { [ -d "$c/nixpkgs" ] && [ "$(cat "$out/nixpkgs.url" 2>/dev/null)" = "$url" ]; }; then echo "is there"
else
  rm -rf "$c/nixpkgs.new"; mkdir -p "$c/nixpkgs.new"
  curl -fL --retry 3 "$url" | tar -xJ --strip-components=1 -C "$c/nixpkgs.new"
  rm -rf "$c/nixpkgs"; mv "$c/nixpkgs.new" "$c/nixpkgs"; rm -f "$out/packages.jsonl"
fi
echo "$url" > "$c/nixpkgs.from"

say "Package list"
if [ -s "$out/packages.jsonl" ]; then echo "is there"
else
  # A ReviveOS made from the same Nixpkgs has the list already, with the store's pages in it.
  mine=$(ls -t /nix/revive/catalogs/*.zst 2>/dev/null | head -1 || true)
  if [ -n "$mine" ] && [ "$(zstd -dc "$mine" 2>/dev/null | head -1 | jq -r .nixpkgs)" = "$url" ]; then
    zstd -dc "$mine" | tail -n +2 | grep -v '^{"n":"revive-' > "$out/packages.jsonl.new"
    : > "$out/store.jsonl"; mv "$out/packages.jsonl.new" "$out/packages.jsonl"; echo "taken from this system"
  else
    echo "Reading all of Nixpkgs. This takes a while and up to 8 GB of memory."
    tools/make-catalog.sh "$c/nixpkgs" "$out/packages.jsonl"
    python3 tools/store-data.py "$out"
  fi
fi

say "Signing key"
if [ -f "$key" ]; then echo "is there"
else
  mkdir -p "$(dirname "$key")"; (umask 077; openssl genpkey -algorithm ed25519 -out "$key")
  openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | base64 > revive/catalog-key.pub
  echo "Made a new one: $key. Keep a copy, and never publish it."
  echo "revive/catalog-key.pub is now yours, so systems you build trust your catalogs and no others."
fi
say "Ready. Next: tools/build.sh"
