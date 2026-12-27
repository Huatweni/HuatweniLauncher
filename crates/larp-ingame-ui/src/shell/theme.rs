//! Recolor the finished overlay once, including glass, text and gradient stops.
//! The launcher is a separate Cargo workspace. Share only its data module.
#[path = "../../../../launcher/crates/larp-settings/src/theme.rs"]
#[allow(dead_code)]
mod shared;

use crate::prewarm;
use larp_ui::theme::{Rgba, vd};
use shared::Palette;
use std::sync::LazyLock;

pub(super) fn current() -> &'static Palette {
    static ACTIVE: LazyLock<Palette> = LazyLock::new(|| {
        let id = std::env::var("LARP_UI_THEME").unwrap_or_default();
        let base = shared::palette(&id);
        std::env::var("LARP_UI_PALETTE").ok()
            .and_then(|text| shared::parse_theme_file(&text, base).ok())
            .filter(|p| p.id.eq_ignore_ascii_case(&id))
            .unwrap_or(*base)
    });
    &ACTIVE
}

/// The chosen theme for pictures that are not painted with tokens.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub bg: [u8; 3],
    pub surface: [u8; 3],
    pub raised: [u8; 3],
    pub border: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub accent: [u8; 3],
    pub on_accent: [u8; 3],
    pub good: [u8; 3],
    pub warn: [u8; 3],
}

impl Colors {
    pub fn chosen() -> Self {
        let p = current();
        let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8];
        let light = on_light(p);
        Self {
            bg: rgb(p.bg),
            surface: rgb(p.surface),
            raised: rgb(p.raised),
            border: rgb(p.border),
            text: rgb(p.text),
            muted: rgb(p.muted),
            accent: rgb(p.accent),
            on_accent: rgb(p.on_accent),
            good: rgb(if light { 0x006746 } else { 0x5be49b }),
            warn: rgb(if light { 0x844700 } else { 0xffb454 }),
        }
    }
}

/// Whether the page is light and its letters dark.
pub(super) fn on_light(p: &Palette) -> bool {
    Rgba::hex(p.bg).relative_luminance() > 0.4
}

pub(super) fn map(color: Rgba, p: &Palette, boot: bool) -> Rgba {
    use vd::*;
    let light = p.id == "light";
    // The launcher's own look: its colours for good, careful and bad.
    if p.id == "graphite" {
        let own = match color.with_alpha(255) {
            STATUS_DANGER | STATUS_DANGER_TEXT => Some(0xff5c7c),
            STATUS_WARNING => Some(0xffb454),
            STATUS_SUCCESS => Some(0x5be49b),
            _ => None,
        };
        if let Some(rgb) = own {
            return Rgba::hex(rgb).with_alpha(color.a);
        }
    }
    // The achievements' metals are light colours: dark ones on a light page.
    if on_light(p) {
        use crate::paint::*;
        let ink = match color.with_alpha(255) {
            ACH_GOLD | ACH_GOLD_LIGHT | ACH_GOLD_DEEP => Some(0x7a5200),
            ACH_EMERALD => Some(0x006746),
            ACH_SILVER => Some(0x566170),
            c if c == ACH_GRAPHITE.with_alpha(255) => Some(p.raised),
            _ => None,
        };
        if let Some(rgb) = ink {
            return Rgba::hex(rgb).with_alpha(color.a);
        }
    }
    let rgb = match color.with_alpha(255) {
        SURFACE_VOID => p.bg,
        SURFACE_BASE => p.surface,
        SURFACE_RAISED | SURFACE_OVERLAY | SURFACE_HOVER => p.raised,
        TEXT_PRIMARY => p.text,
        TEXT_SECONDARY | TEXT_TERTIARY => p.muted,
        TEXT_DISABLED | BORDER_HAIRLINE | BORDER_STRONG => p.border,
        BORDER_CONTROL | BORDER_CONTROL_GLASS => p.muted,
        FOCUS_RING | ACCENT_CYAN | ACCENT_SUNSET | prewarm::FILL => p.accent,
        ACCENT_MAGENTA | ACCENT_CORAL | prewarm::FILL_END => p.secondary,
        prewarm::FILL_MID => {
            // Average each channel independently.
            (p.accent & p.secondary) + (((p.accent ^ p.secondary) & 0xfefefe) >> 1)
        }
        ON_ACCENT => p.on_accent,
        STATUS_WARNING if light => 0x844700,
        STATUS_DANGER | STATUS_DANGER_TEXT if light => 0xb11b35,
        STATUS_SUCCESS if light => 0x006746,
        STATUS_INFO if light => 0x125ba8,
        STATUS_EXPERIMENTAL if light => 0x703098,
        // The boot heading floats directly over game footage without a plate.
        c if c == Rgba::hex(0xffffff) && !boot => p.text,
        c if c == prewarm::PILL_PLATE.with_alpha(255)
            || c == crate::paint::HUD_GLASS.with_alpha(255) =>
        {
            p.bg
        }
        c if c == Rgba::hex(0xbff7f1) || c == Rgba::hex(0x7ff5e8) => p.accent,
        _ => return color,
    };
    Rgba::hex(rgb).with_alpha(color.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_ui::theme::contrast_ratio;

    fn verify(id: &str) {
        let p = shared::palette(id);
        assert_eq!(p.id, id);
        let themed = |c| map(c, p, false);
        assert_eq!(
            themed(crate::paint::HUD_GLASS),
            Rgba::hex(p.bg).with_alpha(252)
        );
        assert_eq!(themed(vd::FOCUS_FILL), Rgba::hex(p.accent).with_alpha(26));
        assert_eq!(map(prewarm::FILL, p, true), Rgba::hex(p.accent));
        assert_eq!(map(prewarm::HEADING_INK, p, true), prewarm::HEADING_INK);
        for bg in [vd::SURFACE_VOID, vd::SURFACE_BASE, vd::SURFACE_RAISED] {
            for fg in [vd::TEXT_PRIMARY, vd::TEXT_SECONDARY] {
                assert!(contrast_ratio(themed(fg), themed(bg)) >= 4.5);
            }
        }
        assert!(contrast_ratio(themed(vd::ON_ACCENT), themed(vd::ACCENT_CYAN)) >= 4.5);
    }
    macro_rules! cases {
        ($($id:ident),*) => { $(#[test] fn $id() {verify(stringify!($id));})* }
    }
    cases!(graphite, light, mono, neon, sunset, ocean, candy);
    #[test]
    fn unknown_uses_graphite() {
        assert_eq!(shared::palette("unknown").id, "graphite");
    }
}
