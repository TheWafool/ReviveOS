//! Lists the files of the desktop, so they can travel inside the program.

use std::{env, fs, io, path::Path};

fn walk(dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let path = e?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root =
        Path::new(&env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?).join("desktop");
    println!("cargo::rerun-if-changed=desktop");
    let mut files = Vec::new();
    walk(&root, &mut files)?;
    files.sort();
    let mut text = String::from("&[\n");
    for f in &files {
        let name = f
            .trim_start_matches(&*root.to_string_lossy())
            .trim_start_matches('/');
        text += &format!("({name:?}, include_bytes!({f:?}).as_slice()),\n");
    }
    let out = env::var("OUT_DIR").map_err(io::Error::other)?;
    fs::write(Path::new(&out).join("desktop.rs"), text + "]")
}
