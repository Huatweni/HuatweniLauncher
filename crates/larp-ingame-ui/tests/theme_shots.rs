use larp_ingame_ui::showcase::frames;
use larp_ui::primitives::OutputSpec;
use larp_ui::raster::{Image, render};
use larp_ui::shade::UiParams;
use larp_ui::text::{ATLAS_SIZE, TextSystem};

#[test]
fn hud_and_settings_render_over_gameplay() {
    let (width, height) = (1280, 720);
    let backdrop = Image {
        width,
        height,
        rgba: [61, 85, 99, 255].repeat((width * height) as usize),
    };
    let mut text = TextSystem::new();
    let states = frames(OutputSpec::new(width, height, 1), &mut text).unwrap();
    for (index, file) in [(1, "hud-preview.png"), (4, "menu-preview.png")] {
        let image = render(
            &states[index].1,
            &backdrop,
            text.atlas().pixels(),
            ATLAS_SIZE,
            UiParams::default(),
        );
        let changed = image
            .rgba
            .chunks_exact(4)
            .filter(|pixel| *pixel != [61, 85, 99, 255])
            .count();
        assert!(changed > 1000, "{file}: missing overlay");
        if let Some(dir) = std::env::var_os("LARP_UI_PREVIEW_DIR") {
            larp_ui::soft::write_png(&image, &std::path::PathBuf::from(dir).join(file)).unwrap();
        }
    }
}

/// Every state of the showcase as a picture (`LARP_UI_PREVIEW_DIR`; nothing without it).
#[test]
fn pictures_of_every_state() {
    let Some(dir) = std::env::var_os("LARP_UI_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    for (width, height) in [(1920, 1080), (2560, 1440)] {
        let backdrop = Image { width, height, rgba: [61, 85, 99, 255].repeat((width * height) as usize) };
        let mut text = TextSystem::new();
        for (name, packet) in frames(OutputSpec::new(width, height, 1), &mut text).unwrap() {
            let image = render(&packet, &backdrop, text.atlas().pixels(), ATLAS_SIZE, UiParams::default());
            let file = format!("state-{height}-{}.png", name.trim_end_matches(".png"));
            larp_ui::soft::write_png(&image, &dir.join(file)).unwrap();
        }
    }
}

/// The achievements page with a notice over it (`LARP_UI_PREVIEW_DIR`; nothing without it).
#[test]
fn pictures_of_achievements() {
    use larp_ingame_ui::achievements::{
        AchievementNotice, AchievementRowView, AchievementTier, AchievementsSnapshot,
    };
    use larp_ingame_ui::line::Line;
    use larp_ingame_ui::settings::Settings;
    use larp_ingame_ui::shell::OverlayShell;
    use larp_ingame_ui::showcase::RecordingHost;
    use larp_ingame_ui::host::OverlayHost;
    use larp_ui::primitives::FramePacket;

    let Some(dir) = std::env::var_os("LARP_UI_PREVIEW_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let mut snap = AchievementsSnapshot::default();
    snap.settings.enabled = true;
    (snap.unlocked_base, snap.total_base) = (2, 54);
    (snap.earned_gamerscore, snap.total_gamerscore) = (50, 1000);
    let rows = [
        ("First steps", "Finish the first mission.", 10, AchievementTier::Bronze, 100, "2026-12-17"),
        ("Daredevil Circuit", "Complete all 250 stunt challenges.", 40, AchievementTier::Silver, 100, "2026-12-19"),
        ("Long way round", "Drive the whole coast in one go.", 60, AchievementTier::Gold, 45, ""),
        ("Night shift", "Stay awake for three nights.", 20, AchievementTier::Bronze, 0, ""),
        ("Everything", "Unlock every other achievement.", 0, AchievementTier::Mythic, 4, ""),
    ];
    for (i, (title, about, gamerscore, tier, percent, date)) in rows.into_iter().enumerate() {
        snap.rows[i] = AchievementRowView {
            id: i as u32 + 1,
            title: Line::format(format_args!("{title}")),
            description: Line::format(format_args!("{about}")),
            gamerscore,
            tier,
            percent,
            max_value: 100,
            unlocked_date: Line::format(format_args!("{date}")),
            ..AchievementRowView::default()
        };
    }
    snap.len = 5;
    let mut host = RecordingHost { achievements: Some(snap), ..RecordingHost::default() };
    for (width, height) in [(1920, 1080), (2560, 1440)] {
        let backdrop = Image { width, height, rgba: [61, 85, 99, 255].repeat((width * height) as usize) };
        let mut text = TextSystem::new();
        let mut shell = OverlayShell::new(Settings::defaults(), host.current_display_info(), 0.0);
        shell.adopt_timing(&host);
        shell.open_achievements_tab(0.1, &host);
        shell.push_achievement_toast(
            AchievementNotice {
                id: 2,
                title: Line::format(format_args!("Daredevil Circuit")),
                subtitle: Line::format(format_args!("Achievement Unlocked · 40G")),
                gamerscore: 40,
                tier: AchievementTier::Silver,
                ..AchievementNotice::default()
            },
            0.1,
        );
        let mut packet = FramePacket::with_capacity();
        for i in 1..=60u64 {
            shell.tick(0.1 + i as f64 / 60.0, &mut host);
            shell.build(&mut packet, &mut text, OutputSpec::new(width, height, 1), i).unwrap();
        }
        let image = render(&packet, &backdrop, text.atlas().pixels(), ATLAS_SIZE, UiParams::default());
        larp_ui::soft::write_png(&image, &dir.join(format!("achievements-{height}.png"))).unwrap();
    }
}
