//! Reads /etc/revive/revive.conf: simple `name = value` lines.

use std::fs;
use std::path::Path;

pub fn get(root: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(root.join("etc/revive/revive.conf")).ok()?;
    find(&text, key)
}

fn find(text: &str, key: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().to_owned())
        .rfind(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_values() {
        let t = "# server = no\nserver = http://x/?a=b\nai_key =\n";
        assert_eq!(super::find(t, "server").as_deref(), Some("http://x/?a=b"));
        assert_eq!(super::find(t, "ai_key"), None);
    }
}
