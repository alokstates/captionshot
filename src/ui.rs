//! Look and feel: Apple-style light/dark theme, the app's vector icons (SVG) and widget styles.
use iced::widget::{button, container, svg, text_editor, text_input};
use iced::{border, Background, Border, Color, Shadow, Vector};

pub const BTN: f32 = 34.0;
pub const GLASS_PAD: f32 = 6.0;
pub const SWATCHES: [&str; 6] = ["#e53935", "#fb8c00", "#fdd835", "#43a047", "#1e88e5", "#ffffff"];

#[derive(Debug, Clone, Copy)]
pub struct Th {
    pub dark: bool,
    pub label: Color,
    pub label2: Color,
    pub accent: Color,
    pub accent_fill: Color,
    pub on_accent: Color,
    pub glass: Color,
    pub border: Color,
    pub hover: Color,
    pub selected: Color,
    pub sep: Color,
    pub window: Color,
    pub card: Color,
    pub field: Color,
    pub shadow: Color,
}

pub fn hex(s: &str) -> Color {
    let [r, g, b] = crate::settings::parse_color(s).unwrap_or([0, 0, 0]);
    Color::from_rgb8(r, g, b)
}

pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::from_rgba8(r, g, b, a as f32 / 255.0)
}

pub fn theme() -> Th {
    let (dark, solid) = (crate::win::system_dark(), crate::win::reduce_transparency());
    if dark {
        Th {
            dark,
            label: hex("#f5f5f7"),
            label2: hex("#a1a1a6"),
            accent: hex("#0A84FF"),
            accent_fill: hex("#0071E3"),
            on_accent: Color::WHITE,
            glass: rgba(36, 36, 40, if solid { 255 } else { 236 }),
            border: rgba(255, 255, 255, 38),
            hover: rgba(255, 255, 255, 26),
            selected: rgba(255, 255, 255, 41),
            sep: rgba(255, 255, 255, 56),
            window: hex("#1c1c1e"),
            card: hex("#2c2c2e"),
            field: hex("#3a3a3c"),
            shadow: rgba(0, 0, 0, 120),
        }
    } else {
        Th {
            dark,
            label: hex("#1d1d1f"),
            label2: hex("#6e6e73"),
            accent: hex("#007AFF"),
            accent_fill: hex("#0071E3"),
            on_accent: Color::WHITE,
            glass: rgba(250, 250, 252, if solid { 255 } else { 240 }),
            border: rgba(0, 0, 0, 26),
            hover: rgba(0, 0, 0, 15),
            selected: rgba(0, 0, 0, 23),
            sep: rgba(0, 0, 0, 41),
            window: hex("#f2f2f7"),
            card: Color::WHITE,
            field: Color::WHITE,
            shadow: rgba(0, 0, 0, 70),
        }
    }
}

pub fn css(c: Color) -> String {
    let [r, g, b, a] = c.into_rgba8();
    format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
}

// ---------------------------------------------------------------- icons (24 px design grid)
fn body(name: &str, c: &str) -> String {
    let s = format!(r#"fill="none" stroke="{c}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round""#);
    match name {
        "move" => format!(r#"<path d="M6 4 L18 12 L12.5 13.3 L9.8 19 Z" {s}/>"#),
        "pen" => format!(r#"<path d="M4 17 C7 8 10 20 13 12 C15 6 18 13 20 8" {s}/>"#),
        "line" => format!(r#"<path d="M5 19 L19 5" {s}/>"#),
        "arrow" => format!(r#"<path d="M5 19 L18 6 M11 6 L18 6 L18 13" {s}/>"#),
        "rect" => format!(r#"<rect x="4" y="6" width="16" height="12" rx="2" {s}/>"#),
        "oval" => format!(r#"<ellipse cx="12" cy="12" rx="8" ry="6" {s}/>"#),
        "marker" => format!(r#"<path d="M5 16 L19 8" fill="none" stroke="{c}" stroke-opacity="0.6" stroke-width="5" stroke-linecap="butt"/>"#),
        "text" => format!(r#"<path d="M6 6 L18 6 M12 6 L12 19" fill="none" stroke="{c}" stroke-width="2.4" stroke-linecap="round"/>"#),
        "pause" => format!(r#"<rect x="7" y="5.5" width="3.6" height="13" rx="1.4" fill="{c}"/><rect x="13.4" y="5.5" width="3.6" height="13" rx="1.4" fill="{c}"/>"#),
        "play" => format!(r#"<path d="M8.5 5.5 L18.5 12 L8.5 18.5 Z" fill="{c}" stroke="{c}" stroke-width="1.6" stroke-linejoin="round"/>"#),
        // "अ" drawn as strokes so it needs no font
        "hindi" => format!(r#"<path d="M3.5 6.5 L20.5 6.5 M16.5 6.5 L16.5 20 M16.5 12 L12 12 M5.5 10 C7 8.2 10.5 8.5 10.5 11 C10.5 13 8.5 13.4 7 13.4 C9.5 13.4 11.5 14.5 11.5 16.8 C11.5 19.6 7 20.2 4.8 17.6" {s}/>"#),
        "undo" => format!(r#"<path d="M7 9 L14.5 9 C20 9 20 18.5 14.5 18.5 L9 18.5 M10.5 5.5 L7 9 L10.5 12.5" {s}/>"#),
        "copy" => format!(r#"<rect x="8.5" y="8.5" width="11" height="11.5" rx="2" {s}/><path d="M5 15.5 L5 6 L6 5 L15.5 5" {s}/>"#),
        "save" => format!(r#"<path d="M12 4 L12 15 M7.5 10.5 L12 15 L16.5 10.5 M5 15 L5 19 L19 19 L19 15" {s}/>"#),
        "close" => format!(r#"<path d="M7 7 L17 17 M17 7 L7 17" {s}/>"#),
        "plus" => format!(r#"<path d="M12 6 L12 18 M6 12 L18 12" {s}/>"#),
        "up" => format!(r#"<path d="M7 14.5 L12 9.5 L17 14.5" {s}/>"#),
        "down" => format!(r#"<path d="M7 9.5 L12 14.5 L17 9.5" {s}/>"#),
        "chevron" => format!(r#"<path d="M7 9.5 L12 14.5 L17 9.5" fill="none" stroke="{c}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#),
        "edit" => format!(r#"<path d="M5 19 L6 15 L15.5 5.5 L18.5 8.5 L9 18 Z M13.5 7.5 L16.5 10.5" {s}/>"#),
        "trash" => format!(r#"<path d="M5 7 L19 7 M9.5 7 L9.5 4.8 L14.5 4.8 L14.5 7 M6.8 7 L7.8 19.2 L16.2 19.2 L17.2 7" {s}/>"#),
        "stack" => format!(r#"<rect x="6" y="4" width="12" height="7" rx="1.5" {s}/><rect x="6" y="13" width="12" height="7" rx="1.5" {s}/>"#),
        "grid" => format!(r#"<rect x="4.5" y="4.5" width="6.5" height="6.5" rx="1.5" {s}/><rect x="13" y="4.5" width="6.5" height="6.5" rx="1.5" {s}/><rect x="4.5" y="13" width="6.5" height="6.5" rx="1.5" {s}/><rect x="13" y="13" width="6.5" height="6.5" rx="1.5" {s}/>"#),
        "chat" => format!(r#"<path d="M7.5 4.5 L16.5 4.5 C18.7 4.5 20.5 6.3 20.5 8.5 L20.5 13 C20.5 15.2 18.7 17 16.5 17 L12 17 L6.5 20.5 L8 17 L7.5 17 C5.3 17 3.5 15.2 3.5 13 L3.5 8.5 C3.5 6.3 5.3 4.5 7.5 4.5 Z M7.5 9.2 L16.5 9.2 M7.5 12.6 L13.5 12.6" {s}/>"#),
        "folder" => format!(r#"<path d="M3.5 7 C3.5 5.9 4.4 5 5.5 5 L9.5 5 L11.5 7 L18.5 7 C19.6 7 20.5 7.9 20.5 9 L20.5 17 C20.5 18.1 19.6 19 18.5 19 L5.5 19 C4.4 19 3.5 18.1 3.5 17 Z" {s}/>"#),
        _ => String::new(),
    }
}

pub fn icon_svg(name: &str, color: Color) -> String {
    let [r, g, b, _] = color.into_rgba8();
    let c = format!("#{r:02x}{g:02x}{b:02x}");
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{}</svg>"#, body(name, &c))
}

pub fn icon<'a, M: 'a>(name: &str, color: Color, size: f32) -> iced::Element<'a, M> {
    svg(svg::Handle::from_memory(icon_svg(name, color).into_bytes())).width(size).height(size).into()
}

pub fn dot_svg(fill: [u8; 3], ring: Option<Color>, dark: bool) -> String {
    let rim = if dark { "rgba(255,255,255,0.2)" } else { "rgba(0,0,0,0.16)" };
    let ring = ring.map(|c| format!(r#"<circle cx="24" cy="24" r="21" fill="none" stroke="{}" stroke-width="3.4"/>"#, css(c))).unwrap_or_default();
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48">{ring}<circle cx="24" cy="24" r="15.4" fill="rgb({},{},{})" stroke="{rim}" stroke-width="1.4"/></svg>"#,
            fill[0], fill[1], fill[2])
}

pub fn dot<'a, M: 'a>(fill: [u8; 3], ring: Option<Color>, dark: bool, size: f32) -> iced::Element<'a, M> {
    svg(svg::Handle::from_memory(dot_svg(fill, ring, dark).into_bytes())).width(size).height(size).into()
}

/// The app icon as RGBA pixels at `size` (tray and window icons), drawn natively at that size.
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    // The logo on a 64 grid: a blue squircle lit from the top left, four white corner brackets (the
    // selection), a red dot (a mark) and a white caption bar. Same drawing as header-design/logo.svg.
    use tiny_skia::*;
    let mut pm = Pixmap::new(size, size).unwrap();
    let k = size as f32 / 64.0;
    let ts = Transform::from_scale(k, k);
    let solid = |r: u8, g: u8, b: u8| {
        let mut p = Paint::default();
        p.set_color_rgba8(r, g, b, 255);
        p.anti_alias = true;
        p
    };
    let rr = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        let mut pb = PathBuilder::new();
        pb.move_to(x + r, y);
        pb.line_to(x + w - r, y);
        pb.quad_to(x + w, y, x + w, y + r);
        pb.line_to(x + w, y + h - r);
        pb.quad_to(x + w, y + h, x + w - r, y + h);
        pb.line_to(x + r, y + h);
        pb.quad_to(x, y + h, x, y + h - r);
        pb.line_to(x, y + r);
        pb.quad_to(x, y, x + r, y);
        pb.close();
        pb.finish().unwrap()
    };
    let mut bg = Paint::default();
    bg.anti_alias = true;
    let light = Point::from_xy(19.7, 14.1);
    bg.shader = RadialGradient::new(light, 0.0, light, 53.0, vec![
        GradientStop::new(0.0, Color::from_rgba8(0x4a, 0x76, 0xff, 255)),
        GradientStop::new(0.45, Color::from_rgba8(0x1d, 0x3f, 0xf2, 255)),
        GradientStop::new(1.0, Color::from_rgba8(0x0a, 0x1a, 0x9c, 255)),
    ], SpreadMode::Pad, Transform::identity()).unwrap();
    pm.fill_path(&rr(4.0, 4.0, 56.0, 56.0, 15.0), &bg, FillRule::Winding, ts, None);
    let mut pb = PathBuilder::new();
    for (a, c, b) in [((15.0, 22.0), (15.0, 15.5), (22.5, 15.5)), ((41.5, 15.5), (49.0, 15.5), (49.0, 22.0)),
                      ((49.0, 31.0), (49.0, 37.5), (41.5, 37.5)), ((22.5, 37.5), (15.0, 37.5), (15.0, 31.0))] {
        pb.move_to(a.0, a.1);
        pb.line_to(c.0, c.1);
        pb.line_to(b.0, b.1);
    }
    let corners = pb.finish().unwrap();
    let stroke = Stroke { width: 4.5, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    pm.stroke_path(&corners, &solid(255, 255, 255), &stroke, ts, None);
    let dot = PathBuilder::from_circle(32.0, 26.5, 5.0).unwrap();
    pm.fill_path(&dot, &solid(0xe5, 0x39, 0x35), FillRule::Winding, ts, None);
    pm.fill_path(&rr(13.0, 44.0, 38.0, 8.0, 4.0), &solid(255, 255, 255), FillRule::Winding, ts, None);
    // tiny-skia stores premultiplied colour; icons want straight alpha
    pm.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()
}

// ---------------------------------------------------------------- styles
pub fn glass(t: Th, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(t.glass)),
        border: Border { color: t.border, width: 1.0, radius: radius.into() },
        shadow: Shadow { color: t.shadow, offset: Vector::new(0.0, 6.0), blur_radius: 24.0 },
        text_color: Some(t.label),
        ..Default::default()
    }
}

pub fn card(radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::WHITE)),
        border: Border { color: rgba(0, 0, 0, 30), width: 1.0, radius: radius.into() },
        shadow: Shadow { color: rgba(0, 0, 0, 40), offset: Vector::new(0.0, 3.0), blur_radius: 14.0 },
        text_color: Some(hex("#1a1a1a")),
        ..Default::default()
    }
}

pub fn panel(t: Th, radius: f32) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(t.card)),
        border: Border { color: t.border, width: 1.0, radius: radius.into() },
        text_color: Some(t.label),
        ..Default::default()
    }
}

pub fn window_bg(t: Th) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style { background: Some(Background::Color(t.window)), text_color: Some(t.label), ..Default::default() }
}

/// Icon button: transparent, hover tint, checked = selected tint.
pub fn tool_btn(t: Th, checked: bool, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, st| {
        let bg = match st {
            _ if checked => Some(t.selected),
            button::Status::Hovered | button::Status::Pressed => Some(t.hover),
            _ => None,
        };
        button::Style {
            background: bg.map(Background::Color),
            text_color: if st == button::Status::Disabled { t.label2 } else { t.label },
            border: border::rounded(radius),
            ..Default::default()
        }
    }
}

pub fn primary_btn(t: Th, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, st| {
        let base = t.accent_fill;
        let bg = match st {
            button::Status::Hovered => Color { r: base.r * 0.94, g: base.g * 0.94, b: base.b * 0.94, a: 1.0 },
            button::Status::Pressed => Color { r: base.r * 0.86, g: base.g * 0.86, b: base.b * 0.86, a: 1.0 },
            _ => base,
        };
        let lift = if st == button::Status::Pressed { 1.0 } else if st == button::Status::Hovered { 3.0 } else { 2.0 };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: t.on_accent,
            border: Border { color: Color { a: 0.4, ..Color::BLACK }, width: 0.0, radius: radius.into() },
            shadow: Shadow { color: rgba(0, 40, 100, 80), offset: Vector::new(0.0, lift), blur_radius: 8.0 + lift * 2.0 },
            ..Default::default()
        }
    }
}

pub fn secondary_btn(t: Th, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, st| button::Style {
        background: Some(Background::Color(match st {
            button::Status::Hovered | button::Status::Pressed => t.selected,
            _ => t.hover,
        })),
        text_color: t.label,
        border: border::rounded(radius),
        ..Default::default()
    }
}

pub fn menu_item(t: Th) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, st| button::Style {
        background: matches!(st, button::Status::Hovered | button::Status::Pressed).then_some(Background::Color(t.accent_fill)),
        text_color: match st {
            button::Status::Hovered | button::Status::Pressed => t.on_accent,
            button::Status::Disabled => t.label2,
            _ => t.label,
        },
        border: border::rounded(7),
        ..Default::default()
    }
}

/// White caption editors: no border, dark text (the card draws the edge).
pub fn caption_editor(fg: Color) -> impl Fn(&iced::Theme, text_editor::Status) -> text_editor::Style {
    move |_, _| text_editor::Style {
        background: Background::Color(Color::WHITE),
        border: Border { width: 0.0, ..Default::default() },
        placeholder: rgba(0, 0, 0, 90),
        value: fg,
        selection: rgba(0, 113, 227, 70),
    }
}

pub fn field_editor(t: Th) -> impl Fn(&iced::Theme, text_editor::Status) -> text_editor::Style {
    move |_, st| text_editor::Style {
        background: Background::Color(t.field),
        border: Border {
            color: if matches!(st, text_editor::Status::Focused { .. }) { t.accent } else { t.border },
            width: 1.0,
            radius: 8.0.into(),
        },
        placeholder: t.label2,
        value: t.label,
        selection: Color { a: 0.35, ..t.accent },
    }
}

pub fn text_mark_input(c: Color) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    move |_, _| text_input::Style {
        background: Background::Color(rgba(0, 0, 0, 40)),
        border: Border { color: c, width: 1.0, radius: 2.0.into() },
        icon: c,
        placeholder: Color { a: 0.5, ..c },
        value: c,
        selection: Color { a: 0.35, ..c },
    }
}

pub fn sep<'a, M: 'a>(t: Th, vertical_bar: bool) -> iced::Element<'a, M> {
    let line = container(iced::widget::Space::new())
        .style(move |_| container::Style { background: Some(Background::Color(t.sep)), ..Default::default() });
    if vertical_bar {
        container(line.width(BTN - 10.0).height(1)).padding([6, 0]).into()
    } else {
        container(line.width(1).height(20)).padding([0, 6]).center_y(BTN).into()
    }
}
