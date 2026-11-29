use std::hash::{DefaultHasher, Hash, Hasher};

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

#[derive(Default)]
pub struct Find {
    pub open: bool,
    pub replace_mode: bool,
    pub query: String,
    pub repl: String,
    pub case_sensitive: bool,
    pub matches: Vec<usize>,
    needle_len: usize,
    pub cur: usize,
    key: Option<(u64, u64, bool, u64)>,
    pub scroll: bool,
    pub focus: bool,
}

impl Find {
    pub fn active(&self) -> bool {
        self.open && !self.query.is_empty()
    }

    pub fn refresh(&mut self, tab_id: u64, version: u64, text: &str) {
        let mut h = DefaultHasher::new();
        self.query.hash(&mut h);
        let key = (tab_id, version, self.case_sensitive, h.finish());
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.matches.clear();
        if self.query.is_empty() {
            self.needle_len = 0;
            self.cur = 0;
            return;
        }
        let (hay, needle) = if self.case_sensitive {
            (std::borrow::Cow::Borrowed(text), self.query.clone())
        } else {
            let lower = text.to_lowercase();
            if lower.len() == text.len() {
                (std::borrow::Cow::Owned(lower), self.query.to_lowercase())
            } else {
                (std::borrow::Cow::Owned(text.to_ascii_lowercase()), self.query.to_ascii_lowercase())
            }
        };
        self.needle_len = needle.len();
        self.matches = hay.match_indices(needle.as_str()).map(|(i, _)| i).collect();
        if self.cur >= self.matches.len() {
            self.cur = 0;
        }
    }

    pub fn invalidate(&mut self) {
        self.key = None;
    }

    pub fn next(&mut self) {
        if !self.matches.is_empty() {
            self.cur = (self.cur + 1) % self.matches.len();
            self.scroll = true;
        }
    }

    pub fn prev(&mut self) {
        if !self.matches.is_empty() {
            self.cur = (self.cur + self.matches.len() - 1) % self.matches.len();
            self.scroll = true;
        }
    }

    pub fn current_range(&self) -> Option<(usize, usize)> {
        self.matches.get(self.cur).map(|&s| (s, s + self.needle_len))
    }

    pub fn replace_current(&mut self, text: &mut String) -> bool {
        let Some((s, e)) = self.current_range() else { return false };
        if e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
            return false;
        }
        text.replace_range(s..e, &self.repl);
        self.invalidate();
        true
    }

    pub fn replace_all(&mut self, text: &mut String) -> usize {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        let mut n = 0;
        for &s in &self.matches {
            let e = s + self.needle_len;
            if s < last || e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
                continue;
            }
            out.push_str(&text[last..s]);
            out.push_str(&self.repl);
            last = e;
            n += 1;
        }
        if n > 0 {
            out.push_str(&text[last..]);
            *text = out;
            self.invalidate();
        }
        n
    }

    pub fn layout_job(&self, text: &str, font: FontId, color: Color32, wrap_width: f32, dark: bool) -> LayoutJob {
        let plain = TextFormat { font_id: font.clone(), color, ..Default::default() };
        let (soft, strong) = if dark {
            (Color32::from_rgba_unmultiplied(250, 200, 60, 70), Color32::from_rgba_unmultiplied(255, 140, 0, 160))
        } else {
            (Color32::from_rgba_unmultiplied(255, 215, 0, 110), Color32::from_rgba_unmultiplied(255, 140, 0, 170))
        };
        let mut job = LayoutJob::default();
        job.wrap.max_width = wrap_width;
        let mut last = 0;
        for (i, &s) in self.matches.iter().enumerate() {
            let e = s + self.needle_len;
            if s < last || e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
                continue;
            }
            job.append(&text[last..s], 0.0, plain.clone());
            let bg = if i == self.cur { strong } else { soft };
            job.append(&text[s..e], 0.0, TextFormat { background: bg, ..plain.clone() });
            last = e;
        }
        job.append(&text[last..], 0.0, plain);
        job
    }
}
