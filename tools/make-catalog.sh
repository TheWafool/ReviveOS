#!/bin/bash
# make-catalog.sh NIXPKGS_DIR OUT.jsonl
# Evaluates Nixpkgs and writes one line per package. Slow; runs capped so it cannot choke the PC.
set -eu
nixpkgs=$(realpath "$1"); out=$2; tmp=$out.tmp
expr=$(mktemp --suffix=.nix); trap 'rm -f "$expr"' EXIT
cat > "$expr" <<X
import $nixpkgs {
  system = "x86_64-linux";
  overlays = [ ];
  config = { allowUnfree = true; allowBroken = false; allowAliases = false; allowInsecurePredicate = _: false; };
}
X
run=(systemd-run --user --scope --quiet -p MemoryHigh=7G -p MemoryMax=8G -p CPUWeight=20 -p IOWeight=20 nice -n 10)
"${run[@]}" nix-eval-jobs --no-instantiate --workers "${WORKERS:-2}" --max-memory-size 2500 --meta "$expr" 2> "$out.log" \
  | jq -c 'select(.error == null) | (.meta.outputsToInstall // ["out"]) as $want
      | (.outputs // {}) as $o
      | {n: .attr, v: (.meta.version // (.name | capture("-(?<v>[0-9].*)$").v? // "")),
         d: (.meta.description // ""), m: .meta.mainProgram,
         p: [$want[] | $o[.] // empty],
         l: ([.meta.license] | flatten | any(.free? == false))}
      | select(.p | length > 0)' > "$tmp"
mv "$tmp" "$out"
wc -l "$out"
