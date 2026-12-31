use crate::{touch_kb::KeyAction, Rect, State};
use smooth_compose::{Align, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
pub mod g {
    pub const CLOSE: char = '\u{E711}';
    pub const GLOBE: char = '\u{E774}';
    pub const PASTE: char = '\u{E77F}';
    pub const KEYBOARD: char = '\u{E765}';
}
pub struct Ctx {
    pub w: f32,
    pub h: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Tap(KeyAction),
    Accent(char),
    DismissAccents,
    Clips,
    Paste(usize),
    Drag,
}
#[derive(Default)]
pub struct Output {
    pub spots: Vec<(Rect, Act)>,
}
pub struct Ui<'a, 'b> {
    pub p: &'a mut Painter<'b>,
    pub st: &'a State,
    pub c: Palette,
    pub out: &'a mut Output,
}
impl Ui<'_, '_> {
    pub fn spot(&mut self, r: Rect, _: &str, _: f32, act: Act) {
        self.out.spots.push((r, act));
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
}
impl State {
    pub fn draw(&self, p: &mut Painter, c: Palette, compact: bool) -> Output {
        let mut out = Output::default();
        if compact {
            p.icon(g::KEYBOARD, p.area(), 15., c.dim);
        } else {
            crate::view::draw(&mut Ui { p, st: self, c, out: &mut out })
        }
        out
    }
}

const LANG: &str = include_str!("translations.tsv");
thread_local! {static LANGUAGE:std::cell::Cell<&'static str>=const {std::cell::Cell::new("")};}
pub fn language(code: &str) -> bool {
    let line = LANG.lines().find(|l| l.split('\t').next() == Some(code)).unwrap_or_default();
    LANGUAGE.replace(line) != line
}
pub fn tr(key: &'static str) -> &'static str {
    let base = LANG.lines().next().unwrap();
    base.split('\t').zip(LANGUAGE.get().split('\t')).find(|(k, _)| *k == key).map_or(key, |(_, word)| word)
}
