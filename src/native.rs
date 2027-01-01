use crate::{
    anchor,
    bridge::{self, Listener},
    keys::Target,
    rect,
    touch_kb::{self, KeyAction as Key, KeyMap},
    ui::{self, Act, Output},
    State, ISLAND,
};
use smooth_compose::{Backdrop, Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_motion::{Motion, Spring};
use smooth_shapes::color::Contrast;
use smooth_shapes::color::{rgb, Color, Palette};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};
use windows::Win32::{Graphics::Gdi::*, Storage::FileSystem::*, UI::Accessibility::*};
use windows::{
    core::{w, Interface, Result, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH},
        System::{
            LibraryLoader::GetModuleHandleW,
            WinRT::{Composition::ICompositorDesktopInterop, *},
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    UI::{
        Composition::Desktop::DesktopWindowTarget,
        ViewManagement::{UIColorType, UISettings},
    },
};

#[derive(Clone, PartialEq)]
struct Look {
    pal: Palette,
    round: f32,
    live: bool,
    font: String,
    scale: f32,
    edge: String,
    margin: f32,
    shadow: f32,
    motion: Motion,
}
impl Look {
    fn read(cfg: &serde_json::Value, smooth: bool) -> Self {
        let style = &cfg["look"];
        let system = UISettings::new().ok();
        let sys = |kind| system.as_ref().and_then(|s| s.GetColorValue(kind).ok());
        let dark = !smooth
            || match style["theme"].as_str() {
                Some("dark") => true,
                Some("light") => false,
                _ => sys(UIColorType::Background).is_none_or(|c| c.R < 128),
            };
        let accent = if smooth {
            use smooth_shapes::color::readable;
            match style["accent"].as_str().and_then(Color::parse) {
                Some(c) => Some(if dark { readable(c) } else { c }),
                None if style["accent"] == "windows" => sys(UIColorType::Accent).map(|c| readable(rgb(u32::from_be_bytes([0, c.R, c.G, c.B])))),
                None => (!HOST.get().is_invalid()).then(|| unsafe { GetPropW(HOST.get(), w!("SmoothAddonAccentV1")).0 as u32 }).filter(|v| *v != 0).map(rgb),
            }
        } else {
            None
        };
        let tint = if smooth { style["tint"].as_f64().unwrap_or(0.62).clamp(0.3, 0.95) as f32 } else { 0.62 };
        let mut pal = Palette::new(dark, accent.unwrap_or(rgb(0x7aa2f7)), tint);
        if smooth {
            match style["border"].as_str() {
                Some("off") => pal.rim = (Color::WHITE.alpha(0.), Color::WHITE.alpha(0.)),
                Some("clear") => {
                    let line = if dark { Color::WHITE.alpha(0.45) } else { Color::BLACK.alpha(0.30) };
                    pal.rim = (line, line.alpha(line.a * 0.6));
                }
                _ => (),
            }
        }
        if let Some(colors) = contrast() {
            pal = Palette::contrast(colors);
        }
        let round = if smooth { style["corners"].as_f64().unwrap_or(100.).clamp(0., 100.) as f32 / 100. } else { 1. };
        let font = if smooth { style["font"].as_str().unwrap_or("") } else { "" }.to_owned();
        let scale = anchor::scale(cfg["general"]["size"].as_f64().unwrap_or(100.));
        Self {
            pal,
            round,
            live: pal.edge.is_none() && (!smooth || style["glass"] != "solid"),
            font,
            scale,
            edge: cfg["bar"]["edge"].as_str().unwrap_or("bottom").into(),
            margin: {
                let d = cfg["bar"]["distance"].as_f64().unwrap_or(8.).clamp(0., 24.).round() as f32;
                if cfg["bar"]["backing"] == "always" {
                    d - ((d - 4.) / 2.).round()
                } else {
                    d
                }
            },
            shadow: style["shadows"].as_f64().unwrap_or(100.).clamp(0., 100.) as f32 / 100. * if dark { 1. } else { 0.55 },
            motion: bridge::motion(cfg),
        }
    }
}
pub fn contrast() -> Option<Contrast> {
    unsafe {
        let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
        SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), Default::default()).ok()?;
        // Kept as 0x00bbggrr.
        let c = |i| rgb(GetSysColor(i).swap_bytes() >> 8);
        h.dwFlags.contains(HCF_HIGHCONTRASTON).then(|| Contrast {
            window: c(COLOR_WINDOW),
            text: c(COLOR_WINDOWTEXT),
            highlight: c(COLOR_HIGHLIGHT),
            highlight_text: c(COLOR_HIGHLIGHTTEXT),
            link: c(COLOR_HOTLIGHT),
        })
    }
}
const DISMISS: u32 = WM_APP + 10;
const LOST: u32 = WM_APP + 12;

fn pointer(msg: u32, flags: u32) -> Option<u32> {
    if msg == WM_POINTERCAPTURECHANGED {
        return Some(LOST);
    }
    if flags & POINTER_MESSAGE_FLAG_PRIMARY == 0 {
        return None;
    }
    Some(if flags & POINTER_MESSAGE_FLAG_CANCELED != 0 {
        LOST
    } else {
        match msg {
            WM_POINTERDOWN => WM_LBUTTONDOWN,
            WM_POINTERUP => WM_LBUTTONUP,
            _ => WM_MOUSEMOVE,
        }
    })
}

#[test]
fn primary_contact_only_and_cancellation() {
    let primary = POINTER_MESSAGE_FLAG_PRIMARY;
    assert_eq!(pointer(WM_POINTERDOWN, primary), Some(WM_LBUTTONDOWN));
    assert_eq!(pointer(WM_POINTERUPDATE, primary), Some(WM_MOUSEMOVE));
    assert_eq!(pointer(WM_POINTERUP, primary), Some(WM_LBUTTONUP));
    assert_eq!(pointer(WM_POINTERDOWN, 0), None);
    assert_eq!(pointer(WM_POINTERUP, primary | POINTER_MESSAGE_FLAG_CANCELED), Some(LOST));
    assert_eq!(pointer(WM_POINTERCAPTURECHANGED, 0), Some(LOST));
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_POINTERCAPTURECHANGED {
        let _ = ReleaseCapture();
    }
    if matches!(msg, WM_CAPTURECHANGED | WM_CANCELMODE | WM_POINTERCAPTURECHANGED) {
        let _ = PostMessageW(Some(hwnd), LOST, WPARAM(0), LPARAM(0));
    }
    if msg == WM_POINTERACTIVATE {
        return LRESULT(PA_NOACTIVATE as isize);
    }
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg == WM_CLOSE {
        let _ = PostMessageW(Some(hwnd), DISMISS, WPARAM(0), LPARAM(0));
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
struct Surface {
    hwnd: HWND,
    display: HWND,
    origin: POINT,
    glass: Glass,
    layer: Layer,
    _target: DesktopWindowTarget,
    live: bool,
    scale: f32,
    bounds: RECT,
    compact: bool,
    shown: bool,
}
impl Surface {
    unsafe fn new(gfx: &Rc<Gfx>, compact: bool) -> Result<Self> {
        let class = w!("SmoothKeyboardAddon");
        let hi = GetModuleHandleW(None)?;
        let name = if compact { w!("Smooth Keyboard Island") } else { w!("Smooth Keyboard") };
        let style = WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        // As in Smooth, only the island itself takes input. The shadow and lift extend past it.
        let display = if compact {
            let h = CreateWindowExW(style | WS_EX_LAYERED | WS_EX_TRANSPARENT, class, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
            SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA)?;
            SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)))?;
            h
        } else {
            hwnd
        };
        let live = DwmSetWindowAttribute(display, DWMWA_USE_HOSTBACKDROPBRUSH, &1i32 as *const _ as _, 4).is_ok();
        let glass = Glass::new(gfx, (1., 1.))?;
        let layer = gfx.layer()?;
        glass.content.Children()?.InsertAtTop(&layer.visual)?;
        let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(display, false)?;
        target.SetRoot(&glass.root)?;
        glass.show()?;
        Ok(Self { hwnd, display, origin: POINT::default(), glass, layer, _target: target, live, scale: 1., bounds: RECT::default(), compact, shown: false })
    }
    fn layout(&mut self, gfx: &Rc<Gfx>, look: &Look, r: RECT, scale: f32) -> Result<()> {
        self.scale = scale;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let back = if self.live && look.live { Backdrop::Live } else { Backdrop::Solid };
        let shadow = if self.compact { look.shadow } else { 0. };
        let style = GlassStyle::new(gfx, back, scale, (shadow, look.round), anchor::inward(&look.edge, -1.))?;
        if self.compact {
            let mut screen = anchor::monitor().rcMonitor;
            // Keep space for a second row and Smooth's shadow outside the hit target.
            let depth = ((look.margin + 320. + 3. + ISLAND.1 * 2. + 8. + 40.) * scale).ceil() as i32;
            match look.edge.as_str() {
                "left" => screen.right = screen.left + depth,
                "right" => screen.left = screen.right - depth,
                "top" => screen.bottom = screen.top + depth,
                _ => screen.top = screen.bottom - depth,
            }
            self.origin = POINT { x: screen.left, y: screen.top };
            let (sw, sh) = (screen.right - screen.left, screen.bottom - screen.top);
            unsafe {
                SetWindowPos(self.display, Some(HWND_TOPMOST), screen.left, screen.top, sw, sh, SWP_NOACTIVATE)?;
            }
            self.glass.resize_overlay(sw as f32, sh as f32)?;
            self.glass.pin(&self.glass.content, w as f32, h as f32)?;
        } else {
            self.glass.resize_overlay(w as f32, h as f32)?;
        }
        self.glass.style(&style, &look.pal)?;
        self.place(r, look, None)
    }
    fn place(&mut self, r: RECT, look: &Look, spring: Option<Spring>) -> Result<()> {
        self.bounds = r;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (x, y, radius) = if self.compact { ((r.left - self.origin.x) as f32, (r.top - self.origin.y) as f32, 20.) } else { (0., 0., 24.) };
        self.glass.move_to(Shape { rect: rect(x, y, w as f32, h as f32), radius: radius * self.scale * look.round }, spring)?;
        unsafe {
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), r.left, r.top, w, h, SWP_NOACTIVATE)?;
        }
        Ok(())
    }
    fn hover(&self, look: &Look, over: bool) -> Result<()> {
        let lift = if over && !look.motion.reduced { (3. * self.scale).round() } else { 0. };
        self.glass.lift(anchor::inward(&look.edge, lift), look.motion.follow())
    }
    fn show(&mut self, on: bool) {
        if on != self.shown {
            unsafe {
                if self.compact {
                    let _ = ShowWindow(self.display, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
                let _ = ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
            self.shown = on;
        }
    }
    fn paint(&self, st: &State, pal: Palette) -> Result<Output> {
        let mut out = Output::default();
        let (w, h) = ((self.bounds.right - self.bounds.left) as f32 / self.scale, (self.bounds.bottom - self.bounds.top) as f32 / self.scale);
        self.layer.paint(w, h, self.scale, |p| out = st.draw(p, pal, self.compact))?;
        Ok(out)
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if self.compact {
                let _ = DestroyWindow(self.display);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn capture(gfx: &Rc<Gfx>, st: &State, pal: Palette, compact: bool, path: std::ffi::OsString) -> Result<()> {
    let (w, h) = if compact { ISLAND } else { crate::view::size(st, ui::Ctx { w: 1920., h: 1080. }) };
    let (w, h) = ((w * 2.) as u32, (h * 2.) as u32);
    let bytes = gfx.offscreen(w, h, 2., |p| {
        p.fill(p.area(), if compact { 20. } else { 24. }, pal.solid);
        st.draw(p, pal, compact);
    })?;
    let mut image = tiny_skia::Pixmap::new(w, h).unwrap();
    image.data_mut().copy_from_slice(&bytes);
    for px in image.data_mut().as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    image.save_png(path).map_err(|_| windows::core::Error::from(E_FAIL))
}
fn save_position(listener: Option<&Listener>, position: Option<f32>) {
    if listener.is_some_and(|watch| watch.save_position(position).is_err()) {
        unsafe {
            MessageBoxW(None, &HSTRING::from("Could not save the island position."), w!("Smooth Keyboard"), MB_ICONWARNING);
        }
    }
}

pub fn run(demo: bool, listen: bool, cfg: &serde_json::Value) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut listener = if listen { Listener::start(demo, false)? } else { None };
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _queue =
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let gfx = Gfx::new()?;
        let mut look = Look::read(cfg, std::env::args().any(|a| a == "--smooth"));
        let has = |s: &str| std::env::args().any(|a| a == s);
        let mut st = State { demo, ..Default::default() };
        if demo {
            st.touch_kb.map = Some(if has("--fr") {
                KeyMap::Azerty
            } else if has("--de") {
                KeyMap::Qwertz
            } else {
                KeyMap::Qwerty
            });
            st.touch_kb.floating = has("--floating");
            if has("--accents") {
                st.touch_kb.accents = touch_kb::accents_for('a');
            }
            if has("--numbers") {
                st.touch_kb.layer = touch_kb::KeyLayer::Numbers;
            }
        }
        let mut button_look = look.clone();
        if demo && !listen {
            if let Some(path) = std::env::var_os("SMOOTH_KEYBOARD_SCREENSHOT") {
                capture(&gfx, &st, look.pal, std::env::args().any(|a| a == "--compact"), path)?;
                return Ok(());
            }
        }
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: GetModuleHandleW(None)?.into(),
            lpszClassName: w!("SmoothKeyboardAddon"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        });
        let mut icon = Surface::new(&gfx, true)?;
        let mut panel = Surface::new(&gfx, false)?;
        let mut enabled = !listen;
        let mut open = !listen;
        let mut dirty = true;
        let mut output = Output::default();
        let mut refresh = true;
        let mut layout = None;
        let mut lift = 0;
        let mut docked = None;
        let mut status = None;
        let mut embedded = false;
        let changes = listener.as_ref().map(|l| Changes::new(l)).transpose()?;
        let mut grab = None;
        let mut moved = None;
        let mut position = listener.as_ref().and_then(Listener::position);
        let mut bar_events = anchor::BarEvents::default();
        let mut over = false;
        let mut follow = false;
        let mut relayout = true;
        let mut monitor = anchor::monitor();
        let mut pressed: Option<Press> = None;
        let mut m = MSG::default();
        loop {
            let opening = open && !panel.shown;
            if refresh || follow || relayout {
                if refresh {
                    refresh = false;
                    if let Some(watch) = &mut listener {
                        let Some((on, smooth, button, choice, attach)) = watch.poll() else { break };
                        HOST.set(watch.host.unwrap_or_default());
                        let requested = watch.host.filter(|h| on && attach && !GetPropW(*h, w!("SmoothAddonStatusV1")).is_invalid());
                        if requested != status {
                            status_button(&mut status, requested, icon.hwnd)?;
                            embedded = false;
                            dirty = true;
                        }
                        if !on {
                            dock(&mut docked, None, panel.hwnd)?;
                            st.reset();
                            pressed = None;
                            open = false;
                            if grab.take().is_some() || GetCapture() == panel.hwnd {
                                let _ = ReleaseCapture();
                            }
                            moved = None;
                            over = false;
                        }
                        let cfg = bridge::config(demo);
                        let next = Look::read(&cfg, smooth);
                        let compact = if smooth == button { next.clone() } else { Look::read(&cfg, button) };
                        relayout |= look != next || enabled != on || button_look != compact;
                        button_look = compact;
                        look = next;

                        enabled = on;
                        if layout != Some(choice) {
                            st.touch_kb.map = match choice {
                                1 => Some(KeyMap::Qwerty),
                                2 => Some(KeyMap::Azerty),
                                3 => Some(KeyMap::Qwertz),
                                _ => None,
                            };
                            layout = Some(choice);
                            dirty = true;
                        }
                        dirty |= ui::language(cfg["general"]["language"].as_str().filter(|s| !s.is_empty() && *s != "auto").unwrap_or(&locale()));
                    }
                }
                follow = false;
                if enabled && grab.is_none() {
                    let current = anchor::monitor();
                    relayout |= monitor.rcMonitor != current.rcMonitor || monitor.rcWork != current.rcWork;
                    monitor = current;
                    let host = listener.as_ref().and_then(|l| l.host).filter(|h| !GetPropW(*h, w!("SmoothAddonDockV1")).is_invalid());
                    let screen = monitor.rcMonitor;
                    let scale = look.scale.min((screen.right - screen.left) as f32 / 540.).min((screen.bottom - screen.top) as f32 / 390.);
                    let (r, inset) = anchor::panel(&st, screen, &look.edge, look.margin, scale, open && host.is_some());
                    let seat = bar_events.seat(look.scale, &look.edge, look.margin, position, inset);
                    let size = |b: RECT| (b.right - b.left, b.bottom - b.top);
                    relayout |= size(panel.bounds) != size(r) || panel.scale != scale;
                    let notify = lift != inset || panel.bounds != r;
                    lift = inset;
                    if relayout {
                        relayout = false;
                        gfx.shared.set_family(&look.font);
                        icon.layout(&gfx, &button_look, seat, look.scale)?;
                        icon.hover(&button_look, over)?;
                        panel.layout(&gfx, &look, r, scale)?;
                        dirty = true;
                    } else {
                        if icon.bounds != seat {
                            icon.place(seat, &button_look, look.motion.retreat())?;
                        }
                        if panel.bounds != r {
                            panel.place(r, &look, None)?;
                        }
                    }
                    if notify || docked != host.filter(|_| lift > 0) {
                        if lift > 0 {
                            panel.show(true);
                        }
                        dock(&mut docked, host.filter(|_| lift > 0), panel.hwnd)?;
                    }
                }
            }
            if open && st.touch_kb.map.is_none() {
                let current = Target::current().layout();
                dirty |= current != st.auto;
                st.auto = current;
            }
            let now = Instant::now();
            if st.touch_kb.flash.is_some_and(|(_, until)| now >= until) {
                st.touch_kb.flash = None;
                dirty = true
            }
            if let Some(press) = &mut pressed {
                if press.hold.is_some_and(|time| time <= now) {
                    press.hold = None;
                    press.consumed = true;
                    match press.act {
                        Act::Tap(Key::Backspace) => {
                            if st.tap(press.act, press.target) {
                                press.hold = Some(now + Duration::from_millis(55))
                            }
                        }
                        Act::Tap(Key::Char(c)) => {
                            st.hide_clips();
                            st.touch_kb.accents = touch_kb::accents_for(c);
                        }
                        _ => (),
                    }
                    dirty = true;
                }
            }
            if enabled && dirty && listen {
                icon.paint(&st, button_look.pal)?;
            }
            if open && dirty {
                output = panel.paint(&st, look.pal)?;
            }
            if listen && enabled && !embedded && !icon.shown {
                icon.glass.pop_in(icon.glass.target().rect.center_point(), look.motion.popover())?;
            }
            icon.show(enabled && listen && !embedded);
            if open && (opening || !panel.shown) {
                panel.show(true);
                let from = if listen && !embedded {
                    let (x, y) = icon.glass.target().rect.center_point();
                    (x + (icon.origin.x - panel.bounds.left) as f32, y + (icon.origin.y - panel.bounds.top) as f32)
                } else {
                    panel.glass.target().rect.center_point()
                };
                panel.glass.pop_in(from, look.motion.popover())?;
            } else if !open {
                panel.show(false);
            }
            dirty = false;
            let until = pressed.as_ref().and_then(|p| p.hold).into_iter().chain(st.touch_kb.flash.map(|(_, t)| t)).min();
            let delay = until.map_or(if open { 300 } else { u32::MAX }, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1);
            // A closed keyboard normally sleeps until an event. Wake to confirm that the UI loop still responds.
            let delay = if let Some(watch) = &mut listener {
                watch.report(if !enabled {
                    "offline"
                } else if watch.host.is_some() {
                    "connected"
                } else {
                    "connecting"
                });
                delay.min(30_000)
            } else {
                delay
            };
            let handles = changes.as_ref().map(|c| std::slice::from_ref(&c.0));
            match MsgWaitForMultipleObjectsEx(handles, delay, QS_ALLINPUT, MWMO_INPUTAVAILABLE) {
                WAIT_TIMEOUT => continue,
                WAIT_FAILED => return Err(windows::core::Error::from_thread().into()),
                WAIT_OBJECT_0 if changes.is_some() => {
                    FindNextChangeNotification(changes.as_ref().unwrap().0)?;
                    refresh = true;
                    continue;
                }
                _ => (),
            }
            if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                continue;
            }
            if m.message == WM_QUIT {
                break;
            }
            if m.message == CHANGED && m.hwnd.is_invalid() {
                refresh = true;
                continue;
            }
            if m.message == anchor::BAR_MOVED && m.hwnd.is_invalid() {
                follow = true;
                continue;
            }
            if m.hwnd != icon.hwnd && m.hwnd != panel.hwnd {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
                continue;
            }
            let compact = m.hwnd == icon.hwnd;
            let (mut px, mut py) = (m.lParam.0 as i16 as i32, (m.lParam.0 >> 16) as i16 as i32);
            // Handle primary contact directly so a long press cannot turn into a right-click.
            if matches!(m.message, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERCAPTURECHANGED) {
                let Some(event) = pointer(m.message, (m.wParam.0 >> 16) as u32) else { continue };
                if event == LOST {
                    let _ = ReleaseCapture();
                } else {
                    let mut point = POINT { x: px, y: py };
                    if !ScreenToClient(m.hwnd, &mut point).as_bool() {
                        continue;
                    }
                    (px, py) = (point.x, point.y);
                }
                m.message = event;
            }
            let (x, y) = (px as f32 / panel.scale, py as f32 / panel.scale);
            let hit = output.spots.iter().rev().find(|(r, _)| r.contains(x, y)).map(|(_, a)| *a);
            match m.message {
                WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_THEMECHANGED => {
                    refresh = true;
                    relayout = true;
                }
                msg if msg == WM_APP + 5 && compact && status.is_some_and(|host| host.0 as usize == m.wParam.0) => match m.lParam.0 {
                    0 | 1 => {
                        embedded = m.lParam.0 == 1;
                        dirty = true;
                        follow = true;
                    }
                    2 if enabled && embedded => {
                        open = !open;
                        dirty = true;
                        follow = true;
                    }
                    _ => (),
                },
                DISMISS if compact || !listen => break,
                DISMISS => open = false,
                WM_RBUTTONUP if compact && grab.is_none() && position.is_some() => {
                    position = None;
                    save_position(listener.as_ref(), None);
                    follow = true;
                }
                WM_LBUTTONDOWN if compact => {
                    grab = Some((px, py));
                    moved = None;
                    let _ = SetCapture(icon.hwnd);
                    icon.glass.press(!look.motion.reduced, look.motion.feedback())?;
                }
                WM_MOUSEMOVE if compact => {
                    if !over {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: icon.hwnd, dwHoverTime: 0 };
                        over = TrackMouseEvent(&mut t).is_ok();
                        icon.hover(&look, over)?;
                    }
                    if let Some((a, b)) = grab {
                        let (dx, dy) = (px - a, py - b);
                        if moved.is_some() || dx.abs() >= GetSystemMetrics(SM_CXDRAG) || dy.abs() >= GetSystemMetrics(SM_CYDRAG) {
                            open = false;
                            let (r, pos) = anchor::slide(icon.bounds, anchor::monitor().rcMonitor, &look.edge, dx, dy);
                            moved = Some(pos);
                            icon.glass.press(false, None)?;
                            icon.place(r, &button_look, None)?;
                            icon.hover(&look, false)?;
                        }
                    }
                }
                0x02A3 if compact => {
                    // WM_MOUSELEAVE
                    over = false;
                    icon.hover(&look, false)?;
                }
                WM_LBUTTONUP if compact && grab.take().is_some() => {
                    let _ = ReleaseCapture();
                    icon.glass.press(false, look.motion.bounce())?;
                    if let Some(pos) = moved.take() {
                        icon.hover(&look, over)?;
                        position = Some(pos);
                        save_position(listener.as_ref(), position);
                        follow = true;
                    } else {
                        open = !open;
                        follow = true;
                        dirty = true;
                    }
                }
                LOST if compact && grab.is_some() && GetCapture() != icon.hwnd => {
                    grab = None;
                    moved = None;
                    icon.glass.press(false, look.motion.bounce())?;
                    follow = true;
                }

                WM_LBUTTONDOWN if !compact && open => {
                    if let Some(act) = hit {
                        let _ = SetCapture(panel.hwnd);
                        let hold = matches!(act, Act::Tap(Key::Backspace)) || matches!(act,Act::Tap(Key::Char(c)) if touch_kb::accents_for(c).is_some());
                        pressed = Some(Press { act, target: Target::current(), origin: panel.bounds, x: px, y: py, consumed: false, hold: hold.then(|| Instant::now() + Duration::from_millis(350)) });
                    }
                }
                WM_MOUSEMOVE if !compact && open => {
                    if let Some(p) = &mut pressed {
                        let scale = panel.scale;
                        let dx = (px - p.x) as f32 / scale;
                        match p.act {
                            Act::Drag => {
                                let mouse = (panel.bounds.left + px, panel.bounds.top + py);
                                let screen = monitor.rcMonitor;
                                let kb = &mut st.touch_kb;
                                let top = look.edge == "top";
                                let dy = (mouse.1 - p.origin.top - p.y) as f32 / scale * (if top { -1. } else { 1. });
                                kb.dragging = true;
                                if !kb.floating && dy < -48. {
                                    kb.floating = true;
                                    let ratio = (p.x as f32 / (p.origin.right - p.origin.left) as f32).clamp(0.15, 0.85);
                                    let (r, _) = anchor::panel(&st, screen, &look.edge, look.margin, scale, false);
                                    p.x = ((r.right - r.left) as f32 * ratio).round() as i32;
                                }
                                let kb = &mut st.touch_kb;
                                if kb.floating {
                                    kb.pos = Some((mouse.0 - p.x, mouse.1 - p.y))
                                } else if (mouse.0 - p.origin.left - p.x).abs() as f32 > 40. * scale {
                                    kb.dock = anchor::zone(mouse.0, screen);
                                }
                                follow = true;
                                dirty = true;
                            }
                            Act::Tap(Key::Space) if dx.abs() >= 10. => {
                                p.consumed = true;
                                st.touch_kb.trackpad = true;
                                let steps = (dx / 14.) as i32;
                                for _ in 0..steps.abs().min(64) {
                                    if !demo && !p.target.key(if steps > 0 { VK_RIGHT } else { VK_LEFT }, st.touch_kb.ctrl, false) {
                                        break;
                                    }
                                }
                                p.x += (steps as f32 * 14. * scale).round() as i32;
                                dirty = true;
                            }
                            _ if hit != Some(p.act) => p.hold = None,
                            _ => (),
                        }
                    }
                }
                WM_LBUTTONUP if !compact && open => {
                    let _ = ReleaseCapture();
                    if let Some(p) = pressed.take() {
                        let kb = &mut st.touch_kb;
                        if p.act == Act::Drag {
                            let top = look.edge == "top";
                            let screen = monitor.rcMonitor;
                            let r = panel.bounds;
                            let dy = (r.top + py - p.origin.top - p.y) as f32 / panel.scale * (if top { -1. } else { 1. });
                            let dist = if top { r.top - screen.top } else { screen.bottom - r.bottom };
                            if !kb.floating && dy > 36. {
                                open = false
                            } else if kb.floating && (dist as f32) < (look.margin + 108.) * panel.scale {
                                kb.floating = false;
                                kb.pos = None;
                                kb.dock = anchor::zone((r.left + r.right) / 2, screen);
                            }
                            follow = true;
                        } else if !p.consumed && hit == Some(p.act) {
                            if p.act == Act::Tap(Key::Close) {
                                open = false
                            } else if !st.tap(p.act, p.target) {
                                let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONWARNING);
                            }
                        }
                        st.touch_kb.dragging = false;
                        st.touch_kb.trackpad = false;
                        dirty = true;
                    }
                }
                LOST if !compact && GetCapture() != panel.hwnd => {
                    pressed = None;
                    st.touch_kb.trackpad = false;
                    st.touch_kb.dragging = false;
                    dirty = true;
                }
                _ => {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            if !open && panel.shown {
                if !listen {
                    break;
                }
                st.reset();
                pressed = None;
                follow = true;
            }
        }
        status_button(&mut status, None, icon.hwnd)?;
        dock(&mut docked, None, panel.hwnd)?;
    }
    Ok(())
}

struct Press {
    act: Act,
    target: Target,
    origin: RECT,
    x: i32,
    y: i32,
    hold: Option<Instant>,
    consumed: bool,
}
fn locale() -> String {
    let mut s = [0u16; 85];
    let len = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut s) };
    let name = String::from_utf16_lossy(&s[..len.saturating_sub(1).max(0) as usize]).to_lowercase();
    if name.starts_with("zh-") {
        name
    } else {
        name.split('-').next().unwrap_or("en").into()
    }
}
// Keep the independent island until Smooth confirms a visible slot beside the clock.
unsafe fn status_button(last: &mut Option<HWND>, next: Option<HWND>, icon: HWND) -> Result<()> {
    if let Some(host) = last.take() {
        let _ = RemovePropW(icon, w!("SmoothStatusHost"));
        let _ = RemovePropW(icon, w!("SmoothStatusIcon"));
        let _ = PostMessageW(Some(host), WM_APP + 4, WPARAM(icon.0 as _), LPARAM(0));
    }
    if let Some(host) = next {
        SetPropW(icon, w!("SmoothStatusIcon"), Some(HANDLE(ui::g::KEYBOARD as usize as _)))?;
        SetPropW(icon, w!("SmoothStatusHost"), Some(HANDLE(host.0)))?;
        PostMessageW(Some(host), WM_APP + 4, WPARAM(icon.0 as _), LPARAM(0))?;
        *last = next;
    }
    Ok(())
}
unsafe fn dock(last: &mut Option<HWND>, next: Option<HWND>, panel: HWND) -> Result<()> {
    if *last != next {
        if let Some(host) = last.take() {
            let _ = RemovePropW(panel, w!("SmoothDockHost"));
            let _ = PostMessageW(Some(host), WM_APP + 3, WPARAM(panel.0 as _), LPARAM(0));
        }
    }
    if let Some(host) = next {
        SetPropW(panel, w!("SmoothDockHost"), Some(HANDLE(host.0)))?;
        PostMessageW(Some(host), WM_APP + 3, WPARAM(panel.0 as _), LPARAM(0))?;
        *last = next;
    }
    Ok(())
}

const CHANGED: u32 = WM_APP + 14;
struct Changes(HANDLE, HWINEVENTHOOK);
impl Changes {
    unsafe fn new(listener: &Listener) -> Result<Self> {
        unsafe extern "system" fn change(_: HWINEVENTHOOK, event: u32, hwnd: HWND, object: i32, _: i32, _: u32, _: u32) {
            if object != OBJID_WINDOW.0 {
                return;
            }
            let mut name = [0u16; 32];
            let n = GetClassNameW(hwnd, &mut name);
            if matches!(event, EVENT_OBJECT_DESTROY) && n == 0 {
                if HOST.get() != hwnd {
                    return;
                }
            } else if !matches!(String::from_utf16_lossy(&name[..n as usize]).as_str(), "SmoothShellHost" | "SmoothShell" | "SmoothVpnAddon") {
                return;
            }
            let _ = PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), CHANGED, Default::default(), Default::default());
        }
        let dir = FindFirstChangeNotificationW(&HSTRING::from(listener.home.as_os_str()), true, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE)?;
        let hook = SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, None, Some(change), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        if hook.is_invalid() {
            let _ = FindCloseChangeNotification(dir);
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self(dir, hook))
    }
}
thread_local! {static HOST:std::cell::Cell<HWND>=std::cell::Cell::new(HWND::default());}
impl Drop for Changes {
    fn drop(&mut self) {
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
            let _ = UnhookWinEvent(self.1);
        }
    }
}
