//! Enbate7's colours, from the living room on its site: a dark green wall, cream,
//! lamplight and subtitle yellow, laid over OpenCode's kit. This is the one place
//! that writes them down; views read them through `Paint`.

use std::sync::OnceLock;

use rune::Color;
use rune_kit::Kit;

/// The room at night: the dark theme's panel.
const INK: u32 = 0x0e_1c19;
/// The wall by lamplight.
const WALL: u32 = 0x14_504b;
/// The wall in shade.
const WALL_DEEP: u32 = 0x0d_3834;
const CREAM: u32 = 0xf3_ead0;
const LAMPLIGHT: u32 = 0xf2_b445;
/// What is typed in English, as his subtitles are.
const SUBTITLE: u32 = 0xff_e65a;
/// The light theme's panel.
const LIGHT_GROUND: u32 = 0xfc_f9f0;

/// The kit every Enbate7 surface draws with. Unit tests keep the original one,
/// which their reference pictures show.
pub(crate) fn kit(dark: bool) -> &'static Kit {
    if crate::app_paths::is_enbate7() {
        enbate7(dark)
    } else {
        rune_theme_opencode::kit(dark)
    }
}

/// The dictation indicator's colours, sRGB from 0 to 1 as its shader takes
/// them. Each trace runs from its colour to its `core` where it is brightest.
pub(crate) struct Indicator {
    pub(crate) voice: [f32; 3],
    pub(crate) voice_core: [f32; 3],
    pub(crate) writing: [f32; 3],
    pub(crate) writing_core: [f32; 3],
    pub(crate) plate: [f32; 4],
    pub(crate) rim: [f32; 4],
    pub(crate) shadow: [f32; 4],
}

pub(crate) fn indicator(dark: bool) -> Indicator {
    if dark {
        Indicator {
            voice: channels(0xcf_c3a3),
            voice_core: channels(0xff_f8e6),
            writing: channels(0xd8_b433),
            writing_core: channels(SUBTITLE),
            plate: with_alpha(INK, 0.94),
            rim: with_alpha(CREAM, 0.12),
            shadow: with_alpha(0x00_0000, 0.5),
        }
    } else {
        Indicator {
            voice: channels(WALL),
            voice_core: channels(WALL_DEEP),
            writing: channels(0xb0_720d),
            writing_core: channels(0x8a_5406),
            plate: with_alpha(LIGHT_GROUND, 0.96),
            rim: with_alpha(WALL_DEEP, 0.13),
            shadow: with_alpha(WALL_DEEP, 0.2),
        }
    }
}

/// The first run's messages from the person using the app: a bubble and its edge.
pub(crate) fn own_message(dark: bool) -> (Color, Color) {
    if !crate::app_paths::is_enbate7() {
        let scale = |step| rune_theme_opencode::scale("cobalt", dark, step);
        return if dark {
            (scale(4), scale(7))
        } else {
            (scale(3), scale(6))
        };
    }
    if dark {
        (Color::srgb(0x47_3512), Color::srgb(0x7b_5c22))
    } else {
        (Color::srgb(0xd8_e6da), Color::srgb(0xab_c8b9))
    }
}

/// Their reaction to a message, and what is drawn on it.
pub(crate) fn own_reaction(kit: &Kit) -> (Color, Color) {
    if crate::app_paths::is_enbate7() {
        (kit.c.bg_accent, kit.c.text_contrast)
    } else {
        (
            rune_theme_opencode::scale("cobalt", kit.dark, 9),
            kit.c.white,
        )
    }
}

/// The ring that spreads from a message as it is answered.
pub(crate) fn answer_ring(kit: &Kit) -> Color {
    if crate::app_paths::is_enbate7() {
        kit.c.bg_accent
    } else {
        rune_theme_opencode::scale("cobalt", kit.dark, 8)
    }
}

fn channels(rgb: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (rgb >> shift & 0xff) as f32 / 255.0)
}

fn with_alpha(rgb: u32, alpha: f32) -> [f32; 4] {
    let [r, g, b] = channels(rgb);
    [r, g, b, alpha]
}

/// One kit per appearance and blend mode, as the kit it starts from has.
fn enbate7(dark: bool) -> &'static Kit {
    static KITS: [[OnceLock<Kit>; 2]; 2] = [const { [const { OnceLock::new() }; 2] }; 2];
    let srgb = rune::theme::blends_srgb();
    KITS[usize::from(dark)][usize::from(srgb)].get_or_init(|| {
        let mut kit = rune_theme_opencode::kit(dark).clone();
        if dark {
            paint_dark(&mut kit);
        } else {
            paint_light(&mut kit);
        }
        kit
    })
}

fn paint_dark(kit: &mut Kit) {
    let ground = Color::srgb(INK);
    let over = |rgb: u32, alpha: f32| {
        rune::theme::for_blend(Color::srgb(rgb).alpha(alpha), Color::srgb(INK))
    };
    let c = &mut kit.c;
    c.page = Color::srgb(0x0b_1715);
    c.bg_deep = Color::srgb(0x0a_1513);
    c.bg_base = ground;
    c.layer_01 = Color::srgb(0x17_302b);
    c.layer_02 = Color::srgb(0x1f_3d37);
    c.layer_03 = Color::srgb(0x2b_5048);
    c.layer_04 = Color::srgb(0x4a_7268);
    c.bg_inverse = Color::srgb(CREAM);
    c.bg_contrast = Color::srgb(LAMPLIGHT);
    c.bg_button_neutral = over(CREAM, 0.08);
    c.bg_icon_button_contrast = Color::srgb(CREAM);
    c.bg_accent = Color::srgb(LAMPLIGHT);
    c.text_base = Color::srgb(CREAM);
    c.text_muted = Color::srgb(0xbe_c2ac);
    c.text_faint = Color::srgb(0x9a_a596);
    c.text_inverse = ground;
    c.text_accent = Color::srgb(LAMPLIGHT);
    c.icon_base = Color::srgb(0xdf_dcc6);
    c.icon_muted = Color::srgb(0x9a_a596);
    c.icon_faint = Color::srgb(0x62_7a71);
    c.icon_inverse = ground;
    c.icon_accent = Color::srgb(LAMPLIGHT);
    c.submit_fg = ground;
    c.submit_icon = ground;
    c.border_muted = over(CREAM, 0.09);
    c.border_base = over(CREAM, 0.12);
    c.border_strong = over(CREAM, 0.22);
    c.border_focus = Color::srgb(SUBTITLE);
    c.hover = over(CREAM, 0.06);
    c.pressed = over(CREAM, 0.11);
    // Primary buttons and switches brighten under the pointer.
    c.contrast_hover = Color::srgb(0xff_ffff).alpha(0.10);
    c.contrast_pressed = Color::srgb(INK).alpha(0.22);
    c.knob = Color::srgb(CREAM);
    // Lamplight is too bright for white, so what lies on it is dark.
    c.knob_on = ground;
    c.text_contrast = ground;
    // The kit's sheen is for white knobs; at full strength it turns this one grey.
    c.depth_top = Color::WHITE.alpha(0.08);
    c.info.bg = Color::srgb(0x14_2f3b);
    c.info.fg = Color::srgb(0x93_c4e0);
    c.info.border = Color::srgb(0x2f_5f7c);
    c.info.icon = Color::srgb(0x93_c4e0);
    // The kit's amber would look like a switch that is on.
    c.warning.bg = Color::srgb(0x3a_2114);
    c.warning.fg = Color::srgb(0xff_9455);
    c.warning.border = Color::srgb(0x7d_4424);
    c.warning.icon = Color::srgb(0xff_9455);
    c.surface_base = Color::srgb(0x12_2622);
    c.surface_weak = Color::srgb(0x1c_3731);
    c.surface_raised = Color::srgb(0x11_231f);
    c.surface_raised_base = Color::srgb(0x18_302b);
    c.surface_raised_hover = Color::srgb(0x1f_3d37);
    c.surface_float = Color::srgb(0x0b_1614);
    c.border_weak = Color::srgb(0x1d_3a34);
    c.border_hover = Color::srgb(0x4f_6f66);
    c.border_active = Color::srgb(0x5c_7d73);
    c.border_disabled = Color::srgb(0x34_504a);
    c.text_strong = Color::srgb(CREAM);
    c.text_weak = Color::srgb(0x9a_a596);
    c.text_invert_strong = Color::srgb(CREAM);
    c.icon_weaker = Color::srgb(0xbe_c2ac);
    c.std_border = Color::srgb(0x45_625a);
    c.std_icon = Color::srgb(0x9a_a596);
    c.std_icon_invert = ground;
    c.std_icon_strong = Color::srgb(CREAM);
    c.std_text = Color::srgb(0xbe_c2ac);
    kit.blend_over = Some(ground);
}

fn paint_light(kit: &mut Kit) {
    let ground = Color::srgb(LIGHT_GROUND);
    let over = |rgb: u32, alpha: f32| rune::theme::for_blend(Color::srgb(rgb).alpha(alpha), ground);
    let c = &mut kit.c;
    c.page = Color::srgb(0xf3_ecda);
    c.bg_deep = Color::srgb(0xf3_ecda);
    c.bg_base = ground;
    c.layer_01 = Color::srgb(0xf7_f2e4);
    c.layer_02 = Color::srgb(0xee_e7d5);
    c.layer_03 = Color::srgb(0xe4_dcc7);
    c.layer_04 = Color::srgb(0xcc_c5ae);
    c.bg_inverse = Color::srgb(INK);
    c.bg_contrast = Color::srgb(WALL);
    c.bg_button_neutral = Color::srgb(0xff_ffff);
    c.bg_icon_button_contrast = Color::srgb(WALL_DEEP);
    c.bg_accent = Color::srgb(WALL);
    c.text_base = Color::srgb(INK);
    c.text_muted = Color::srgb(0x47_524a);
    c.text_faint = Color::srgb(0x5d_665b);
    c.text_inverse = ground;
    c.text_accent = Color::srgb(WALL);
    c.icon_base = Color::srgb(0x2a_3a34);
    c.icon_muted = Color::srgb(0x6a_7468);
    c.icon_faint = Color::srgb(0xa5_a894);
    c.icon_inverse = ground;
    c.icon_accent = Color::srgb(WALL);
    c.border_muted = over(WALL_DEEP, 0.10);
    c.border_base = over(WALL_DEEP, 0.13);
    c.border_strong = over(WALL_DEEP, 0.24);
    c.border_focus = Color::srgb(0x2f_8074);
    c.hover = over(WALL_DEEP, 0.045);
    c.pressed = over(WALL_DEEP, 0.09);
    c.info.bg = Color::srgb(0xe1_ecf0);
    c.info.fg = Color::srgb(0x26_5a7a);
    c.info.border = Color::srgb(0xb0_cad6);
    c.info.icon = Color::srgb(0x26_5a7a);
    // The kit's amber and green are too pale for text on a light ground, and
    // the amber is orange here as in the dark theme.
    c.warning.fg = Color::srgb(0x8f_4310);
    c.success.fg = Color::srgb(0x14_7336);
    c.surface_base = Color::srgb(0xf7_f2e4);
    c.surface_weak = Color::srgb(0xe6_dfcc);
    c.surface_raised_base = Color::srgb(0xf3_eedf);
    c.surface_raised_hover = Color::srgb(0xec_e6d4);
    c.surface_float = Color::srgb(INK);
    c.border_weak = Color::srgb(0xe0_d9c5);
    c.border_hover = Color::srgb(0xae_ad98);
    c.border_active = Color::srgb(0x9b_9d88);
    c.border_disabled = Color::srgb(0xcd_c8b4);
    c.text_strong = Color::srgb(INK);
    c.text_weak = Color::srgb(0x5d_665b);
    c.icon_weaker = Color::srgb(0x47_524a);
    c.std_border = Color::srgb(0xbc_b9a3);
    c.std_icon = Color::srgb(0x6a_7468);
    c.std_icon_strong = Color::srgb(INK);
    c.std_text = Color::srgb(0x47_524a);
    kit.blend_over = Some(ground);
    // The primary button's edge was drawn for a black button.
    for shadow in &mut kit.elevation.button_contrast {
        if !shadow.inset && shadow.blur == 0.0 && shadow.spread > 0.0 {
            shadow.color = Color::srgb(WALL_DEEP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of `text` on an opaque `ground`.
    fn contrast(text: Color, ground: Color) -> f32 {
        let light = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        let (a, b) = (light(text) + 0.05, light(ground) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_text_colour_reads_on_every_ground() {
        for dark in [false, true] {
            let c = &enbate7(dark).c;
            let grounds = [
                ("page", c.page),
                ("bg_deep", c.bg_deep),
                ("bg_base", c.bg_base),
                ("layer_01", c.layer_01),
                ("surface_base", c.surface_base),
                ("surface_raised", c.surface_raised),
            ];
            let texts = [
                ("text_base", c.text_base),
                ("text_muted", c.text_muted),
                ("text_faint", c.text_faint),
                ("text_accent", c.text_accent),
                ("text_weak", c.text_weak),
                ("std_text", c.std_text),
                ("danger", c.danger.fg),
                ("warning", c.warning.fg),
                ("success", c.success.fg),
            ];
            for (on, ground) in grounds {
                for (name, text) in texts {
                    let ratio = contrast(text, ground);
                    assert!(ratio >= 4.5, "{name} on {on}, dark {dark}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn buttons_and_switches_read() {
        for dark in [false, true] {
            let c = &enbate7(dark).c;
            let label = contrast(c.text_contrast, c.bg_contrast);
            assert!(label >= 4.5, "primary button, dark {dark}: {label:.2}");
            let submit = contrast(c.submit_fg, c.bg_icon_button_contrast);
            assert!(submit >= 4.5, "submit button, dark {dark}: {submit:.2}");
            for (name, shape) in [("switch", c.bg_accent), ("focus ring", c.border_focus)] {
                let ratio = contrast(shape, c.surface_base);
                assert!(ratio >= 3.0, "{name}, dark {dark}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn the_indicator_reads_on_its_plate() {
        for dark in [false, true] {
            let i = indicator(dark);
            let colour = |[r, g, b]: [f32; 3]| {
                let byte = |c: f32| (c * 255.0).round() as u32;
                Color::srgb(byte(r) << 16 | byte(g) << 8 | byte(b))
            };
            let [r, g, b, _] = i.plate;
            for (name, trace) in [
                ("voice", i.voice),
                ("voice core", i.voice_core),
                ("writing", i.writing),
                ("writing core", i.writing_core),
            ] {
                let ratio = contrast(colour(trace), colour([r, g, b]));
                assert!(ratio >= 3.0, "{name}, dark {dark}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn meanings_keep_their_colours() {
        for dark in [false, true] {
            let c = &enbate7(dark).c;
            let (danger, warning, success) = (c.danger.fg, c.warning.fg, c.success.fg);
            assert!(danger.r > danger.g && danger.r > danger.b, "red");
            assert!(warning.r > warning.g && warning.g > warning.b, "orange");
            let green = |c: Color| c.g / c.r;
            let apart = !dark || green(warning) < 0.8 * green(c.bg_accent);
            assert!(apart, "a warning looks like a switch that is on");
            assert!(success.g > success.r && success.g > success.b, "green");
            for state in [&c.danger, &c.warning, &c.success, &c.info] {
                let ratio = contrast(state.fg, state.bg);
                assert!(ratio >= 4.5, "a badge, dark {dark}: {ratio:.2}");
            }
        }
    }
}
