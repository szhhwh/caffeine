use crate::i18n as tr;
use gpui::{App, Rgba, Window, WindowAppearance, rgb};
use gpui_component::{Theme, ThemeMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub background: Rgba,
    pub card: Rgba,
    pub line: Rgba,
    pub muted: Rgba,
    pub on_accent: Rgba,
    pub on_danger: Rgba,
    pub warning: Rgba,
    pub text: Rgba,
    pub accent: Rgba,
    pub track: Rgba,
    pub knob: Rgba,
    pub scrim: Rgba,
    pub subtle: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
}

impl Palette {
    pub fn primary_button(self, hover: f32, press: f32) -> Rgba {
        self.accent
            .blend(rgb(0xffffff).alpha(0.07 * hover))
            .blend(rgb(0x241207).alpha(0.14 * press))
    }

    pub fn danger_button(self, hover: f32, press: f32) -> Rgba {
        rgb(0xb43927)
            .blend(self.on_danger.alpha(0.07 * hover))
            .blend(rgb(0x240703).alpha(0.14 * press))
    }
}

impl Appearance {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::System => tr::system(),
            Self::Light => tr::light(),
            Self::Dark => tr::dark(),
        }
    }

    pub(super) fn apply(self, window: &mut Window, cx: &mut App) {
        let palette = self.palette(window.appearance());
        match self {
            Self::System => Theme::sync_system_appearance(Some(window), cx),
            Self::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
            Self::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        }
        Theme::update(cx, |theme| {
            theme.radius = gpui::px(8.);
            theme.focus_ring = false;
            theme.colors.background = palette.background.into();
            theme.colors.foreground = palette.text.into();
            theme.colors.popover = palette.card.into();
            theme.colors.popover_foreground = palette.text.into();
            theme.colors.muted = palette.card.blend(palette.subtle).into();
            theme.colors.muted_foreground = palette.muted.into();
            theme.colors.input = palette.line.into();
            theme.colors.border = palette.line.into();
            theme.colors.caret = palette.accent.into();
            theme.colors.ring = palette.accent.into();
            theme.colors.primary = palette.accent.into();
            theme.colors.primary_foreground = palette.on_accent.into();
            theme.colors.primary_hover = palette.primary_button(1., 0.).into();
            theme.colors.primary_active = palette.primary_button(1., 1.).into();
            theme.colors.accent = palette.card.blend(palette.accent.alpha(0.12)).into();
            theme.colors.accent_foreground = palette.text.into();
            theme.colors.scrollbar_thumb = palette.muted.alpha(0.4).into();
            theme.colors.scrollbar_thumb_hover = palette.muted.alpha(0.7).into();
            theme.colors.selection = palette.accent.alpha(0.22).into();
        });
    }

    pub(super) fn palette(self, system: WindowAppearance) -> Palette {
        let dark = matches!(
            system,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        if self == Self::Dark || (self == Self::System && dark) {
            Palette {
                background: rgb(0x201a17),
                card: rgb(0x2e2520),
                line: rgb(0x4b3e35),
                muted: rgb(0xc5b4a5),
                on_accent: rgb(0x341e0e),
                on_danger: rgb(0xffffff),
                warning: rgb(0xffb499),
                text: rgb(0xf9f1e8),
                accent: rgb(0xe8b882),
                track: rgb(0x867468),
                knob: rgb(0xfffaf5),
                scrim: rgb(0x100a05).alpha(0.32),
                subtle: rgb(0xffffff).alpha(0.04),
                hover: rgb(0xffffff).alpha(0.05),
                pressed: rgb(0xffffff).alpha(0.08),
            }
        } else {
            Palette {
                background: rgb(0xfcf8f3),
                card: rgb(0xfffdfa),
                line: rgb(0xe7dcd0),
                muted: rgb(0x736155),
                on_accent: rgb(0xffffff),
                on_danger: rgb(0xffffff),
                warning: rgb(0xa1301e),
                text: rgb(0x30231b),
                accent: rgb(0x8b5a2b),
                track: rgb(0x918176),
                knob: rgb(0xffffff),
                scrim: rgb(0x241207).alpha(0.14),
                subtle: rgb(0).alpha(0.03),
                hover: rgb(0).alpha(0.04),
                pressed: rgb(0).alpha(0.07),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_theme_overrides_windows() {
        let light = Appearance::Light.palette(WindowAppearance::Light).text;
        let dark = Appearance::Dark.palette(WindowAppearance::Dark).text;
        assert_ne!(light, dark);
        for (system, expected) in [
            (WindowAppearance::Light, light),
            (WindowAppearance::VibrantLight, light),
            (WindowAppearance::Dark, dark),
            (WindowAppearance::VibrantDark, dark),
        ] {
            assert_eq!(Appearance::System.palette(system).text, expected);
            assert_eq!(Appearance::Light.palette(system).text, light);
            assert_eq!(Appearance::Dark.palette(system).text, dark);
        }
    }
}
