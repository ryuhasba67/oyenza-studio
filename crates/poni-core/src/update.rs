//! GitHub Releases for the personal Windows fork. Build every URL locally.
use serde::Deserialize;

pub const REPO: &str = "https://github.com/ryuhasba67/oyenza-studio";
pub const API: &str = "https://api.github.com/repos/ryuhasba67/oyenza-studio/releases/latest";
pub const CHECK_EVERY_S: f64 = 6.0 * 3600.0;
const HEADLINE_MAX: usize = 90;

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub headline: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

impl Release {
    pub fn notes(&self) -> String {
        format!("{REPO}/releases/tag/v{}", self.version)
    }

    pub fn url(&self) -> String {
        format!("{REPO}/releases/download/v{}/{}", self.version, self.name)
    }

    pub fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() as u64 == self.size && crate::sha256::hex(&crate::sha256::sha256(bytes)) == self.sha256
    }

    pub fn portable(&self) -> bool {
        self.name.ends_with("-Portable.zip")
    }
}

fn version(s: &str) -> Result<[u16; 3], &'static str> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next().ok_or("missing version component")?;
        *n = part.parse().map_err(|_| "invalid version component")?;
        if n.to_string() != part {
            return Err("noncanonical version");
        }
    }
    if parts.next().is_some() {
        return Err("expected three version components");
    }
    Ok(numbers)
}

pub fn candidate(json: &[u8], running: &str, portable: bool) -> Result<Option<Release>, &'static str> {
    #[derive(Deserialize)]
    struct Published {
        tag_name: String,
        html_url: String,
        body: Option<String>,
        draft: bool,
        prerelease: bool,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: u64,
        digest: Option<String>,
        state: String,
    }
    let r: Published = serde_json::from_slice(json).map_err(|_| "invalid GitHub release")?;
    if r.draft || r.prerelease {
        return Ok(None);
    }
    if r.html_url != format!("{REPO}/releases/tag/{}", r.tag_name) {
        return Err("unexpected repository");
    }
    // R30 and earlier are historical builds, before the first versioned fork release.
    if r.tag_name.strip_prefix('R').is_some_and(|v| v.parse::<u8>().is_ok_and(|n| n <= 30)) {
        return Ok(None);
    }
    let v = r.tag_name.strip_prefix('v').ok_or("expected a vX.Y.Z release")?;
    if version(v)? <= version(running)? {
        return Ok(None);
    }
    let suffix = if portable { "Portable.zip" } else { "Setup.exe" };
    let name = format!("Oyenza-Studio-{v}-{suffix}");
    let asset = r
        .assets
        .into_iter()
        .find(|a| a.name == name && a.state == "uploaded")
        .ok_or("missing Windows package")?;
    if !(1..=64 * 1024 * 1024).contains(&asset.size) {
        return Err("invalid package size");
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("missing SHA-256")?;
    let line = r
        .body
        .as_deref()
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .find(|s| !s.is_empty() && !s.starts_with(['#', '!', '<']) && !s.contains("://") && !s.starts_with("SHA-256"))
        .unwrap_or_default()
        .trim_start_matches(['-', '*', ' ', '•'])
        .replace(['*', '`'], "");
    Ok(Some(Release {
        version: v.into(),
        headline: headline(&line, v),
        name,
        size: asset.size,
        sha256: digest.to_ascii_lowercase(),
    }))
}

/// The headline as the island shows it: one line, control characters out,
/// at most HEADLINE_MAX characters.
fn headline(text: &str, version: &str) -> String {
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let mut line = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        line = format!("Oyenza Studio {version}");
    }
    if line.chars().count() > HEADLINE_MAX {
        line = line.chars().take(HEADLINE_MAX - 1).collect::<String>().trim_end().to_string() + "…";
    }
    line
}
/// Standard base64 (with or without padding).
pub(crate) fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn fixture() -> Value {
        let hash = crate::sha256::hex(&crate::sha256::sha256(b"zip"));
        json!({
            "tag_name":"v0.2.40", "html_url":format!("{REPO}/releases/tag/v0.2.40"),
            "draft":false, "prerelease":false, "body":"# Update\n- **Tìm nhanh**",
            "assets":[
                {"name":"Oyenza-Studio-0.2.40-Portable.zip","size":3,"state":"uploaded","digest":format!("sha256:{hash}")},
                {"name":"Oyenza-Studio-0.2.40-Setup.exe","size":5,"state":"uploaded","digest":format!("sha256:{hash}")}
            ]
        })
    }

    #[test]
    fn same_channel_only_and_verified_bytes() {
        let data = fixture().to_string();
        let offer = |v, portable| candidate(data.as_bytes(), v, portable).unwrap();
        assert!(offer("0.2.40", false).is_none());
        assert!(offer("0.3.0", true).is_none());
        let zip = offer("0.2.9", true).unwrap();
        assert!(zip.portable());
        assert!(zip.matches(b"zip"));
        assert!(!zip.matches(b"bad") && !zip.matches(b"zip!"));
        assert_eq!(zip.headline, "Tìm nhanh");
        let setup = offer("0.2.34", false).unwrap();
        assert_eq!(
            setup.url(),
            format!("{REPO}/releases/download/v0.2.40/Oyenza-Studio-0.2.40-Setup.exe")
        );
        assert!(!setup.portable());
    }

    #[test]
    fn never_substitutes_the_other_package() {
        for portable in [true, false] {
            let mut r = fixture();
            r["assets"].as_array_mut().unwrap().remove(if portable { 0 } else { 1 });
            let body = r.to_string();
            assert_eq!(candidate(body.as_bytes(), "0.2.34", portable), Err("missing Windows package"));
            assert!(candidate(body.as_bytes(), "0.2.34", !portable).unwrap().is_some());
        }
    }

    #[test]
    fn ignores_old_tags_drafts_and_previews() {
        let mut r = fixture();
        for k in ["draft", "prerelease"] {
            r[k] = json!(true);
            assert_eq!(candidate(r.to_string().as_bytes(), "0.2.34", false), Ok(None));
            r[k] = json!(false);
        }
        assert_eq!(
            candidate(r.to_string().replace("v0.2.40", "R30").as_bytes(), "0.2.34", true),
            Ok(None)
        );
    }

    #[test]
    fn rejects_bad_metadata_without_switching_to_setup() {
        for (key, value) in [
            ("name", json!("../x.zip")),
            ("digest", Value::Null),
            ("size", json!(0)),
            ("size", json!(67108865)),
            ("state", json!("new")),
        ] {
            let mut r = fixture();
            r["assets"][0][key] = value;
            assert!(candidate(r.to_string().as_bytes(), "0.2.34", true).is_err());
        }
        let r = fixture().to_string();
        for bad in ["0.2.40", "v0.02.40", "v0.2.40.1", "v0.2.40-rc", "v0.2.65536", "v../../bad"] {
            assert!(candidate(r.replace("v0.2.40", bad).as_bytes(), "0.2.34", true).is_err());
        }
        assert!(candidate(r.replace(REPO, "https://example.com").as_bytes(), "0.2.34", true).is_err());
    }
    #[test]
    fn base64_still_reads_shared_data() {
        assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64("aGVsbG8").unwrap(), b"hello");
        assert_eq!(base64("aGVs bG8="), None);
    }
}
