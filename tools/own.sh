# own.sh: read by the build scripts. On ReviveOS, /nix/store belongs to `pkg`, which deletes what it does not
# know. So Nix gets a store of its own, and `inside` runs a script with both of them at /nix/store.
export PATH=$HOME/.nix-profile/bin:$PATH
if [ -d /nix/revive ]; then own=$HOME/.cache/reviveos/store; mkdir -p "$own/nix/store"; export NIX_REMOTE="local?root=$own"; fi
inside() {
  [ -n "${own:-}" ] && [ -z "${INSIDE:-}" ] || return 0
  INSIDE=1 exec bwrap --dev-bind / / --overlay-src /nix/store --overlay-src "$own/nix/store" --ro-overlay /nix/store "$PWD/tools/${0##*/}" "$@"
}
