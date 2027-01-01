use serde_json::Value;
use sha2::{Digest, Sha256};
use smooth_motion::{Motion, Speed, Style};
use std::os::windows::fs::MetadataExt;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};
pub fn profile(demo: bool) -> io::Result<PathBuf> {
    if let Some(home) = env::var_os("SMOOTH_HOME") {
        let p = PathBuf::from(home);
        if p.is_absolute() {
            return Ok(p);
        }
        return Err(io::Error::other("SMOOTH_HOME must be absolute"));
    }
    if demo {
        return Err(io::Error::other("Set SMOOTH_HOME to a test profile"));
    }
    let exe = env::current_exe()?;
    if exe.ends_with(r"addons\keyboard\bin\SmoothKeyboard.exe") {
        return Ok(exe.ancestors().nth(4).unwrap().to_owned());
    }
    Ok(PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?).join("Smooth"))
}

pub fn config(demo: bool) -> Value {
    profile(demo).ok().and_then(|home| fs::read_to_string(home.join("config.toml")).ok()).and_then(|text| toml::from_str::<Value>(&text).ok()).unwrap_or_default()
}

pub fn motion(config: &Value) -> Motion {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut system = 1i32;
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(std::ptr::addr_of_mut!(system).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default());
    }
    let look = &config["look"];
    let animated = match look["animations"].as_str() {
        Some("on") => true,
        Some("off") => false,
        _ => system != 0,
    };
    Motion {
        reduced: !animated,
        speed: match look["speed"].as_str() {
            Some("snappy") => Speed::Snappy,
            Some("relaxed") => Speed::Relaxed,
            _ => Speed::Normal,
        },
        style: if look["style"] == "calm" || look["saving"] == "always" { Style::Calm } else { Style::Springy },
    }
}

fn settings(home: &Path) -> Option<Value> {
    let file = home.join("addons.json");
    if file.metadata().ok()?.len() > 1024 * 1024 {
        return None;
    }
    let mut config: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    Some(config.get_mut("items")?.get_mut("keyboard").map(Value::take).unwrap_or_default())
}

// The same hidden, profile-specific window that Smooth uses for --quit.
fn shell(home: &Path) -> Option<windows::Win32::Foundation::HWND> {
    use windows::{
        core::{w, HSTRING},
        Win32::UI::WindowsAndMessaging::FindWindowW,
    };
    unsafe { FindWindowW(w!("SmoothShellHost"), &HSTRING::from(home.as_os_str())).ok() }
}

pub struct Listener {
    pub host: Option<windows::Win32::Foundation::HWND>,
    pub home: PathBuf,
    stop: PathBuf,
    _lock: fs::File,
    last_report: Option<(&'static str, std::time::Instant)>,
}
impl Drop for Listener {
    fn drop(&mut self) {
        if self.last_report.is_some() {
            let _ = self.write_status("offline", None);
        }
    }
}
impl Listener {
    pub fn start(demo: bool, stop_only: bool) -> io::Result<Option<Self>> {
        let home = profile(demo)?;
        let mut data = home.clone();
        for dir in ["addons", "keyboard", "data"] {
            data.push(dir);
            if fs::symlink_metadata(&data)?.file_attributes() & 0x400 != 0 {
                return Err(io::ErrorKind::InvalidInput.into());
            }
        }
        let stop = data.join("keyboard.stop");
        if stop_only {
            fs::File::create_new(stop)?;
            return Ok(None);
        }
        let lock = fs::File::options().create(true).truncate(false).write(true).open(data.join("keyboard.lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        if stop.exists() {
            fs::remove_file(&stop)?
        }
        let exe = env::current_exe()?;
        let expected = fs::read_to_string(exe.with_extension("exe.sha256"))?;
        if !expected.trim().eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(fs::read(exe)?))) {
            return Err(io::Error::other("Executable checksum mismatch"));
        }
        let manifest = data.parent().unwrap().join("manifest.toml");
        let bytes = fs::read(&manifest)?;
        let expected = fs::read_to_string(manifest.with_extension("toml.sha256"))?;
        if !expected.trim().eq_ignore_ascii_case(&format!("{:x}", Sha256::digest(&bytes)))
            || !toml::from_str::<Value>(&String::from_utf8_lossy(&bytes)).is_ok_and(|m| m["standalone"] == true && m["repository"] == "damian5602/smooth-keyboard")
        {
            return Err(io::Error::other("Invalid standalone manifest"));
        }
        Ok(Some(Self { host: shell(&home), home, stop, _lock: lock, last_report: None }))
    }
    pub fn report(&mut self, state: &'static str) {
        if self.last_report.is_some_and(|(previous, at)| previous == state && at.elapsed().as_secs() < 30) {
            return;
        }
        self.last_report = Some((state, std::time::Instant::now()));
        if self.write_status(state, Some(std::process::id())).is_err() {
            eprintln!("Could not publish listener status");
        }
    }
    fn write_status(&self, state: &str, pid: Option<u32>) -> io::Result<()> {
        use io::Write;
        let mut data = serde_json::json!({"state":state});
        if let Some(pid) = pid {
            data["pid"] = pid.into();
        }
        let bytes = serde_json::to_vec(&data)?;
        let path = self.stop.with_extension("status.json");
        let write = |file: &Path, content: &[u8]| -> io::Result<()> {
            let tmp = file.with_extension(format!("tmp-{}", std::process::id()));
            let mut out = fs::File::create_new(&tmp)?;
            let result = out.write_all(content);
            drop(out);
            if let Err(e) = result.and_then(|_| fs::rename(&tmp, file)) {
                let _ = fs::remove_file(tmp);
                return Err(e);
            }
            Ok(())
        };
        write(&path, &bytes)?;
        write(&path.with_extension("json.sha256"), format!("{:x}", Sha256::digest(&bytes)).as_bytes())
    }

    pub fn position(&self) -> Option<f32> {
        let path = self.stop.with_file_name("position");
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.file_attributes() & 0x400 != 0 || meta.len() > 96 {
            return None;
        }
        let data = fs::read_to_string(path).ok()?;
        let (value, hash) = data.split_once(' ')?;
        (hash == format!("{:x}", Sha256::digest(value))).then_some(())?;
        value.parse().ok().filter(|v| (0.0..=1.0).contains(v))
    }
    pub fn save_position(&self, position: Option<f32>) -> io::Result<()> {
        use io::Write;
        let path = self.stop.with_file_name("position");
        let Some(position) = position else { return fs::remove_file(path) };
        let value = position.to_string();
        let temp = path.with_extension("tmp");
        if temp.exists() {
            fs::remove_file(&temp)?;
        }
        let mut file = fs::File::create_new(&temp)?;
        write!(file, "{value} {:x}", Sha256::digest(&value))?;
        drop(file);
        fs::rename(temp, path)
    }
    pub fn poll(&mut self) -> Option<(bool, bool, bool, usize, bool)> {
        if self.stop.exists() {
            let _ = fs::remove_file(&self.stop);
            return None;
        }
        let current = shell(&self.home);
        if self.host.is_some() && self.host != current {
            return None;
        }
        self.host = current;
        if !self.home.join("addons/keyboard/manifest.toml").is_file() {
            return None;
        }
        let item = settings(&self.home).unwrap_or_default();
        let (panel, button) = appearance(&item["options"]);
        Some((item["enabled"] == true, panel, button, item["options"]["layout"].as_u64().unwrap_or_default() as usize, item["options"]["placement"] != 1))
    }
}

fn appearance(options: &Value) -> (bool, bool) {
    let panel = options["appearance"] == 1;
    let button = match options["button"].as_u64() {
        Some(1) => false,
        Some(2) => true,
        _ => panel,
    };
    (panel, button)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn live_motion_uses_smooth_tokens() {
        let cfg = json!({"look":{"animations":"on","style":"calm","speed":"relaxed"}});
        assert_eq!(motion(&cfg), Motion { speed: Speed::Relaxed, style: Style::Calm, reduced: false });
        assert!(motion(&json!({"look":{"animations":"off"}})).follow().is_none());
    }
    #[test]
    fn button_can_follow_panel_or_override_it() {
        assert_eq!(appearance(&json!({})), (false, false));
        assert_eq!(appearance(&json!({"appearance":1})), (true, true));
        assert_eq!(appearance(&json!({"appearance":1,"button":1})), (true, false));
        assert_eq!(appearance(&json!({"button":2})), (false, true));
    }
}
