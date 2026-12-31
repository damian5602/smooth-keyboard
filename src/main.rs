#![windows_subsystem = "windows"]
mod anchor;
mod bridge;
mod clips;
mod keys;
mod native;
mod touch_kb;
mod ui;
mod view;

use keys::Target;
use smooth_shapes::{rect, Rect};
use std::time::{Duration, Instant};
use touch_kb::{KeyAction as Key, KeyLayer, KeyMap, ShiftState};
use ui::Act;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const ISLAND: (f32, f32) = (54., 40.);
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum TouchKbDock {
    #[default]
    Full,
    Left,
    Right,
}
#[derive(Default)]
struct Keyboard {
    map: Option<KeyMap>,
    layer: KeyLayer,
    shift: ShiftState,
    ctrl: bool,
    flash: Option<(Key, Instant)>,
    accents: Option<&'static [char]>,
    show_clips: bool,
    trackpad: bool,
    dragging: bool,
    floating: bool,
    dock: TouchKbDock,
    pos: Option<(i32, i32)>,
}
#[derive(Default)]
struct State {
    touch_kb: Keyboard,
    clips: Vec<String>,
    auto: KeyMap,
    demo: bool,
}
impl State {
    fn hide_clips(&mut self) {
        self.touch_kb.show_clips = false;
        self.clips.clear()
    }
    fn reset(&mut self) {
        self.hide_clips();
        let kb = &mut self.touch_kb;
        kb.ctrl = false;
        kb.flash = None;
        kb.accents = None;
        kb.trackpad = false;
        kb.dragging = false;
    }
    fn tap(&mut self, act: Act, target: Target) -> bool {
        let kb = &mut self.touch_kb;
        let key = match act {
            Act::Tap(k) => k,
            Act::Accent(c) => Key::Char(c),
            Act::DismissAccents => {
                kb.accents = None;
                return true;
            }
            Act::Paste(i) => {
                let ok = self.demo || self.clips.get(i).is_some_and(|t| target.text(t));
                self.hide_clips();
                return ok;
            }
            Act::Clips => Key::Clips,
            Act::Drag => return true,
        };
        kb.flash = Some((key, Instant::now() + Duration::from_millis(115)));
        kb.accents = None;
        let ctrl = kb.ctrl;
        let upper = kb.shift.upper();
        match key {
            Key::Shift => kb.shift = kb.shift.tap(),
            Key::Layer(l) => kb.layer = l,
            Key::Globe => kb.map = Some(kb.map.unwrap_or(self.auto).next()),
            Key::Ctrl => kb.ctrl = !ctrl,
            Key::Clips => {
                if kb.show_clips {
                    self.hide_clips()
                } else {
                    self.clips = clips::recent(self.demo);
                    kb.show_clips = true;
                }
            }
            Key::Close => self.reset(),
            Key::Undo => return self.demo || target.key(VK_Z, true, false),
            Key::Char(c) => {
                kb.ctrl = false;
                kb.shift = kb.shift.after_char();
                let c = touch_kb::apply_case(c, upper);
                return self.demo || if ctrl && c.is_ascii_alphanumeric() { target.key(VIRTUAL_KEY(c.to_ascii_uppercase() as u16), true, false) } else { target.text(c.encode_utf8(&mut [0; 4])) };
            }
            Key::Backspace | Key::Space | Key::Enter => {
                kb.ctrl = false;
                let vk = match key {
                    Key::Backspace => VK_BACK,
                    Key::Space => VK_SPACE,
                    _ => {
                        kb.shift = kb.shift.after_char();
                        VK_RETURN
                    }
                };
                return self.demo || target.key(vk, ctrl, key == Key::Enter && upper);
            }
        }
        true
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let has = |s: &str| std::env::args().any(|a| a == s);
    let demo = has("--demo");
    if has("--stop") {
        bridge::Listener::start(demo, true)?;
        return Ok(());
    }
    native::run(demo, has("--listen"), &bridge::config(demo))
}
#[test]
fn one_shot_and_clipboard_cleanup() {
    let mut s = State { demo: true, ..Default::default() };
    let t = Target::current();
    for k in [Key::Shift, Key::Ctrl, Key::Char('z'), Key::Clips] {
        assert!(s.tap(Act::Tap(k), t));
    }
    assert_eq!(s.touch_kb.shift, ShiftState::Off);
    assert!(!s.touch_kb.ctrl);
    assert_eq!(s.clips.len(), 3);
    assert!(s.tap(Act::Paste(1), t));
    assert!(s.clips.is_empty());
    assert!(s.tap(Act::Tap(Key::Globe), t));
    assert_eq!(s.touch_kb.map, Some(KeyMap::Azerty));
}
