//! The dark theme can be read and has no black. What counts are the colors after the choice of the
//! theme: a new version of the kit must not bring its own ones back.

use gpui_kit::Hsla;
use gpui_kit::component::{ActiveTheme as _, Theme};
use mrx_store::ThemeChoice;
use mrx_term::DEFAULT_BG;

use super::*;
use crate::settings;

/// As in WCAG 2.
fn light(color: Hsla) -> f32 {
    let color = color.to_rgb();
    let [r, g, b] = [color.r, color.g, color.b].map(|part| match part {
        ..=0.04045 => part / 12.92,
        _ => ((part + 0.055) / 1.055).powf(2.4),
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(one: Hsla, other: Hsla) -> f32 {
    let [one, other] = [light(one), light(other)];
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

fn grounds(theme: &Theme) -> [(&'static str, Hsla); 11] {
    let (panel, above) = (theme.colors.list, theme.background);
    [
        ("panel", panel),
        ("tabs", theme.tab_bar),
        ("active tab", theme.tab_active),
        ("dialog", above),
        ("menu", theme.popover),
        ("hover in a panel", panel.blend(theme.list_hover)),
        ("hover in a dialog", above.blend(theme.list_hover)),
        ("selected in a panel", panel.blend(theme.list_active)),
        ("selected in a dialog", above.blend(theme.list_active)),
        ("chosen in a menu", theme.accent),
        ("field", above.blend(theme.input_background())),
    ]
}

#[gpui_kit::test]
async fn the_dark_theme_is_soft_and_can_be_read(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    // Away and back, as with "Like Windows".
    for theme in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::Dark] {
        fixture.window(cx, |_, cx| {
            settings::change(cx, |settings| settings.theme = theme);
        });
    }
    fixture.window(cx, |_, cx| {
        let theme = cx.theme();
        let terminal = theme.tab_active.to_rgb();
        let terminal = [terminal.r, terminal.g, terminal.b].map(|part| (part * 255.).round() as u8);
        assert_eq!(terminal, [DEFAULT_BG.0, DEFAULT_BG.1, DEFAULT_BG.2]);
        for (name, ground) in grounds(theme) {
            // The black of the kit is at 0.003.
            assert!(light(ground) > 0.006, "{name} is black: {ground:?}");
            for (text, color) in [
                ("text", theme.foreground),
                ("weak text", theme.muted_foreground),
                ("problem", theme.danger),
                ("warning", theme.warning),
                ("current", theme.link),
            ] {
                let contrast = contrast(color, ground);
                assert!(contrast >= 4.5, "{text} on {name}: {contrast}");
            }
        }
        for (name, text, ground) in [
            ("menu", theme.popover_foreground, theme.popover),
            ("chosen", theme.accent_foreground, theme.accent),
            ("tab", theme.tab_foreground, theme.tab_bar),
            (
                "tab that waits",
                theme.tab_foreground,
                theme.tab_bar.blend(theme.warning.opacity(0.2)),
            ),
            ("active tab", theme.tab_active_foreground, theme.tab_active),
            (
                "button",
                theme.button_foreground,
                theme.background.blend(theme.button),
            ),
            ("second button", theme.secondary_foreground, theme.secondary),
            ("main button", theme.primary_foreground, theme.primary),
        ] {
            let contrast = contrast(text, ground);
            assert!(contrast >= 4.5, "{name}: {contrast}");
        }
        // Each can be told from the other ones.
        let panel = grounds(theme);
        let (panel, hover, selected) = (panel[0].1, panel[5].1, panel[7].1);
        for (one, other) in [(panel, hover), (panel, selected), (hover, selected)] {
            assert!(one.to_rgb() != other.to_rgb());
        }
    });
}
