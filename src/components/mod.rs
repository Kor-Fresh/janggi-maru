pub mod board;
mod icons;
mod pieces;
use eframe::egui::*;
use fresh_jangi::domain::board::Side;
pub use icons::{icon, Icon};

pub const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
pub const BG: Color32 = rgb(0xf6f6f2);
pub const WHITE: Color32 = Color32::WHITE;
pub const INK: Color32 = rgb(0x202f2e);
pub const GRAY: Color32 = rgb(0x63716f);
pub const LIGHT: Color32 = rgb(0x93a19c);
pub const LINE: Color32 = rgb(0xdce2de);
pub const JADE: Color32 = rgb(0x096655);
pub const MINT: Color32 = rgb(0xe6f4ee);
pub const RED: Color32 = rgb(0xb53e30);
pub const CHO: Color32 = rgb(0x136053);

pub fn side_color(s: Side) -> Color32 {
    if s == Side::Cho {
        CHO
    } else {
        RED
    }
}
pub fn font(size: f32, bold: bool) -> FontId {
    FontId::new(
        size,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}

pub fn fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    let mut read = |name: &str, paths: &[&str], index: u32| {
        for path in paths {
            if let Ok(data) = std::fs::read(path) {
                let mut f = FontData::from_owned(data);
                if path.ends_with("batang.ttc") {
                    f.index = index;
                }
                defs.font_data.insert(name.into(), std::sync::Arc::new(f));
                return true;
            }
        }
        false
    };
    let kr = read(
        "kr",
        &[
            "C:/Windows/Fonts/malgun.ttf",
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
        0,
    );
    let strong = read(
        "strong",
        &[
            "C:/Windows/Fonts/malgunbd.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        ],
        0,
    );
    let classic = read(
        "classic",
        &[
            "C:/Windows/Fonts/simsun.ttc",
            "C:/Windows/Fonts/batang.ttc",
            "/System/Library/Fonts/Supplemental/Songti.ttc",
            "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc",
        ],
        0,
    );
    let regular = defs.families.get_mut(&FontFamily::Proportional).unwrap();
    if kr {
        regular.insert(0, "kr".into())
    }
    let mut heavy = regular.clone();
    if strong {
        heavy.insert(0, "strong".into())
    }
    let mut calligraphy = heavy.clone();
    if classic {
        calligraphy.insert(0, "classic".into())
    }
    defs.families.insert(FontFamily::Name("bold".into()), heavy);
    defs.families
        .insert(FontFamily::Name("brush".into()), calligraphy);
    ctx.set_fonts(defs);
    let mut style = Style {
        visuals: Visuals::light(),
        ..Default::default()
    };
    style.visuals.selection.bg_fill = JADE;
    style.visuals.override_text_color = Some(INK);
    style.visuals.window_fill = WHITE;
    style.visuals.widgets.inactive.bg_fill = BG;
    style.visuals.window_corner_radius = CornerRadius::same(16);
    style.spacing.item_spacing = vec2(8., 8.);
    style.spacing.interact_size.y = 30.;
    for k in [TextStyle::Body, TextStyle::Button] {
        style.text_styles.insert(k, font(15., false));
    }
    ctx.set_style(style);
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn line(p: &Painter, a: Pos2, b: Pos2, w: f32, c: Color32) {
    p.line_segment([a, b], Stroke::new(w, c));
}
pub fn border(p: &Painter, r: Rect, rad: u8, c: Color32) {
    p.rect_stroke(r, rad, Stroke::new(1_f32, c), StrokeKind::Inside);
}
pub fn card(p: &Painter, r: Rect) {
    p.rect_filled(r.translate(vec2(0., 2.)), 15, Color32::from_black_alpha(5));
    p.rect_filled(r, 15, WHITE);
    border(p, r, 15, LINE);
}
pub fn label(
    p: &Painter,
    pos: Pos2,
    align: Align2,
    t: impl ToString,
    size: f32,
    c: Color32,
    bold: bool,
) -> Rect {
    p.text(pos, align, t.to_string(), font(size, bold), c)
}
pub fn left(
    p: &Painter,
    x: f32,
    y: f32,
    t: impl ToString,
    size: f32,
    c: Color32,
    bold: bool,
) -> Rect {
    label(p, pos2(x, y), Align2::LEFT_CENTER, t, size, c, bold)
}
pub fn center(p: &Painter, r: Rect, t: impl ToString, size: f32, c: Color32, bold: bool) {
    label(p, r.center(), Align2::CENTER_CENTER, t, size, c, bold);
}
pub fn hit(ui: &mut Ui, r: Rect, enabled: bool) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(
        r,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Outline,
    Plain,
    Selected,
    Danger,
}
pub fn button(
    ui: &mut Ui,
    r: Rect,
    t: &str,
    ico: Option<Icon>,
    tone: Tone,
    enabled: bool,
) -> Response {
    let res = hit(ui, r, enabled);
    let p = ui.painter();
    let hover = enabled && (res.hovered() || res.has_focus());
    let (mut fg, fill) = match tone {
        Tone::Primary => (
            WHITE,
            if !enabled {
                LIGHT
            } else if hover {
                rgb(0x054e43)
            } else {
                JADE
            },
        ),
        Tone::Danger => (WHITE, if hover { rgb(0x9f3126) } else { RED }),
        Tone::Selected => (JADE, MINT),
        Tone::Outline => (INK, if hover { MINT } else { WHITE }),
        Tone::Plain => (
            if hover { JADE } else { GRAY },
            if hover {
                rgb(0xeaf3ef)
            } else {
                Color32::TRANSPARENT
            },
        ),
    };
    if !enabled && tone != Tone::Primary {
        fg = rgb(0xb1bab7)
    }
    p.rect_filled(r, 9, fill);
    if tone == Tone::Outline || tone == Tone::Selected {
        border(
            p,
            r,
            9,
            if hover || tone == Tone::Selected {
                rgb(0x80b9a6)
            } else {
                LINE
            },
        );
    }
    let size = if r.height() >= 39. { 15. } else { 14. };
    let bold = tone != Tone::Plain;
    let width = p
        .layout_no_wrap(t.to_string(), font(size, bold), fg)
        .size()
        .x;
    let d = if ico.is_some() && !t.is_empty() {
        26.
    } else {
        0.
    };
    if let Some(i) = ico {
        icon(
            p,
            i,
            r.center() - vec2((width + if t.is_empty() { 0. } else { 7. }) / 2., 0.),
            19.,
            fg,
        )
    }
    if !t.is_empty() {
        center(p, r.translate(vec2(d / 2., 0.)), t, size, fg, bold);
    }
    res
}

pub fn section(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).font(font(14., true)).color(GRAY));
}
pub fn choices(ui: &mut Ui, items: &[&str], idx: &mut usize) -> bool {
    let mut picked = false;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
    let w = (r.width() + 6.) / items.len() as f32;
    for (i, t) in items.iter().enumerate() {
        let slot = rect(r.left() + w * i as f32, r.top(), w - 6., r.height());
        if button(
            ui,
            slot,
            t,
            None,
            if *idx == i {
                Tone::Selected
            } else {
                Tone::Outline
            },
            true,
        )
        .clicked()
        {
            *idx = i;
            picked = true;
        }
    }
    picked
}
