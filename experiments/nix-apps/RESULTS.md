# Nixpkgs apps outside NixOS, 2026-12-29

Host: CachyOS, i5-7400, Intel HD 630 and AMD R7 200 (Oland). Nix 2.36.1, single user, no daemon. nixos-unstable `c4761e97a7a1`. Apps ran on an invisible KWin desktop with their own home (`offscreen.sh`).

| App | Result |
|---|---|
| OpenGL and Vulkan | Both GPUs work once `/run/opengl-driver` links to Nix's Mesa. Every graphics test failed without it. |
| glxgears | 60 FPS on the AMD card |
| Claude Code 2.1.358 | Prints its version |
| Steam 1.0.0.87 | Reaches the sign-in screen. Needs `/etc/zoneinfo` to exist. |
| Vinegar 1.9.4 | Installs Roblox Studio and reaches its login. The first start sat on "Loading Studio..." for over a minute; the second was at the login within 20 s. |

Not tested: signing in, playing a game, editing a place, sound, or a full system booted from Nixpkgs.
