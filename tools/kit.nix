# What the repair kit stick carries besides ReviveOS. Prints store paths.
{ nixpkgs }:
let
  p = import nixpkgs {
    system = "x86_64-linux"; overlays = [ ];
    # Ventoy carries ready-made programs of others, which Nixpkgs marks because of that.
    config = { allowUnfreePredicate = x: builtins.elem (p.lib.getName x) [ "ventoy" "claude-code" ]; allowInsecurePredicate = x: p.lib.getName x == "ventoy"; };
  };
  path = x: builtins.unsafeDiscardStringContext "${x}";
in
{
  tools = map path [
    # File systems of other PCs, and getting files back
    p.ntfs3g p.e2fsprogs.bin p.xfsprogs.bin p.exfatprogs p.f2fs-tools p.cryptsetup.bin p.lvm2.bin p.apfs-fuse
    p.testdisk p.ddrescue p.smartmontools p.nvme-cli p.gptfdisk p.parted p.efibootmgr p.dosfstools
    # Windows
    p.chntpw p.hivex p.wimlib p.pev p.xxd p.attr p.perl
    # Everything else
    p.mc p.coreutils p.gnugrep p.gnused p.gawk p.findutils p.gnutar p.gzip p.xz.bin p.zstd.bin p.rsync p.curl.bin p.cacert p.git p.ripgrep
    p.pciutils p.usbutils p.dmidecode p.file p.less p.openssh p.procps p.util-linux.bin p.bashInteractive
  ];
  ventoy = path p.ventoy.src;
  glibc = path p.glibc;
  grub = path p.grub2;
  cacert = path p.cacert;
  memtest = path p.memtest86plus;
}
