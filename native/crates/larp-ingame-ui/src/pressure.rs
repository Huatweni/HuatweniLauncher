use crate::look::{card, progress, ty};
use larp_ui::{primitives::Rect, theme::vd, views::Painter};

pub(super) fn draw(p: &mut Painter, levels: [u8; 2], split: bool) {
    let count = if split { 2 } else { 1 };
    let x = ((p.full_w() - 246.) * 0.5).round();
    let height = 16. + 44. * count as f32;
    let y = p.full_h() - height - 90.;
    card(p, Rect::new(x, y, 246., height));
    for (i, level) in levels.into_iter().take(count).enumerate() {
        let mid = y + 22. + 44. * i as f32;
        let name = if split {
            ["Left trigger", "Right trigger"][i]
        } else {
            "Trigger pressure"
        };
        p.text_left_mid(name, x + 16., mid, ty::BUTTON, vd::TEXT_PRIMARY, false);
        p.text_right_mid(
            &format!("{level}%"),
            x + 230.,
            mid,
            ty::BUTTON,
            vd::TEXT_PRIMARY,
            false,
        );
        progress(
            p,
            Rect::new(x + 16., mid + 14., 214., 6.),
            level as f32 / 100.,
        );
    }
}
