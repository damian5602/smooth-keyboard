use crate::ISLAND;
use windows::core::w;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

pub fn scale(size: f64) -> f32 {
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let (mut x, mut y) = (96, 96);
    unsafe {
        let _ = GetDpiForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    x as f32 / 96. * size.clamp(70., 150.).round() as f32 / 100.
}
pub fn monitor() -> MONITORINFO {
    let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut m);
    }
    m
}
pub const BAR_MOVED: u32 = WM_APP + 11;

// Smooth resizes its input window when the islands get new targets.
#[derive(Default)]
pub struct BarEvents(std::collections::HashMap<u32, HWINEVENTHOOK>);
impl BarEvents {
    pub fn seat(&mut self, scale: f32, edge: &str, margin: f32, position: Option<f32>, lift: i32) -> RECT {
        unsafe extern "system" fn changed(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
            if object == OBJID_WINDOW.0 {
                let _ = PostThreadMessageW(windows::Win32::System::Threading::GetCurrentThreadId(), BAR_MOVED, Default::default(), Default::default());
            }
        }
        let mut surfaces = vec![];
        let mut threads = vec![];
        unsafe {
            for (class, title) in [(w!("SmoothShell"), w!("Smooth")), (w!("SmoothVpnAddon"), w!("Smooth VPN Island"))] {
                let mut last = None;
                while let Ok(hwnd) = FindWindowExW(None, last, class, title) {
                    last = Some(hwnd);
                    let thread = GetWindowThreadProcessId(hwnd, None);
                    if thread != 0 {
                        threads.push(thread);
                        if let std::collections::hash_map::Entry::Vacant(slot) = self.0.entry(thread) {
                            let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(changed), 0, thread, WINEVENT_OUTOFCONTEXT);
                            if !hook.is_invalid() {
                                slot.insert(hook);
                            }
                        }
                    }
                    let mut r = RECT::default();
                    if IsWindowVisible(hwnd).as_bool() && GetWindowRect(hwnd, &mut r).is_ok() {
                        surfaces.push(r);
                    }
                }
            }
            self.0.retain(|t, h| {
                if threads.contains(t) {
                    return true;
                }
                let _ = UnhookWinEvent(*h);
                false
            });
        }
        let mut screen = monitor().rcMonitor;
        screen.bottom -= lift;
        layout(screen, &surfaces, scale, edge, margin, position)
    }
}
impl Drop for BarEvents {
    fn drop(&mut self) {
        for (_, hook) in self.0.drain() {
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
    }
}

pub fn upright(edge: &str) -> bool {
    matches!(edge, "left" | "right")
}
pub fn inward(edge: &str, by: f32) -> (f32, f32) {
    match edge {
        "left" => (by, 0.),
        "right" => (-by, 0.),
        "top" => (0., by),
        _ => (0., -by),
    }
}
pub fn slide(mut r: RECT, screen: RECT, edge: &str, dx: i32, dy: i32) -> (RECT, f32) {
    let (a, b, lo, hi, delta) = if upright(edge) { (&mut r.top, &mut r.bottom, screen.top, screen.bottom, dy) } else { (&mut r.left, &mut r.right, screen.left, screen.right, dx) };
    let shift = delta.clamp(lo - *a, hi - *b);
    *a += shift;
    *b += shift;
    let position = (*a + *b - 2 * lo) as f32 / (2 * (hi - lo)) as f32;
    (r, position)
}
fn layout(screen: RECT, others: &[RECT], scale: f32, edge: &str, margin: f32, position: Option<f32>) -> RECT {
    let px = |v: f32| (scale * v).round() as i32;
    let vertical = upright(edge);
    let (w, h) = if vertical { (px(ISLAND.1), px(50.)) } else { (px(ISLAND.0), px(ISLAND.1)) };
    let gap = px(8.);
    let side = px(margin + 3.);
    let mut r = RECT::default();
    let mut stops = vec![];
    for b in others {
        if b.right <= screen.left || b.left >= screen.right || b.bottom <= screen.top || b.top >= screen.bottom {
            continue;
        }
        if vertical {
            stops.extend([b.bottom + gap, b.top - gap - h]);
        } else {
            stops.extend([b.right + gap, b.left - gap - w]);
        }
    }
    let (start, end, len) = if vertical { (screen.top, screen.bottom, h) } else { (screen.left, screen.right, w) };
    let center = position.unwrap_or(0.5) * (end - start) as f32;
    let middle = (start + (center - len as f32 / 2.).round() as i32).clamp(start, end - len);
    stops.push(middle);
    // Keep the same side when an odd bar width moves the center by a pixel.
    stops.sort_by_key(|v| (v - middle).abs() + if position.is_none() && *v < middle { 2 } else { 0 });
    for at in stops.into_iter().chain([middle]) {
        let (x, y) = match edge {
            "top" => (at, screen.top + side),
            "left" => (screen.left + side, at),
            "right" => (screen.right - side - w, at),
            _ => (at, screen.bottom - side - h),
        };
        r = RECT { left: x, top: y, right: x + w, bottom: y + h };
        if r.left >= screen.left
            && r.right <= screen.right
            && r.top >= screen.top
            && r.bottom <= screen.bottom
            && others.iter().all(|b| r.right + gap <= b.left || r.left >= b.right + gap || r.bottom + gap <= b.top || r.top >= b.bottom + gap)
        {
            return r;
        }
    }
    // A full bar has no inline gap. Move the button one row inward.
    let (dx, dy) = match edge {
        "left" => (w + gap, 0),
        "right" => (-w - gap, 0),
        "top" => (0, h + gap),
        _ => (0, -h - gap),
    };
    RECT { left: r.left + dx, right: r.right + dx, top: r.top + dy, bottom: r.bottom + dy }
}

use crate::{ui::Ctx, view, State, TouchKbDock as Dock};

pub fn panel(st: &State, screen: RECT, edge: &str, margin: f32, scale: f32, can_lift: bool) -> (RECT, i32) {
    let kb = &st.touch_kb;
    let (sw, sh) = (screen.right - screen.left, screen.bottom - screen.top);
    let ctx = Ctx { w: sw as f32 / scale, h: sh as f32 / scale };
    let (w, h) = view::size(st, ctx);
    let px = |v: f32| (v * scale).round() as i32;
    let gap = px(8.);
    let bar = px(44. + margin);
    let full = !kb.floating && kb.dock == Dock::Full && edge == "bottom" && can_lift;
    let lift = if full { px(h) + gap + px(6.) } else { 0 };
    let (left, right) = (screen.left + gap + if edge == "left" { bar } else { 0 }, screen.right - gap - if edge == "right" { bar } else { 0 });
    let (top, bottom) = (screen.top + gap + if edge == "top" { bar } else { 0 }, screen.bottom - gap - if edge == "bottom" && !full { bar } else { 0 });
    let (w, h) = (px(w).min(right - left), px(h).min(bottom - top));
    let x = match kb.dock {
        Dock::Left => left,
        Dock::Right => right - w,
        Dock::Full => (left + right - w) / 2,
    };
    let y = if edge == "top" { top } else { bottom - h };
    let (x, y) = kb.pos.unwrap_or((x, y));
    let (left, top) = (x.clamp(left, right - w), y.clamp(top, bottom - h));
    (RECT { left, top, right: left + w, bottom: top + h }, lift)
}

pub fn zone(x: i32, screen: RECT) -> Dock {
    let ratio = (x - screen.left) as f32 / (screen.right - screen.left) as f32;
    if ratio < 0.36 {
        Dock::Left
    } else if ratio > 0.64 {
        Dock::Right
    } else {
        Dock::Full
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    #[test]
    fn docking_and_lift() {
        let mut st = State::default();
        let (r, lift) = panel(&st, SCREEN, "bottom", 8., 1., true);
        assert_eq!((r.left, r.right, r.top, r.bottom, lift), (370, 1550, 775, 1072, 311));
        assert_eq!(panel(&st, SCREEN, "bottom", 8., 1., false).0.bottom, 1020);
        st.touch_kb.dock = zone(1750, SCREEN);
        let (r, lift) = panel(&st, SCREEN, "bottom", 8., 1., true);
        assert_eq!((r.right, r.bottom, lift), (1912, 1020, 0));
        st.touch_kb.floating = true;
        st.touch_kb.pos = Some((-400, 3000));
        let (r, _) = panel(&st, SCREEN, "bottom", 8., 1., true);
        assert_eq!((r.left, r.right, r.bottom), (8, 568, 1020));
    }
    #[test]
    fn avoids_other_islands() {
        let vpn = layout(SCREEN, &[], 1., "bottom", 8., None);
        let icon = layout(SCREEN, &[vpn], 1., "bottom", 8., None);
        assert_eq!(icon.left, vpn.right + 8);
        assert_eq!(icon.top, vpn.top);
    }
}
