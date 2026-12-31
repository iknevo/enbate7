//! Oolha's colours: near-black ink, navy, cobalt and sky blue, and warm paper,
//! laid over OpenCode's kit. This is the one place that writes them down;
//! views read them through `Paint`.

use std::sync::OnceLock;

use rune::Color;
use rune_kit::Kit;

pub(crate) const INK: u32 = 0x10_1318;
pub(crate) const NAVY: u32 = 0x10_2471;
pub(crate) const COBALT: u32 = 0x1d_48a4;
pub(crate) const SKY: u32 = 0x75_9ed8;
pub(crate) const PAPER: u32 = 0xee_efe8;
/// Cobalt a step brighter, to stand out from ink.
const COBALT_ON_INK: u32 = 0x3f_6cbe;
/// Sky at its brightest, where the indicator's dots are fully lit on ink.
const SKY_LIT: u32 = 0xcc_e0ff;
/// Sky a step deeper, to stand out from paper.
const SKY_ON_PAPER: u32 = 0x49_77c9;
/// The light theme's panel.
const LIGHT_GROUND: u32 = 0xfb_fbf8;

/// The kit every Oolha surface draws with. Unit tests keep the original one,
/// which their reference pictures show.
pub(crate) fn kit(dark: bool) -> &'static Kit {
    if crate::app_paths::is_oolha() {
        oolha(dark)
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
            voice: channels(SKY),
            voice_core: channels(SKY_LIT),
            writing: channels(COBALT_ON_INK),
            writing_core: channels(SKY),
            plate: with_alpha(INK, 0.94),
            rim: with_alpha(0xcb_dcf5, 0.12),
            shadow: with_alpha(0x00_0000, 0.5),
        }
    } else {
        Indicator {
            voice: channels(COBALT),
            voice_core: channels(NAVY),
            writing: channels(SKY_ON_PAPER),
            writing_core: channels(COBALT),
            plate: with_alpha(LIGHT_GROUND, 0.96),
            rim: with_alpha(NAVY, 0.13),
            shadow: with_alpha(NAVY, 0.2),
        }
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
fn oolha(dark: bool) -> &'static Kit {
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
    c.page = Color::srgb(0x0b_0f1a);
    c.bg_deep = Color::srgb(0x0a_0e1b);
    c.bg_base = ground;
    c.layer_01 = Color::srgb(0x18_2033);
    c.layer_02 = Color::srgb(0x20_2a42);
    c.layer_03 = Color::srgb(0x2b_3856);
    c.layer_04 = Color::srgb(0x48_5a80);
    c.bg_inverse = Color::srgb(PAPER);
    c.bg_contrast = Color::srgb(0x27_55b1);
    c.bg_button_neutral = over(0xcb_dcf5, 0.08);
    c.bg_icon_button_contrast = Color::srgb(PAPER);
    c.bg_accent = Color::srgb(COBALT_ON_INK);
    c.text_base = Color::srgb(PAPER);
    c.text_muted = Color::srgb(0xab_b4c4);
    c.text_faint = Color::srgb(0x86_90a3);
    c.text_inverse = ground;
    c.text_accent = Color::srgb(SKY);
    c.icon_base = Color::srgb(0xd5_dae0);
    c.icon_muted = Color::srgb(0x86_90a3);
    c.icon_faint = Color::srgb(0x5a_667c);
    c.icon_inverse = ground;
    c.icon_accent = Color::srgb(SKY);
    c.submit_fg = ground;
    c.submit_icon = ground;
    c.border_muted = over(0xcb_dcf5, 0.09);
    c.border_base = over(0xcb_dcf5, 0.12);
    c.border_strong = over(0xcb_dcf5, 0.22);
    c.border_focus = Color::srgb(SKY);
    c.hover = over(0xcb_dcf5, 0.06);
    c.pressed = over(0xcb_dcf5, 0.11);
    // Primary buttons and switches brighten under the pointer.
    c.contrast_hover = Color::srgb(0xff_ffff).alpha(0.10);
    c.contrast_pressed = Color::srgb(INK).alpha(0.22);
    c.knob = Color::srgb(PAPER);
    c.knob_on = Color::srgb(PAPER);
    c.info.bg = Color::srgb(0x12_1f45);
    c.info.fg = Color::srgb(SKY);
    c.info.border = Color::srgb(0x27_55b1);
    c.info.icon = Color::srgb(SKY);
    c.surface_base = Color::srgb(0x14_1a29);
    c.surface_weak = Color::srgb(0x1e_273b);
    c.surface_raised = Color::srgb(0x13_1825);
    c.surface_raised_base = Color::srgb(0x1a_2235);
    c.surface_raised_hover = Color::srgb(0x20_2a42);
    c.surface_float = Color::srgb(0x0d_111c);
    c.border_weak = Color::srgb(0x20_2940);
    c.border_hover = Color::srgb(0x4a_566f);
    c.border_active = Color::srgb(0x56_637f);
    c.border_disabled = Color::srgb(0x37_4054);
    c.text_strong = Color::srgb(PAPER);
    c.text_weak = Color::srgb(0x86_90a3);
    c.text_invert_strong = Color::srgb(PAPER);
    c.icon_weaker = Color::srgb(0xab_b4c4);
    c.std_border = Color::srgb(0x40_4a60);
    c.std_icon = Color::srgb(0x86_90a3);
    c.std_icon_invert = ground;
    c.std_icon_strong = Color::srgb(PAPER);
    c.std_text = Color::srgb(0xab_b4c4);
    kit.blend_over = Some(ground);
}

fn paint_light(kit: &mut Kit) {
    let ground = Color::srgb(LIGHT_GROUND);
    let over = |rgb: u32, alpha: f32| rune::theme::for_blend(Color::srgb(rgb).alpha(alpha), ground);
    let c = &mut kit.c;
    c.page = Color::srgb(PAPER);
    c.bg_deep = Color::srgb(PAPER);
    c.bg_base = ground;
    c.layer_01 = Color::srgb(0xf4_f5f0);
    c.layer_02 = Color::srgb(0xeb_ede8);
    c.layer_03 = Color::srgb(0xe2_e6e6);
    c.layer_04 = Color::srgb(0xc6_cdd6);
    c.bg_inverse = Color::srgb(INK);
    c.bg_contrast = Color::srgb(COBALT);
    c.bg_button_neutral = Color::srgb(0xff_ffff);
    c.bg_icon_button_contrast = Color::srgb(NAVY);
    c.bg_accent = Color::srgb(COBALT);
    c.text_base = Color::srgb(INK);
    c.text_muted = Color::srgb(0x4a_5366);
    c.text_faint = Color::srgb(0x62_6b7d);
    c.text_inverse = ground;
    c.text_accent = Color::srgb(COBALT);
    c.icon_base = Color::srgb(0x2c_3444);
    c.icon_muted = Color::srgb(0x6b_7588);
    c.icon_faint = Color::srgb(0xa2_abb9);
    c.icon_inverse = ground;
    c.icon_accent = Color::srgb(COBALT);
    c.border_muted = over(NAVY, 0.10);
    c.border_base = over(NAVY, 0.13);
    c.border_strong = over(NAVY, 0.24);
    c.border_focus = Color::srgb(SKY_ON_PAPER);
    c.hover = over(NAVY, 0.045);
    c.pressed = over(NAVY, 0.09);
    c.info.bg = Color::srgb(0xe6_edf8);
    c.info.fg = Color::srgb(COBALT);
    c.info.border = Color::srgb(0xb9_cdec);
    c.info.icon = Color::srgb(COBALT);
    // The kit's amber and green are too pale for text on a light ground.
    c.warning.fg = Color::srgb(0x80_5711);
    c.success.fg = Color::srgb(0x14_7336);
    c.surface_base = Color::srgb(0xf4_f5f0);
    c.surface_weak = Color::srgb(0xe2_e5e2);
    c.surface_raised_base = Color::srgb(0xf0_f1ec);
    c.surface_raised_hover = Color::srgb(0xe8_ebe8);
    c.surface_float = Color::srgb(INK);
    c.border_weak = Color::srgb(0xdc_e0e0);
    c.border_hover = Color::srgb(0xa9_b3c2);
    c.border_active = Color::srgb(0x97_a3b5);
    c.border_disabled = Color::srgb(0xc8_ced6);
    c.text_strong = Color::srgb(INK);
    c.text_weak = Color::srgb(0x62_6b7d);
    c.icon_weaker = Color::srgb(0x4a_5366);
    c.std_border = Color::srgb(0xb8_c0cb);
    c.std_icon = Color::srgb(0x6b_7588);
    c.std_icon_strong = Color::srgb(INK);
    c.std_text = Color::srgb(0x4a_5366);
    kit.blend_over = Some(ground);
    // The primary button's edge was drawn for a black button.
    for shadow in &mut kit.elevation.button_contrast {
        if !shadow.inset && shadow.blur == 0.0 && shadow.spread > 0.0 {
            shadow.color = Color::srgb(0x18_3c8c);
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
            let c = &oolha(dark).c;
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
            let c = &oolha(dark).c;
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
            let c = &oolha(dark).c;
            let (danger, warning, success) = (c.danger.fg, c.warning.fg, c.success.fg);
            assert!(danger.r > danger.g && danger.r > danger.b, "red");
            assert!(warning.r > warning.g && warning.g > warning.b, "amber");
            assert!(success.g > success.r && success.g > success.b, "green");
            for state in [&c.danger, &c.warning, &c.success, &c.info] {
                let ratio = contrast(state.fg, state.bg);
                assert!(ratio >= 4.5, "a badge, dark {dark}: {ratio:.2}");
            }
        }
    }
}
