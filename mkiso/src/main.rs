//! Developer tool: makes the catalog and the ISO. Runs on any Linux with the needed
//! packages already in /nix/store (see tools/build.sh).
//!
//! mkiso catalog BASE.json PACKAGES.jsonl NIXPKGS_URL DATE KEY.pem TOOL OUT_DIR
//! mkiso iso BASE.json CATALOG.zst TOOL OUT_DIR [PACKAGES_DIR...]   (one offline ISO for each, see tools/offline.py)

use anyhow::{Context, Result, bail, ensure};
use revive::boot::{self, Cpio, Sections};
use revive::catalog::{self, Base, Header, Index, Package, Page, Tool};
use revive::modules::{Modules, firmware_for, read_module};
use revive::{activate, sys};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a[..] {
        ["catalog", base, packages, url, date, key, tool, out] => {
            make_catalog(base, packages, url, date, key, tool, out)
        }
        ["iso", base, catalog, tool, out, ref packed @ ..] => {
            make_iso(base, catalog, tool, out, packed)
        }
        _ => bail!("see the top of mkiso/src/main.rs for how to call this"),
    }
}

/// Less compression, for test builds.
fn fast() -> bool {
    std::env::var_os("FAST").is_some()
}

fn json(path: &str) -> Result<Value> {
    serde_json::from_slice(&fs::read(path)?).with_context(|| format!("reading {path}"))
}

fn sha256(path: &Path) -> Result<String> {
    let out = sys::run("sha256sum", &[&path.to_string_lossy()])?;
    Ok(out.split_whitespace().next().unwrap_or_default().to_owned())
}

/// What the store shows, by package name. Made by `tools/store-data.py`.
fn pages(file: &Path) -> Result<HashMap<String, Page>> {
    fs::read_to_string(file)
        .with_context(|| format!("reading {}", file.display()))?
        .lines()
        .map(|l| {
            let v: serde_json::Value = serde_json::from_str(l)?;
            let name = v["n"].as_str().context("a page without a name")?.to_owned();
            Ok((name, serde_json::from_value(v)?))
        })
        .collect()
}

/// Apps that need a second package to work, for its background services.
const TOGETHER: [(&str, &str); 1] = [("evolution", "evolution-data-server")];

fn make_catalog(
    base: &str,
    packages: &str,
    url: &str,
    date: &str,
    key: &str,
    tool: &str,
    out: &str,
) -> Result<()> {
    let out = Path::new(out);
    fs::create_dir_all(out)?;
    let parts = json(base)?;
    let desktop = Package {
        name: revive::desktop::PACKAGE.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        about: "The ReviveOS desktop".to_owned(),
        program: None,
        paths: serde_json::from_value(parts["desktop"].clone())?,
        closed: false,
        page: None,
    };
    let devtools = Package {
        name: "revive-devtools".to_owned(),
        about: "Everything to change, build and test ReviveOS itself".to_owned(),
        paths: serde_json::from_value(parts["devtools"].clone())?,
        ..desktop.clone()
    };
    let choices = revive::desktop::CHOICES.map(|(name, _, about)| Package {
        name: name.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        about: about.to_owned(),
        program: None,
        paths: Vec::new(),
        closed: false,
        page: None,
    });
    let base: Base = serde_json::from_value(parts["base"].clone())?;
    let sum = sha256(Path::new(tool))?;
    let name = format!("revive-{}", &sum[..12]);
    fs::copy(tool, out.join(&name))?;
    let id = revive::version::now();
    let head = Header {
        id,
        date: date.to_owned(),
        nixpkgs: url.to_owned(),
        base,
        tool: Some(Tool {
            file: name,
            sha256: sum,
        }),
    };
    let mut pages = pages(&Path::new(packages).with_file_name("store.jsonl"))?;
    let mut lines = Vec::new();
    for line in fs::read_to_string(packages)?.lines() {
        let name = line.split('"').nth(3).unwrap_or_default();
        lines.push(match pages.remove(name) {
            // Written again only here: `look_up` needs the name to come first.
            Some(page) => {
                let mut p: Package = serde_json::from_str(line)?;
                p.page = Some(page);
                serde_json::to_string(&p)?
            }
            None => line.to_owned(),
        });
    }
    ensure!(lines.len() > 1, "the package list is empty");
    // The rest of the pages belong to apps that only Flathub has.
    for (name, page) in pages {
        ensure!(
            name.starts_with(revive::flat::MARK),
            "no package for the page of {name}"
        );
        let p = Package {
            name,
            version: page.version.clone(),
            about: page.short.clone(),
            program: None,
            paths: Vec::new(),
            closed: page.closed,
            page: Some(page),
        };
        lines.push(serde_json::to_string(&p)?);
    }
    for (app, other) in TOGETHER {
        let at = |name: &str| {
            let start = format!("{{\"n\":\"{name}\",");
            lines
                .iter()
                .position(|l| l.starts_with(&start))
                .with_context(|| format!("no {name}"))
        };
        let (i, j) = (at(app)?, at(other)?);
        let more: Package = serde_json::from_str(&lines[j])?;
        let mut p: Package = serde_json::from_str(&lines[i])?;
        p.paths.extend(more.paths);
        lines[i] = serde_json::to_string(&p)?;
    }
    for p in [&desktop, &devtools].into_iter().chain(&choices) {
        lines.push(serde_json::to_string(p)?);
    }
    lines.sort();
    let text = format!("{}\n{}\n", serde_json::to_string(&head)?, lines.join("\n"));
    let file = format!("{id}.zst");
    fs::write(
        out.join(&file),
        zstd::encode_all(text.as_bytes(), if fast() { 3 } else { 19 })?,
    )?;
    let index = Index {
        id,
        sha256: sha256(&out.join(&file))?,
        file: file.clone(),
    };
    let path = out.join("index.json");
    fs::write(&path, serde_json::to_vec(&index)?)?;
    let sig = out.join("index.json.raw");
    let (p, s) = (path.to_string_lossy(), sig.to_string_lossy());
    sys::run(
        "openssl",
        &[
            "pkeyutl", "-sign", "-inkey", key, "-rawin", "-in", &p, "-out", &s,
        ],
    )?;
    let text = sys::run("base64", &["-w0", &s])?;
    fs::remove_file(&sig)?;
    fs::write(out.join("index.json.sig"), &text)?;
    catalog::verify(&fs::read(&path)?, &text)
        .context("the signing key does not match revive/catalog-key.pub")?;
    println!("{}", out.join(file).display());
    Ok(())
}

/// Drivers for getting online, reaching disks and using a keyboard and screen.
fn in_rescue(path: &str) -> bool {
    const DIRS: [&str; 41] = [
        "drivers/ata/",
        "drivers/nvme/",
        "drivers/scsi/",
        "drivers/message/",
        "drivers/block/",
        "drivers/md/",
        "drivers/cdrom/",
        "drivers/mmc/",
        "drivers/memstick/",
        "drivers/ufs/",
        "drivers/usb/",
        "drivers/hid/",
        "drivers/input/keyboard/",
        "drivers/input/mouse/",
        "drivers/input/serio/",
        "drivers/net/ethernet/",
        "drivers/net/wireless/",
        "drivers/net/usb/",
        "drivers/net/phy/",
        "drivers/net/mdio/",
        "drivers/net/pcs/",
        "drivers/virtio/",
        "drivers/hv/",
        "drivers/xen/",
        "drivers/pci/",
        "drivers/thunderbolt/",
        "drivers/firmware/",
        "drivers/i2c/",
        "drivers/pinctrl/",
        "drivers/platform/x86/",
        "drivers/bcma/",
        "drivers/ssb/",
        "drivers/mfd/",
        "drivers/dca/",
        "drivers/ptp/",
        "drivers/pps/",
        "drivers/gpu/drm/virtio/",
        "net/wireless/",
        "net/mac80211/",
        "net/rfkill/",
        "fs/nls/",
    ];
    const NAMES: [&str; 33] = [
        "xts",
        "hfs",
        "hfsplus",
        "algif_skcipher",
        "btrfs",
        "vfat",
        "fat",
        "msdos",
        "ntfs3",
        "exfat",
        "ext4",
        "xfs",
        "f2fs",
        "isofs",
        "udf",
        "squashfs",
        "overlay",
        "fuse",
        "efivarfs",
        "loop",
        "virtio_net",
        "vmxnet3",
        "xen_netfront",
        "hv_netvsc",
        "af_packet",
        "ccm",
        "gcm",
        "cmac",
        "ctr",
        "ghash_generic",
        "aesni_intel",
        "arc4",
        "mii",
    ];
    // Data center and phone parts nobody repairs a home PC with.
    const NOT: [&str; 47] = [
        "ethernet/mellanox",
        "ethernet/netronome",
        "ethernet/qlogic",
        "ethernet/chelsio",
        "ethernet/cavium",
        "ethernet/huawei",
        "ethernet/hisilicon",
        "ethernet/pensando",
        "ethernet/amazon",
        "ethernet/fungible",
        "ethernet/marvell/prestera",
        "ethernet/marvell/octeon",
        "ethernet/intel/ice",
        "ethernet/intel/idpf",
        "ethernet/intel/i40e",
        "ethernet/intel/fm10k",
        "ethernet/intel/iavf",
        "ethernet/broadcom/bnxt",
        "ethernet/broadcom/bnx2x",
        "ethernet/emulex",
        "ethernet/brocade",
        "ethernet/cisco",
        "ethernet/sfc",
        "ethernet/meta",
        "ethernet/microsoft",
        "ethernet/google",
        "ethernet/ti",
        "ethernet/mscc",
        "ethernet/myricom",
        "ethernet/neterion",
        "ethernet/xilinx",
        "ethernet/altera",
        "ethernet/amd/pds_core",
        "wireless/virtual",
        "scsi/lpfc",
        "scsi/qla",
        "scsi/bfa",
        "scsi/be2iscsi",
        "scsi/bnx2",
        "scsi/cxgbi",
        "scsi/csiostor",
        "scsi/qed",
        "scsi/fnic",
        "scsi/snic",
        "scsi/elx",
        "usb/gadget",
        "drivers/usb/serial",
    ];
    let path = path.strip_prefix("kernel/").unwrap_or(path);
    let name = revive::modules::module_name(path);
    (DIRS.iter().any(|d| path.starts_with(d)) || NAMES.contains(&name.as_str()))
        && !NOT.iter().any(|n| path.contains(n))
}

fn run(program: &str, args: &[&str]) -> Result<()> {
    let ok = Command::new(program)
        .args(args)
        .stdout(std::process::Stdio::null())
        .status()?
        .success();
    ensure!(ok, "{program} failed");
    Ok(())
}

fn text(v: &Value) -> Result<&str> {
    v.as_str().context("base.json is incomplete")
}

fn make_iso(base: &str, catalog: &str, tool: &str, out: &str, packed: &[&str]) -> Result<()> {
    let all = json(base)?;
    let r = &all["rescue"];
    let out = Path::new(out);
    let work = out.join("work");
    revive::store::remove(&work)?;
    let root = work.join("root");
    fs::create_dir_all(&root)?;
    let packages: Vec<&str> = r["packages"]
        .as_array()
        .context("no packages")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let busybox = text(&r["busybox"])?;

    println!("Copying programs");
    let mut args = vec!["-qR"];
    args.extend(&packages);
    let closure = sys::run("nix-store", &args)?;
    fs::create_dir_all(root.join("nix/store"))?;
    let mut cp = vec!["-a", "--reflink=auto"];
    cp.extend(closure.lines());
    let store = root.join("nix/store").to_string_lossy().into_owned();
    cp.push(&store);
    run("cp", &cp)?;
    run("chmod", &["-R", "u+w", &store])?;
    slim(&root.join("nix/store"))?;
    let bin = root.join("bin");
    fs::create_dir_all(&bin)?;
    fs::copy(tool, bin.join("revive"))?;
    fs::copy(Path::new(busybox).join("bin/busybox"), bin.join("busybox"))?;
    for f in ["revive", "busybox"] {
        fs::set_permissions(bin.join(f), fs::Permissions::from_mode(0o755))?;
    }
    for n in ["pkg", "modprobe"] {
        symlink("revive", bin.join(n))?;
    }
    for p in &packages {
        for d in ["bin", "sbin"] {
            for e in fs::read_dir(Path::new(p).join(d))
                .into_iter()
                .flatten()
                .flatten()
            {
                let to = bin.join(e.file_name());
                if fs::symlink_metadata(&to).is_err() {
                    symlink(e.path(), to)?;
                }
            }
        }
    }
    for a in sys::run(&format!("{busybox}/bin/busybox"), &["--list"])?.lines() {
        if fs::symlink_metadata(bin.join(a)).is_err() {
            symlink("busybox", bin.join(a))?;
        }
    }
    folders_and_settings(&root)?;
    run(
        "cp",
        &[
            "-a",
            &format!("{}/share/zoneinfo", text(&r["tzdata"])?),
            &root.join("share/zoneinfo").to_string_lossy(),
        ],
    )?;
    run(
        "chmod",
        &["-R", "u+w", &root.join("share").to_string_lossy()],
    )?;
    for d in ["posix", "right"] {
        revive::store::remove(&root.join("share/zoneinfo").join(d))?;
    }
    run(
        "cp",
        &[
            "-r",
            &out.join("keymaps").to_string_lossy(),
            &root.join("share/keymaps").to_string_lossy(),
        ],
    )?;
    let efi = Path::new(text(&r["stub"])?).join("lib/systemd/boot/efi");
    fs::create_dir_all(root.join("revive"))?;
    fs::copy(catalog, root.join("revive/catalog.zst"))?;
    fs::copy(
        efi.join("systemd-bootx64.efi"),
        root.join("revive/systemd-bootx64.efi"),
    )?;
    let bios = out.join("bios");
    fs::create_dir_all(root.join("revive/bios"))?;
    for f in ["boot.img", "core.img"] {
        fs::copy(bios.join(f), root.join("revive/bios").join(f))?;
    }

    println!("Copying drivers and network firmware");
    let modules = Path::new(text(&r["modules"])?);
    let release = boot::release_of(modules)?;
    let dir = modules.join("lib/modules").join(&release);
    let m = Modules::open(&dir)?;
    let mut names = HashSet::new();
    for (n, _) in m.names().filter(|(_, f)| in_rescue(f)) {
        names.extend(m.with_needs(n));
    }
    let to = root.join("lib/modules").join(&release);
    let firmware = Path::new(text(&r["firmware"])?).join("lib/firmware");
    for n in &names {
        let from = m.path_of(n).context("a driver vanished")?;
        let data = read_module(&from)?;
        let rel = from
            .strip_prefix(&dir)?
            .to_string_lossy()
            .trim_end_matches(".xz")
            .to_owned();
        if rel.contains("/net/") {
            for f in firmware_for(n, &data) {
                activate::copy_firmware(&firmware, &f, &root.join("lib/firmware"))?;
            }
        }
        let dest = to.join(rel);
        fs::create_dir_all(dest.parent().context("no folder")?)?;
        fs::write(dest, data)?;
    }
    for (name, text) in boot::module_lists(&dir, &names)? {
        fs::write(to.join(name), text)?;
    }

    // Which Wi-Fi channels are allowed in which country.
    for f in ["regulatory.db", "regulatory.db.p7s"] {
        fs::copy(
            Path::new(text(&r["regdb"])?).join("lib/firmware").join(f),
            root.join("lib/firmware").join(f),
        )?;
    }

    println!("Compressing");
    let image = work.join("rescue.sqfs");
    let (from, to_image) = (root.to_string_lossy(), image.to_string_lossy());
    let mut args = vec![
        &*from,
        &*to_image,
        "-noappend",
        "-all-root",
        "-no-xattrs",
        "-quiet",
        "-no-progress",
        "-processors",
        "3",
    ];
    args.extend(if fast() {
        ["-comp", "zstd", "-Xcompression-level", "3"].as_slice()
    } else {
        &["-comp", "xz", "-Xbcj", "x86", "-b", "1M"]
    });
    run("mksquashfs", &args)?;
    let mut cpio = Cpio::default();
    for d in ["proc", "sys", "run", "sysroot", "ro", "rw"] {
        cpio.dir(d);
    }
    cpio.file("init", 0o755, &fs::read(tool)?);
    let mut first = HashSet::new();
    for n in ["loop", "squashfs", "overlay"] {
        first.extend(m.with_needs(n));
    }
    boot::add_modules(&mut cpio, &dir, &release, &first)?;
    cpio.file("rescue.sqfs", 0o644, &fs::read(&image)?);
    let version = env!("CARGO_PKG_VERSION");
    let uki = boot::unified(
        &fs::read(efi.join("linuxx64.efi.stub"))?,
        &Sections {
            // Sorts below the normal systems in the boot menu.
            os_release: &format!(
                "ID=revive-rescue\nIMAGE_ID=zz-revive-rescue\nIMAGE_VERSION={version}\nVERSION_ID={version}\nPRETTY_NAME=\"Revive (repair and install)\"\n"
            ),
            cmdline: "revive.rescue quiet loglevel=3 panic=30",
            release: &release,
            kernel: &fs::read(Path::new(text(&r["kernel"])?).join("bzImage"))?,
            initrd: &cpio.finish(),
        },
    )?;
    let boot_file = work.join("BOOTX64.EFI");
    fs::write(&boot_file, &uki)?;

    println!("Writing the ISO");
    let tree = work.join("iso");
    fs::create_dir_all(&tree)?;
    let fat = tree.join("efi.img");
    // FAT32 needs a certain minimum size, so small images are padded up to it.
    let size = (uki.len() as u64 + (4 << 20))
        .max(40 << 20)
        .next_multiple_of(1 << 20);
    fs::File::create(&fat)?.set_len(size)?;
    let f = fat.to_string_lossy().into_owned();
    run("mkfs.fat", &["-F", "32", "-s", "1", "-n", "REVIVE-ISO", &f])?;
    run("mmd", &["-i", &f, "::/EFI", "::/EFI/BOOT"])?;
    run(
        "mcopy",
        &[
            "-i",
            &f,
            &boot_file.to_string_lossy(),
            "::/EFI/BOOT/BOOTX64.EFI",
        ],
    )?;
    // For PCs without UEFI: GRUB, and where the kernel is in the boot file.
    fs::copy(bios.join("cd.img"), tree.join("cd.img"))?;
    fs::write(
        tree.join("revive-rescue.boot"),
        revive::bios::guide(boot::RESCUE, &uki)?,
    )?;
    fs::write(
        tree.join("README.txt"),
        format!(
            "ReviveOS {version}\n\nStart your PC from this drive to install ReviveOS or repair an installed one.\nIt needs a 64-bit PC.\n"
        ),
    )?;
    let iso = out.join(format!("reviveos-{version}-x86_64.iso"));
    write_iso(&iso, &tree, &bios, None)?;
    for dir in packed {
        let edition = fs::read_to_string(Path::new(dir).join("edition"))?;
        let iso = out.join(format!("reviveos-{version}-{edition}-offline-x86_64.iso"));
        write_iso(&iso, &tree, &bios, Some(dir))?;
    }
    Ok(())
}

fn write_iso(iso: &Path, tree: &Path, bios: &Path, packed: Option<&str>) -> Result<()> {
    let boot_sector = bios.join("boot_hybrid.img").to_string_lossy().into_owned();
    let mut from = vec![tree.to_string_lossy().into_owned()];
    from.extend(packed.map(|d| format!("/packages={d}")));
    let from: Vec<&str> = from.iter().map(String::as_str).collect();
    run(
        "xorriso",
        &[
            &[
                "-report_about",
                "WARNING",
                "-as",
                "mkisofs",
                "-V",
                "REVIVEOS",
                "-r",
                "-J",
                "-o",
                &iso.to_string_lossy(),
                // Old PCs, from a CD and from a USB drive.
                "-b",
                "cd.img",
                "-no-emul-boot",
                "-boot-load-size",
                "4",
                "-boot-info-table",
                "--grub2-boot-info",
                "--grub2-mbr",
                &boot_sector,
                // UEFI PCs, the same two ways.
                "-eltorito-alt-boot",
                "-e",
                "efi.img",
                "-no-emul-boot",
                "-efi-boot-part",
                "--efi-boot-image",
                "--protective-msdos-label",
                "-graft-points",
            ][..],
            &from,
        ]
        .concat(),
    )?;
    let sum = sha256(iso)?;
    let name = iso
        .file_name()
        .context("no name")?
        .to_string_lossy()
        .into_owned();
    fs::write(
        iso.with_file_name(format!("{name}.sha256")),
        format!("{sum}  {name}\n"),
    )?;
    println!(
        "{}  {}",
        iso.display(),
        revive::ui::size(fs::metadata(iso)?.len())
    );
    Ok(())
}

/// Removes manuals, translations and terminal types a rescue system never needs.
fn slim(store: &Path) -> Result<()> {
    const TERMS: [&str; 9] = [
        "linux",
        "xterm",
        "xterm-256color",
        "vt100",
        "vt102",
        "vt220",
        "screen",
        "tmux-256color",
        "dumb",
    ];
    for p in fs::read_dir(store)? {
        let p = p?.path();
        for d in [
            "man",
            "doc",
            "info",
            "locale",
            "i18n",
            "bash-completion",
            "zsh",
            "fish",
            "gtk-doc",
            "misc",
            "dhcpcd/hooks",
        ] {
            revive::store::remove(&p.join("share").join(d))?;
        }
        for d in ["include", "nix-support", "lib/pkgconfig", "lib/gconv"] {
            revive::store::remove(&p.join(d))?;
        }
        for dir in fs::read_dir(p.join("share/terminfo"))
            .into_iter()
            .flatten()
            .flatten()
        {
            for t in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
                if !TERMS.iter().any(|k| t.file_name() == *k) {
                    fs::remove_file(t.path())?;
                }
            }
        }
        for f in fs::read_dir(p.join("lib")).into_iter().flatten().flatten() {
            if f.file_name().to_string_lossy().ends_with(".a") {
                fs::remove_file(f.path())?;
            }
        }
    }
    Ok(())
}

fn folders_and_settings(root: &Path) -> Result<()> {
    for d in [
        "etc",
        "proc",
        "sys",
        "dev",
        "run",
        "tmp",
        "root",
        "mnt",
        "target",
        "share",
        "lib",
        "usr",
        "var/lib/dhcpcd",
        "var/db/dhcpcd",
        "var/log",
        "var/lib/revive",
    ] {
        fs::create_dir_all(root.join(d))?;
    }
    for (link, to) in [
        ("sbin", "bin"),
        ("usr/bin", "../bin"),
        ("usr/sbin", "../bin"),
        ("usr/share", "../share"),
        ("var/run", "../run"),
    ] {
        symlink(to, root.join(link))?;
    }
    let etc = root.join("etc");
    for (name, text) in [
        (
            "passwd",
            "root:x:0:0:root:/root:/bin/bash\ndhcpcd:x:300:300::/var/lib/dhcpcd:/bin/false\nnobody:x:65534:65534::/:/bin/false\n",
        ),
        (
            "group",
            "root:x:0:\ntty:x:5:\ndisk:x:6:\ndhcpcd:x:300:\nnobody:x:65534:\n",
        ),
        ("shadow", "root::1::::::\n"),
        ("hosts", "127.0.0.1 localhost\n::1 localhost\n"),
        (
            "nsswitch.conf",
            "passwd: files\ngroup: files\nshadow: files\nhosts: files dns\n",
        ),
        (
            "dhcpcd.conf",
            "hostname\nduid\noption domain_name_servers, domain_name, classless_static_routes, interface_mtu\noption host_name\nslaac private\ntimeout 20\n",
        ),
        ("shells", "/bin/sh\n/bin/bash\n"),
        (
            "profile",
            "export PATH=/bin HOME=/root TERM=\"${TERM:-linux}\" LANG=C.UTF-8 EDITOR=nano PAGER=less\nPS1='\\[\\e[1;36m\\]revive\\[\\e[0m\\] \\w # '\nalias ls='ls --color=auto' ll='ls -lh'\n",
        ),
    ] {
        fs::write(etc.join(name), text)?;
    }
    Ok(())
}
