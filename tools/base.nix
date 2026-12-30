# The packages every ReviveOS system is made of. Prints store paths, no Nix knowledge needed later.
{ nixpkgs }:
let
  p = import nixpkgs { system = "x86_64-linux"; config = { }; overlays = [ ]; };
  path = x: builtins.unsafeDiscardStringContext "${x}";
  kernel = p.linuxKernel.kernels.linux_7_3;
  rescueKernel = p.linuxKernel.kernels.linux_6_18;
in
{
  base = {
    systemd = path p.systemd;
    kernel = path kernel;
    modules = path kernel.modules;
    firmware = path p.linux-firmware;
    glibc = path p.glibc;
    tzdata = path p.tzdata;
    cacert = path p.cacert;
    packages = map path ([
      # Order matters: the first package that has a file wins.
      p.shadow p.shadow.su p.sudo
      p.util-linux.bin p.util-linux.mount p.util-linux.login p.util-linux.swap
      p.bashInteractive p.coreutils p.findutils p.gnugrep p.gnused p.gawk p.diffutils
      p.gnutar p.gzip p.xz.bin p.bzip2.bin p.zstd.bin p.less p.nano p.which p.file
      p.procps p.iproute2 p.iputils p.kmod p.kbd p.ncurses
      p.btrfs-progs p.dosfstools p.efibootmgr p.pciutils p.usbutils
      p.dbus p.networkmanager p.wpa_supplicant p.linux-pam p.curl.bin p.man-db p.wireless-regdb
    ]);
  };
  # Installed as one package, "revive-desktop". Our own files are in revive/desktop.
  desktop = map path ([
    p.labwc p.xwayland p.quickshell p.greetd p.foot p.wl-clipboard p.grim p.slurp p.fuse3.bin
    p.wlopm p.wlr-randr p.libnotify p.glib.bin
    p.mesa p.intel-media-driver p.libva-utils
    p.pipewire p.wireplumber p.rtkit p.alsa-ucm-conf p.bluez
    p.polkit p.polkit.out p.upower p.udisks p.xdg-utils
    p.xdg-desktop-portal p.xdg-desktop-portal-wlr p.xdg-desktop-portal-gtk
    p.kdePackages.breeze-icons p.adwaita-icon-theme p.hicolor-icon-theme
    p.flatpak p.dconf p.gnome-keyring p.gcr_3 p.at-spi2-core
    p.fontconfig p.figtree p.atkinson-hyperlegible-mono
    p.noto-fonts p.noto-fonts-color-emoji p.noto-fonts-cjk-sans
  ]);
  # Installed as one package, "revive-devtools": every program the build and the tests use.
  # Only packages that cache.nixos.org has ready-made; see docs/develop.md.
  devtools = map path [
    p.git p.gh p.rustup p.rust-analyzer p.gcc p.nix p.nix-eval-jobs p.bubblewrap
    p.python3 p.nodejs p.jq p.ripgrep p.fd p.shellcheck.bin p.openssl.bin p.zstd.bin p.curl.bin
    p.dosfstools p.mtools p.gptfdisk p.xorriso p.squashfsTools
    p.qemu p.socat p.imagemagick p.ffmpeg.bin p.librsvg
  ];
  rescue = {
    kernel = path rescueKernel;
    modules = path rescueKernel.modules;
    firmware = path p.linux-firmware;
    regdb = path p.wireless-regdb;
    busybox = path p.pkgsStatic.busybox;
    tzdata = path p.tzdata;
    stub = path p.systemd;
    packages = map path [
      p.bashInteractive p.util-linux.bin p.util-linux.mount p.btrfs-progs p.dosfstools
      p.efibootmgr p.wpa_supplicant p.dhcpcd p.nano p.ncurses
    ];
  };
  tools = map path [ p.grub2 p.kbd p.xorriso p.squashfsTools p.musl.dev ];
  wifiTest = map path [ p.hostapd p.iw p.iproute2 ];
}
