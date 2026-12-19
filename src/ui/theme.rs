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
    pub warning: Rgba,
    pub text: Rgba,
    pub accent: Rgba,
    pub track: Rgba,
    pub subtle: Rgba,
    pub hover: Rgba,
    pub pressed: Rgba,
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
            theme.colors.muted_foreground = palette.muted.into();
            theme.colors.input = palette.line.into();
            theme.colors.border = palette.line.into();
            theme.colors.caret = palette.accent.into();
            theme.colors.ring = palette.accent.into();
            theme.colors.primary = palette.accent.into();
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
                background: rgb(0x191d1c),
                card: rgb(0x242b28),
                line: rgb(0x39433e),
                muted: rgb(0xabb9b2),
                on_accent: rgb(0x092a20),
                warning: rgb(0xffb499),
                text: rgb(0xf1f4f0),
                accent: rgb(0x83daba),
                track: rgb(0x687871),
                subtle: rgb(0xffffff).alpha(0.04),
                hover: rgb(0xffffff).alpha(0.05),
                pressed: rgb(0xffffff).alpha(0.08),
            }
        } else {
            Palette {
                background: rgb(0xfafaf7),
                card: rgb(0xffffff),
                line: rgb(0xdce2dd),
                muted: rgb(0x59655f),
                on_accent: rgb(0xffffff),
                warning: rgb(0xa1301e),
                text: rgb(0x191f1c),
                accent: rgb(0x11664e),
                track: rgb(0x7b8982),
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
