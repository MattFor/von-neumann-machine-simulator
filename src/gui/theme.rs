use egui::{Color32, Context, CornerRadius, Stroke, TextStyle, Theme, Visuals, vec2};

// Palette for the address bus (teal) and data bus (blue), tuned for dark and light themes.
#[derive(Clone, Copy)]
pub struct BusColors {
    pub bar_fill: Color32,
    pub bar_stroke: Color32,
    pub bar_text: Color32,
    pub arrow: Color32,
    pub active: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn address_bus(dark: bool) -> BusColors {
    if dark {
        BusColors {
            bar_fill: rgb(0x153330),
            bar_stroke: rgb(0x2b736b),
            bar_text: rgb(0xc4ede7),
            arrow: rgb(0x2f8278),
            active: rgb(DARK[7]),
        }
    } else {
        BusColors {
            bar_fill: rgb(0xd2efe9),
            bar_stroke: rgb(0x5ea89d),
            bar_text: rgb(0x12453e),
            arrow: rgb(0x2b8075),
            active: rgb(LIGHT[7]),
        }
    }
}

pub fn data_bus(dark: bool) -> BusColors {
    if dark {
        BusColors {
            bar_fill: rgb(0x1b2b4a),
            bar_stroke: rgb(0x3b67b8),
            bar_text: rgb(0xd6e4ff),
            arrow: rgb(0x4474cc),
            active: rgb(DARK[7]),
        }
    } else {
        BusColors {
            bar_fill: rgb(0xd8e6ff),
            bar_stroke: rgb(0x6e99e6),
            bar_text: rgb(0x18356b),
            arrow: rgb(0x3769c7),
            active: rgb(LIGHT[7]),
        }
    }
}

// Background, card, widget, hovered widget, line, text, accent, warning.
const DARK: [u32; 8] = [
    0x14161a, 0x1c1f25, 0x2a2e37, 0x363b47, 0x2f343d, 0xd4d7dd, 0x3d7bea, 0xffb454,
];
const LIGHT: [u32; 8] = [
    0xeef0f3, 0xffffff, 0xdadee5, 0xcacfd8, 0xd3d7dd, 0x22262b, 0x2f6fed, 0xb45f06,
];

// What came out right.
pub fn right(dark: bool) -> Color32 {
    rgb(if dark { 0x6cc983 } else { 0x1f7a3a })
}

pub fn apply(ctx: &Context) {
    ctx.set_visuals_of(Theme::Dark, visuals(Visuals::dark(), DARK));
    ctx.set_visuals_of(Theme::Light, visuals(Visuals::light(), LIGHT));

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 4.0);
        style.spacing.button_padding = vec2(8.0, 3.0);
        style.spacing.interact_size.y = 22.0;

        for (text_style, size) in [
            (TextStyle::Small, 11.0),
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Monospace, 13.0),
            (TextStyle::Heading, 19.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
    });
}

fn visuals(mut visuals: Visuals, palette: [u32; 8]) -> Visuals {
    let [
        background,
        card,
        widget,
        hovered,
        line,
        text,
        accent,
        warning,
    ] = palette.map(|rgb| Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
    let radius = CornerRadius::same(6);

    visuals.panel_fill = background;
    visuals.window_fill = card;
    visuals.window_stroke = Stroke::new(1.0, line);
    visuals.window_corner_radius = radius;
    visuals.menu_corner_radius = radius;
    visuals.extreme_bg_color = background;
    visuals.text_edit_bg_color = Some(card);
    visuals.faint_bg_color = card.lerp_to_gamma(text, 0.05);
    visuals.selection.bg_fill = accent;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.hyperlink_color = accent;
    visuals.warn_fg_color = warning;
    // egui's pure red is hard to read as text on the dark cards.
    visuals.error_fg_color = if visuals.dark_mode {
        Color32::from_rgb(0xff, 0x7b, 0x72)
    } else {
        Color32::from_rgb(0xc6, 0x28, 0x28)
    };
    visuals.slider_trailing_fill = true;
    // Whole sentences are set in it, which egui's own 0.6 left too faint on the light page.
    visuals.weak_text_alpha = 0.72;

    let widgets = &mut visuals.widgets;

    widgets.noninteractive.bg_stroke = Stroke::new(1.0, line);
    widgets.noninteractive.fg_stroke.color = text;
    widgets.noninteractive.corner_radius = radius;

    for (state, fill) in [
        (&mut widgets.inactive, widget),
        (&mut widgets.hovered, hovered),
        (&mut widgets.active, hovered),
        (&mut widgets.open, hovered),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.fg_stroke.color = text;
        state.corner_radius = radius;
    }

    // The fill of a checkbox's box, a radio button and a slider's rail, but not of buttons; in the
    // widget colour an unticked box all but vanished into the cards.
    widgets.inactive.bg_fill = if visuals.dark_mode {
        Color32::from_rgb(0x4f, 0x55, 0x63)
    } else {
        Color32::from_rgb(0xb4, 0xba, 0xc4)
    };

    // Hovering still brightens that box in dark, where the hover colour is darker than it.
    if visuals.dark_mode {
        widgets.hovered.bg_fill = Color32::from_rgb(0x60, 0x67, 0x76);
        widgets.active.bg_fill = Color32::from_rgb(0x60, 0x67, 0x76);
    }

    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_symbols_on_the_buttons_come_with_the_app() {
        // Left to the system's fonts they are colour emoji on Windows and boxes where none has them.
        let ctx = Context::default();
        apply(&ctx);

        // The toolbar, then the breakpoint and the micro step list.
        let buttons = "\u{25B6}\u{23F8}\u{23EE}\u{23ED}";

        for (font, symbols) in [
            (egui::FontId::proportional(14.0), buttons),
            (egui::FontId::monospace(14.0), "\u{25CF}\u{B7}"),
        ] {
            for symbol in symbols.chars() {
                assert!(ctx.fonts_mut(|fonts| fonts.has_glyph(&font, symbol)), "{symbol:?}");
            }
        }
    }

    #[test]
    fn an_unticked_box_stands_out_in_both_themes() {
        let dark = visuals(Visuals::dark(), DARK);
        let sum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        assert!(sum(dark.widgets.hovered.bg_fill) > sum(dark.widgets.inactive.bg_fill));
        assert_ne!(dark.widgets.hovered.weak_bg_fill, dark.widgets.hovered.bg_fill);

        let apart = |a: Color32, b: Color32| {
            (0..3)
                .map(|channel| a.to_array()[channel].abs_diff(b.to_array()[channel]))
                .max()
                .unwrap()
        };
        let ctx = Context::default();
        apply(&ctx);

        for (theme, visuals, fill, button) in [
            (
                Theme::Light,
                visuals(Visuals::light(), LIGHT),
                Color32::from_rgb(0xb4, 0xba, 0xc4),
                Color32::from_rgb(0xda, 0xde, 0xe5),
            ),
            (
                Theme::Dark,
                visuals(Visuals::dark(), DARK),
                Color32::from_rgb(0x4f, 0x55, 0x63),
                Color32::from_rgb(0x2a, 0x2e, 0x37),
            ),
        ] {
            assert_eq!(visuals.widgets.inactive.bg_fill, fill, "{theme:?}");
            assert!(apart(fill, visuals.window_fill) >= 48, "{theme:?}");
            assert!(apart(fill, visuals.panel_fill) >= 48, "{theme:?}");

            // Buttons keep the widget colour.
            assert_eq!(visuals.widgets.inactive.weak_bg_fill, button, "{theme:?}");

            // That is the fill egui paints the box with.
            ctx.set_theme(theme);

            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.checkbox(&mut false, "box");
            });
            output.textures_delta.clear();

            assert!(
                output.shapes.iter().any(
                    |clipped| matches!(&clipped.shape, egui::Shape::Rect(rect) if rect.fill == fill)
                ),
                "{theme:?}"
            );
        }
    }

    #[test]
    fn bus_colors_are_legible_and_distinct_in_both_themes() {
        let luminance = |color: Color32| {
            let linear = |channel: u8| {
                let c = f64::from(channel) / 255.0;
                if c <= 0.03928 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };

            0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
        };
        let contrast = |a: Color32, b: Color32| {
            let (la, lb) = (luminance(a), luminance(b));
            (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
        };

        for (dark, bg) in [(true, rgb(DARK[0])), (false, rgb(LIGHT[0]))] {
            let ab = address_bus(dark);
            let db = data_bus(dark);
            let (base, palette) = if dark {
                (Visuals::dark(), DARK)
            } else {
                (Visuals::light(), LIGHT)
            };
            let weak = bg.blend(visuals(base, palette).weak_text_color());

            assert!(contrast(right(dark), bg) >= 4.5);
            assert!(contrast(weak, bg) >= 4.5);

            for colors in [ab, db] {
                assert!(contrast(colors.bar_text, colors.bar_fill) >= 7.0);
                assert!(contrast(colors.arrow, bg) >= 3.5);
                assert!(contrast(colors.active, bg) >= 4.0);
            }

            assert_ne!(ab.bar_fill, db.bar_fill);
            assert_ne!(ab.arrow, db.arrow);
        }
    }
}
