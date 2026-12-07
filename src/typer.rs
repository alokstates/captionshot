//! Hindi typing in a text editor: type Hinglish; space / enter / punctuation turns the word into
//! Hindi. A popup offers up to 5 candidates (Google Input Tools when online, rules offline).
//! Port of HindiTyper (captionshot.py 1191-1356).
use crate::hindi::Lexicon;
use iced::keyboard::{key::Named, Key};
use iced::widget::text_editor::{self, Action, Binding, Content, Cursor, Edit, KeyPress, Position};
use std::sync::Arc;

const COMMIT_TEXT: &str = " ,.?!;:)]}\"'-/";

#[derive(Debug, Clone, PartialEq)]
pub enum Hk {
    Hide,
    Nav(i32),
    Pick(usize),
    /// Commit the selected candidate, then type `then` (None for Tab).
    Commit(Option<Then>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Then {
    Char(char),
    Enter,
}

#[derive(Debug, Clone)]
pub struct Popup {
    pub word: String,
    pub cands: Vec<String>,
    pub sel: usize,
}

#[derive(Debug, Clone)]
struct Fixup {
    word: String,
    line: usize,
    start: usize,
    text: String,
}

#[derive(Debug, Default)]
pub struct Typer {
    pub popup: Option<Popup>,
    sel: usize,
    fixups: Vec<Fixup>,
}

/// (word, line, start byte, end byte) of the Latin word just before the caret.
pub fn current_word(c: &Content) -> Option<(String, usize, usize, usize)> {
    let cur = c.cursor();
    if cur.selection.is_some() {
        return None;
    }
    let Position { line, column } = cur.position;
    let text = c.line(line)?.text.to_string();
    let end = column.min(text.len());
    let before = &text[..end];
    let start = before.char_indices().rev().take_while(|(_, ch)| ch.is_ascii_alphabetic()).last().map(|(i, _)| i)?;
    Some((before[start..].to_string(), line, start, end))
}

fn replace(c: &mut Content, line: usize, start: usize, end: usize, with: &str) {
    c.move_to(Cursor { position: Position { line, column: end }, selection: Some(Position { line, column: start }) });
    c.perform(Action::Edit(Edit::Paste(Arc::new(with.to_string()))));
}

impl Typer {
    pub fn hide(&mut self) {
        self.popup = None;
    }

    /// Recompute the popup for the word at the caret; asks Google in the background.
    pub fn refresh(&mut self, c: &Content, lex: &mut Lexicon, fetch: impl FnOnce(&mut Lexicon, &str)) {
        let Some((word, ..)) = current_word(c) else {
            self.popup = None;
            return;
        };
        fetch(lex, &word);
        let cands = lex.candidates(&word);
        self.sel = self.sel.min(cands.len().saturating_sub(1));
        self.popup = Some(Popup { word, cands, sel: self.sel });
    }

    pub fn commit(&mut self, c: &mut Content, lex: &mut Lexicon, idx: Option<usize>) -> bool {
        let Some((word, line, start, end)) = current_word(c) else {
            self.popup = None;
            return false;
        };
        let cands = lex.candidates(&word);
        let i = idx.unwrap_or(self.sel).min(cands.len() - 1);
        let choice = cands[i].clone();
        replace(c, line, start, end, &choice);
        let w = word.to_lowercase();
        if i > 0 {
            lex.learn(&w, &choice); // remember an explicit choice
        } else if lex.pending.contains(&w) && !lex.learned.contains_key(&w) {
            // Offline guess now; Google's answer replaces it on arrival if untouched.
            self.fixups.push(Fixup { word: w, line, start, text: choice });
        }
        self.sel = 0;
        self.popup = None;
        true
    }

    /// Google answered for `word`: swap untouched offline guesses, refresh the popup.
    pub fn on_answer(&mut self, c: &mut Content, lex: &mut Lexicon, word: &str, enabled: bool) {
        let first = lex.cache.get(word).and_then(|v| v.first().cloned());
        let (mine, keep): (Vec<Fixup>, Vec<Fixup>) = self.fixups.drain(..).partition(|f| f.word == word);
        self.fixups = keep;
        if let Some(first) = first {
            let mut saved = c.cursor();
            let mut moved = false;
            for f in mine {
                if f.text == first {
                    continue;
                }
                let line = c.line(f.line).map(|l| l.text.to_string()).unwrap_or_default();
                let end = f.start + f.text.len();
                if line.get(f.start..end) == Some(f.text.as_str()) {
                    replace(c, f.line, f.start, end, &first); // untouched since: safe to replace
                    moved = true;
                    let shift = first.len() as isize - f.text.len() as isize;
                    for p in std::iter::once(&mut saved.position).chain(saved.selection.as_mut()) {
                        if p.line == f.line && p.column >= end {
                            p.column = (p.column as isize + shift).max(0) as usize;
                        }
                    }
                }
            }
            if moved {
                c.move_to(saved);
            }
        }
        if enabled && current_word(c).map(|(w, ..)| w.to_lowercase() == word).unwrap_or(false) {
            self.refresh(c, lex, |_, _| {});
        }
    }

    /// The key binding for Hindi typing; `None` = not a Hindi key (use the editor's default).
    pub fn binding<M: Clone>(&self, kp: &KeyPress, has_word: bool, wrap: impl Fn(Hk) -> M) -> Option<Binding<M>> {
        let m = kp.modifiers;
        if m.control() || m.alt() || m.logo() {
            return None;
        }
        let shown = self.popup.is_some();
        match &kp.key {
            Key::Named(Named::Escape) if shown => return Some(Binding::Custom(wrap(Hk::Hide))),
            Key::Named(Named::ArrowUp) if shown => return Some(Binding::Custom(wrap(Hk::Nav(-1)))),
            Key::Named(Named::ArrowDown) if shown => return Some(Binding::Custom(wrap(Hk::Nav(1)))),
            _ => {}
        }
        let txt = kp.text.as_deref().unwrap_or("");
        if shown {
            if let Some(d) = txt.chars().next().and_then(|ch| ch.to_digit(10)) {
                if (1..=5).contains(&d) && (d as usize) <= self.popup.as_ref().unwrap().cands.len() {
                    return Some(Binding::Custom(wrap(Hk::Pick(d as usize - 1))));
                }
            }
        }
        let then = match &kp.key {
            Key::Named(Named::Space) => Some(Some(Then::Char(' '))),
            Key::Named(Named::Enter) => Some(Some(Then::Enter)),
            Key::Named(Named::Tab) => Some(None),
            _ => {
                let mut cs = txt.chars();
                match (cs.next(), cs.next()) {
                    (Some(ch), None) if COMMIT_TEXT.contains(ch) => Some(Some(Then::Char(ch))),
                    _ => None,
                }
            }
        };
        if let Some(then) = then {
            if has_word || then.is_none() {
                return Some(Binding::Custom(wrap(Hk::Commit(then))));
            }
        }
        None
    }

    /// Handle a Hindi key message.
    pub fn handle(&mut self, c: &mut Content, lex: &mut Lexicon, hk: Hk) {
        match hk {
            Hk::Hide => self.popup = None,
            Hk::Nav(d) => {
                if let Some(p) = &mut self.popup {
                    let n = p.cands.len().max(1) as i32;
                    self.sel = ((self.sel as i32 + d).rem_euclid(n)) as usize;
                    p.sel = self.sel;
                }
            }
            Hk::Pick(i) => {
                self.commit(c, lex, Some(i));
            }
            Hk::Commit(then) => {
                if current_word(c).is_some() {
                    self.commit(c, lex, None);
                }
                match then {
                    Some(Then::Char(ch)) => c.perform(Action::Edit(Edit::Insert(ch))),
                    Some(Then::Enter) => c.perform(Action::Edit(Edit::Enter)),
                    None => {}
                }
            }
        }
    }

    /// After a normal edit or caret move: reset the pick and show candidates for the new word.
    pub fn after_action(&mut self, a: &text_editor::Action) {
        if !matches!(a, Action::Scroll { .. }) {
            self.sel = 0;
        }
    }
}
