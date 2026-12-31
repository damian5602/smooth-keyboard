//! Smooth vault read path, used only while opening the paste strip.
use std::io::{Error, ErrorKind, Result};

use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// In front of everything sealed. Whatever comes without it is read as it is.
const MARK: &[u8] = b"Smooth sealed 1\n";

/// An error if it was sealed by another user, or on another computer.
pub fn unseal(b: Vec<u8>) -> Result<Vec<u8>> {
    match b.strip_prefix(MARK) {
        Some(s) => crypt(s).ok_or(Error::from(ErrorKind::InvalidData)),
        None => Ok(b),
    }
}
fn crypt(b: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: b.len().try_into().ok()?, pbData: b.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

pub fn recent(demo: bool) -> Vec<String> {
    if demo {
        return vec!["Smooth".into(), "Bonjour".into(), "Hello".into()];
    }
    fn read() -> Option<Vec<String>> {
        use std::{fs, os::windows::fs::MetadataExt};
        let path = crate::bridge::profile(false).ok()?.join("stash.json");
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() || meta.file_attributes() & 0x400 != 0 || meta.len() > 32 << 20 {
            return None;
        }
        let data = unseal(fs::read(path).ok()?).ok()?;
        let stash: serde_json::Value = serde_json::from_slice(&data).ok()?;
        Some(texts(&stash))
    }
    read().unwrap_or_default()
}
fn texts(stash: &serde_json::Value) -> Vec<String> {
    stash["items"].as_array().into_iter().flatten().filter_map(|i| i["kind"]["Text"].as_str()).filter(|t| !t.trim().is_empty()).take(3).map(str::to_owned).collect()
}
#[test]
fn only_three_texts() {
    let data = serde_json::json!({"items":[{"kind":{"Code":{"code":"123"}}},{"kind":{"Text":" "}},{"kind":{"Text":"A"}},{"kind":{"Text":"B"}},{"kind":{"Text":"C"}},{"kind":{"Text":"D"}}]});
    assert_eq!(texts(&data), ["A", "B", "C"]);
}
