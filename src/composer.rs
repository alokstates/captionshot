//! Collage window (port of Composer, captionshot.py 3326-3650): order the kept shots, caption each,
//! edit marks, one caption for all, live preview, copy or save.
//! Bug 3 fixed: the Hindi toggle is saved. Bug 4 fixed: the caption for all lives in the app.
use crate::app::{self, App, Message};
use crate::hindi::Lexicon;
use crate::overlay::{self, Shot, MUKTA};
use crate::settings::{self, Settings};
use crate::typer::{self, Hk, Typer};
use crate::ui::{self, Th, BTN};
use iced::keyboard::{key::Named, Key, Modifiers};
use iced::widget::text_editor::{self, Binding, Content, KeyPress};
use iced::widget::{button, column, container, image, mouse_area, row, scrollable, text, text_editor as editor, tooltip, Space};
use iced::{alignment, window, ContentFit, Element, Length, Task};

#[derive(Debug, Clone)]
pub enum CMsg {
    Caption(usize, text_editor::Action),
    CapHindi(usize, Hk),
    Pick(usize, usize),
    Overall(text_editor::Action),
    OverallHindi(Hk),
    OverallPick(usize),
    Up(usize),
    Down(usize),
    Edit(usize),
    Remove(usize),
    Add,
    Layout(bool),
    ToggleHindi,
    Copy,
    Save,
    Discard,
    Preview(u64),
}

struct Card {
    content: Content,
    typer: Typer,
    thumb: image::Handle,
}

pub struct Composer {
    pub id: window::Id,
    pub hwnd: isize,
    cards: Vec<Card>,
    overall_typer: Typer,
    preview: Option<image::Handle>,
    seq: u64,
    hindi: bool,
    t: Th,
}

const OVERALL: usize = usize::MAX;

fn thumb(shot: &Shot) -> image::Handle {
    let img = shot.image();
    let t = ::image::imageops::thumbnail(&img, 600.min(img.width()).max(1), ((600.0 * img.height() as f32 / img.width().max(1) as f32) as u32).clamp(1, 300));
    image::Handle::from_rgba(t.width(), t.height(), t.into_raw())
}

impl Composer {
    pub fn new(id: window::Id, session: &[Shot], s: &Settings) -> Self {
        let mut c = Self { id, hwnd: 0, cards: Vec::new(), overall_typer: Typer::default(), preview: None, seq: 0, hindi: s.hindi_mode, t: ui::theme() };
        c.rebuild(session);
        c
    }

    /// Re-create the cards from the session (order, captions, thumbnails).
    pub fn rebuild(&mut self, session: &[Shot]) {
        self.cards = session.iter().map(|s| Card { content: Content::with_text(&s.caption), typer: Typer::default(), thumb: thumb(s) }).collect();
    }

    pub fn schedule_preview(&mut self) -> Task<Message> {
        self.seq += 1;
        app::after(220, Message::Comp(CMsg::Preview(self.seq)));
        Task::none()
    }

    pub fn hindi_answer(&mut self, lex: &mut Lexicon, overall: &mut Content, word: &str) {
        let on = self.hindi;
        self.overall_typer.on_answer(overall, lex, word, on);
        for c in &mut self.cards {
            c.typer.on_answer(&mut c.content, lex, word, on);
        }
    }

    pub fn view<'a>(&'a self, app: &'a App) -> Element<'a, Message> {
        let t = self.t;
        let m = |c: CMsg| Message::Comp(c);
        let tip = |e: Element<'a, Message>, label: &str| -> Element<'a, Message> {
            tooltip(e, container(text(label.to_string()).size(12).font(overlay::ui_font(false))).padding([4, 8]).style(ui::panel(t, 6.0)), tooltip::Position::Top).gap(6).into()
        };
        let tool = |name: &str, msg: Option<CMsg>, checked: bool, label: &str| -> Element<'a, Message> {
            let mut b = button(container(ui::icon(name, if checked { t.accent } else { t.label }, 20.0)).center(BTN))
                .width(BTN).height(BTN).padding(0).style(ui::tool_btn(t, checked, BTN / 2.0));
            if let Some(msg) = msg {
                b = b.on_press(m(msg));
            }
            tip(b.into(), label)
        };
        let title = |s: &str| text(s.to_string()).size(15).font(overlay::ui_font(true)).color(t.label);
        let n = self.cards.len();

        // left: one card per shot
        let mut cards = column![].spacing(10).padding(iced::Padding { right: 12.0, ..Default::default() });
        for (i, c) in self.cards.iter().enumerate() {
            let badge = container(text(format!("{}", i + 1)).size(12).font(overlay::ui_font(true)).color(iced::Color::WHITE))
                .center(24).style(|_| container::Style { background: Some(ui::hex("#0071E3").into()), border: iced::border::rounded(12), ..Default::default() });
            let th = mouse_area(container(image(c.thumb.clone()).content_fit(ContentFit::Contain).width(Length::Fill).height(150)).padding(2))
                .on_press(m(CMsg::Edit(i))).interaction(iced::mouse::Interaction::Pointer);
            let top = row![badge, tip(th.into(), "Edit marks"), Space::new().width(24)].spacing(10);
            let cap = self.editor(&c.content, &c.typer, i, "Caption for this screenshot (optional)", 58.0, app);
            let actions = row![
                tool("up", (i > 0).then_some(CMsg::Up(i)), false, "Move up"),
                tool("down", (i + 1 < n).then_some(CMsg::Down(i)), false, "Move down"),
                Space::new().width(Length::Fill),
                tool("edit", Some(CMsg::Edit(i)), false, "Edit marks and area"),
                tool("trash", Some(CMsg::Remove(i)), false, "Remove from collage"),
            ].spacing(2);
            cards = cards.push(container(column![top, cap, actions].spacing(8)).padding(10)
                .style(move |_| container::Style { background: Some(t.card.into()), border: iced::Border { color: t.border, width: 1.0, radius: 12.0.into() }, ..Default::default() }));
        }
        let left = column![
            row![title("Screenshots"), Space::new().width(Length::Fill), tool("plus", Some(CMsg::Add), false, "Add another screenshot  (Ctrl+N)")].align_y(alignment::Vertical::Center),
            scrollable(cards).height(Length::Fill),
        ].spacing(8).width(392);

        // right: live preview
        let grid = app.s.collage_layout == "grid";
        let preview: Element<'a, Message> = match &self.preview {
            Some(h) => scrollable(container(image(h.clone()).width(Length::Fill).content_fit(ContentFit::ScaleDown)).center_x(Length::Fill)).height(Length::Fill).into(),
            None => Space::new().height(Length::Fill).into(),
        };
        let right = column![
            row![title("Preview"), Space::new().width(Length::Fill),
                 tool("stack", Some(CMsg::Layout(false)), !grid, "One column"),
                 tool("grid", Some(CMsg::Layout(true)), grid, "Two columns")].spacing(2).align_y(alignment::Vertical::Center),
            preview,
        ].spacing(8).width(Length::Fill);

        // bottom: caption for all + actions
        let overall = self.editor(&app.overall, &self.overall_typer, OVERALL,
            "Write one prompt / caption for the whole set…  (each shot's own caption stays under it; this one goes at the end)", 84.0, app);
        let bar = row![
            tool("hindi", Some(CMsg::ToggleHindi), self.hindi, "Hindi typing in captions  (Ctrl+G)"),
            text("Tip: number badges let your prompt say “in #2 …”").size(12).font(overlay::ui_font(false)).color(t.label2).width(Length::Fill),
            tool("close", Some(CMsg::Discard), false, "Discard collage"),
            tool("save", Some(CMsg::Save), false, &format!("Save to {}  (Ctrl+S)", overlay::short(&app.s.save_dir))),
            ui::sep(t, false),
            tip(overlay::text_button(t, "Copy", "copy", true, m(CMsg::Copy)), "Copy the whole collage  (Ctrl+C)"),
        ].spacing(2).align_y(alignment::Vertical::Center);

        let body = column![
            row![left, right].spacing(16).height(Length::Fill),
            title("Caption for all"),
            overall,
            bar,
        ].spacing(12).padding(iced::Padding { top: 14.0, right: 18.0, bottom: 16.0, left: 18.0 });
        container(body).width(Length::Fill).height(Length::Fill).style(ui::window_bg(t)).into()
    }

    /// A caption box with Hindi typing; its suggestions show right under it.
    fn editor<'a>(&'a self, content: &'a Content, typer: &'a Typer, idx: usize, placeholder: &'a str, h: f32, app: &'a App) -> Element<'a, Message> {
        let t = self.t;
        let hindi = self.hindi;
        let has_sel = content.selection().is_some();
        let has_word = typer::current_word(content).is_some();
        let e = editor(content)
            .placeholder(placeholder)
            .font(MUKTA)
            .size(15)
            .padding(6)
            .height(h)
            .style(ui::field_editor(t))
            .on_action(move |a| Message::Comp(if idx == OVERALL { CMsg::Overall(a) } else { CMsg::Caption(idx, a) }))
            .key_binding(move |kp: KeyPress| {
                if hindi {
                    if let Some(b) = typer.binding(&kp, has_word, |hk| Message::Comp(if idx == OVERALL { CMsg::OverallHindi(hk) } else { CMsg::CapHindi(idx, hk) })) {
                        return Some(b);
                    }
                }
                let ctrl = kp.modifiers.control();
                match kp.key.to_latin(kp.physical_key) {
                    Some('c') if ctrl && !has_sel => Some(Binding::Custom(Message::Comp(CMsg::Copy))),
                    _ => Binding::from_key_press(kp),
                }
            });
        let _ = app;
        // Same tree shape with or without suggestions: a changed shape would reset the editor's
        // state and drop its focus after the first letter.
        let Some(pop) = typer.popup.as_ref().filter(|_| hindi) else { return column![e].spacing(2).into() };
        let mut list = row![text(format!("{}  ·", pop.word)).size(12).color(t.label2)].spacing(4).align_y(alignment::Vertical::Center);
        for (i, c) in pop.cands.iter().enumerate() {
            let sel = i == pop.sel;
            list = list.push(button(text(format!("{} {c}", i + 1)).size(15).font(MUKTA)).padding([2, 8])
                .style(move |_, st| button::Style {
                    background: if sel { Some(t.accent_fill.into()) } else if st == button::Status::Hovered { Some(t.hover.into()) } else { None },
                    text_color: if sel { t.on_accent } else { t.label },
                    border: iced::border::rounded(7),
                    ..Default::default()
                })
                .on_press(Message::Comp(if idx == OVERALL { CMsg::OverallPick(i) } else { CMsg::Pick(idx, i) })));
        }
        column![e, container(list).padding([2, 4])].spacing(2).into()
    }
}

/// Window-level shortcuts (keys no text box used).
pub fn key(key: &Key, mods: Modifiers) -> Option<CMsg> {
    if !mods.control() {
        return None;
    }
    match key {
        Key::Character(c) => match c.to_lowercase().as_str() {
            "c" => Some(CMsg::Copy),
            "s" => Some(CMsg::Save),
            "n" => Some(CMsg::Add),
            "g" => Some(CMsg::ToggleHindi),
            _ => None,
        },
        Key::Named(Named::Enter) => Some(CMsg::Copy),
        _ => None,
    }
}

pub fn update(app: &mut App, m: CMsg) -> Task<Message> {
    let Some(c) = app.composer.as_mut() else { return Task::none() };
    let fetch = |lex: &mut Lexicon, w: &str| lex.fetch(w, |w, cands| app::send(Message::HindiAnswer(None, w, cands)));
    match m {
        CMsg::Caption(i, a) => {
            let Some(card) = c.cards.get_mut(i) else { return Task::none() };
            let edit = a.is_edit();
            card.typer.after_action(&a);
            card.content.perform(a);
            if c.hindi {
                card.typer.refresh(&card.content, &mut app.lex, fetch);
            }
            if edit {
                if let Some(s) = app.session.get_mut(i) {
                    s.caption = card.content.text().trim_end_matches('\n').to_string();
                }
                return c.schedule_preview();
            }
        }
        CMsg::CapHindi(i, hk) => {
            let Some(card) = c.cards.get_mut(i) else { return Task::none() };
            card.typer.handle(&mut card.content, &mut app.lex, hk);
            app.session[i].caption = card.content.text().trim_end_matches('\n').to_string();
            return c.schedule_preview();
        }
        CMsg::Pick(i, k) => {
            let Some(card) = c.cards.get_mut(i) else { return Task::none() };
            card.typer.commit(&mut card.content, &mut app.lex, Some(k));
            app.session[i].caption = card.content.text().trim_end_matches('\n').to_string();
            return c.schedule_preview();
        }
        CMsg::Overall(a) => {
            let edit = a.is_edit();
            c.overall_typer.after_action(&a);
            app.overall.perform(a);
            if c.hindi {
                c.overall_typer.refresh(&app.overall, &mut app.lex, fetch);
            }
            if edit {
                return c.schedule_preview();
            }
        }
        CMsg::OverallHindi(hk) => {
            c.overall_typer.handle(&mut app.overall, &mut app.lex, hk);
            return c.schedule_preview();
        }
        CMsg::OverallPick(k) => {
            c.overall_typer.commit(&mut app.overall, &mut app.lex, Some(k));
            return c.schedule_preview();
        }
        CMsg::Up(i) | CMsg::Down(i) => {
            let j = if matches!(m, CMsg::Up(_)) { i.wrapping_sub(1) } else { i + 1 };
            if j < app.session.len() {
                app.session.swap(i, j);
                c.cards.swap(i, j);
                return c.schedule_preview();
            }
        }
        CMsg::Remove(i) => {
            if i < app.session.len() {
                app.session.remove(i);
                c.cards.remove(i);
            }
            if app.session.is_empty() {
                return app::update(app, Message::DiscardCollection);
            }
            return c.schedule_preview();
        }
        CMsg::Edit(i) => {
            let h = c.hwnd;
            crate::win::hide(h);
            return app_edit(app, i);
        }
        CMsg::Add => {
            crate::win::hide(c.hwnd);
            let id = c.id;
            return app::update(app, Message::CloseReq(id)); // keeps the set, pauses for browsing
        }
        CMsg::Layout(grid) => {
            app.s.collage_layout = if grid { "grid" } else { "stack" }.into();
            settings::save(&app.s);
            return c.schedule_preview();
        }
        CMsg::ToggleHindi => {
            c.hindi = !c.hindi;
            app.s.hindi_mode = c.hindi; // bug 3: remembered like the overlay's toggle
            settings::save(&app.s);
            if !c.hindi {
                c.overall_typer.hide();
                for card in &mut c.cards {
                    card.typer.hide();
                }
            }
        }
        CMsg::Copy => {
            let Some(img) = app.collage() else { return Task::none() };
            let ok = app::copy_image(&img);
            let fin = finish(app);
            let msg = app.toast(if ok { "Collage copied  ·  paste with Ctrl+V" } else { "Couldn't copy to the clipboard. Try again." });
            return Task::batch([fin, msg]);
        }
        CMsg::Save => {
            let Some(img) = app.collage() else { return Task::none() };
            let text = {
                let o = app.overall.text();
                if o.trim().is_empty() { app.session.iter().map(|s| s.caption.as_str()).collect::<Vec<_>>().join(" ") } else { o }
            };
            match crate::names::next_save_path(std::path::Path::new(&app.s.save_dir), &text) {
                Ok(p) => match crate::render::save_png(&img, &p) {
                    Ok(()) => {
                        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        let fin = finish(app);
                        return Task::batch([fin, app.toast(&format!("Saved {name}"))]);
                    }
                    Err(e) => {
                        crate::win::alert("Couldn't save the collage", &format!("{} can't be written ({e}).", p.display()), false);
                    }
                },
                Err(e) => {
                    crate::win::alert("Can't use the save folder", &format!("{}\n{e}", app.s.save_dir), false);
                }
            }
        }
        CMsg::Discard => return app::update(app, Message::DiscardCollection),
        CMsg::Preview(g) => {
            if g == c.seq {
                let img = app.collage().map(|img| image::Handle::from_rgba(img.width(), img.height(), img.into_raw()));
                if let Some(c) = app.composer.as_mut() {
                    c.preview = img;
                }
            }
        }
    }
    Task::none()
}

fn finish(app: &mut App) -> Task<Message> {
    app::update(app, Message::FinishCollection)
}

fn app_edit(app: &mut App, i: usize) -> Task<Message> {
    app::update(app, Message::EditShot(i))
}
