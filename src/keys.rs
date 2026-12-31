use crate::touch_kb::KeyMap;
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const OURS: usize = 0x534d_4f4f;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target(HWND, HWND);
impl Target {
    pub fn current() -> Self {
        unsafe {
            let h = GetForegroundWindow();
            let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            let _ = GetGUIThreadInfo(0, &mut info);
            Self(h, info.hwndFocus)
        }
    }
    pub fn layout(self) -> KeyMap {
        unsafe {
            let thread = GetWindowThreadProcessId(self.0, None);
            KeyMap::for_language(match GetKeyboardLayout(thread).0 as usize & 1023 {
                12 => "fr",
                7 => "de",
                _ => "",
            })
        }
    }
    fn send(self, events: &[INPUT]) -> bool {
        if self.0.is_invalid() || Self::current() != self {
            return false;
        }
        unsafe { SendInput(events, size_of::<INPUT>() as i32) as usize == events.len() }
    }
    pub fn text(self, s: &str) -> bool {
        let mut buf = Vec::with_capacity(256);
        for c in s.chars() {
            if buf.len() >= 252 {
                if !self.send(&buf) {
                    return false;
                }
                buf.clear()
            }
            for u in c.encode_utf16(&mut [0; 2]) {
                buf.push(event(0, *u, KEYEVENTF_UNICODE));
                buf.push(event(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        buf.is_empty() || self.send(&buf)
    }
    pub fn key(self, vk: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        self.send(&chord(vk, ctrl, shift))
    }
}
fn event(vk: u16, unit: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: unit, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
}
fn chord(key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Vec<INPUT> {
    let mut seq = Vec::with_capacity(6);
    let modifiers = [ctrl.then_some(VK_CONTROL), shift.then_some(VK_SHIFT)];
    for m in modifiers.into_iter().flatten() {
        seq.push(event(m.0, 0, Default::default()))
    }
    let flags = if matches!(key, VK_LEFT | VK_RIGHT) { KEYEVENTF_EXTENDEDKEY } else { Default::default() };
    seq.push(event(key.0, 0, flags));
    seq.push(event(key.0, 0, flags | KEYEVENTF_KEYUP));
    for m in modifiers.into_iter().rev().flatten() {
        seq.push(event(m.0, 0, KEYEVENTF_KEYUP))
    }
    seq
}
#[test]
fn shortcuts_release_modifiers_in_reverse() {
    let events = chord(VK_RETURN, true, true);
    let list: Vec<_> = events
        .iter()
        .map(|e| unsafe {
            let k = e.Anonymous.ki;
            (k.wVk.0, k.dwFlags.contains(KEYEVENTF_KEYUP))
        })
        .collect();
    assert_eq!(list, [(17, false), (16, false), (13, false), (13, true), (16, true), (17, true)]);
}
