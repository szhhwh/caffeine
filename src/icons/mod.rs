mod resources;

use crate::{automation::Trigger, i18n::Builtin};
use gpui::{AnyElement, AssetSource, IntoElement, Rgba, SharedString, Styled, Svg, img, px, svg};
use gpui_kit_assets::IconName;
pub(crate) use resources::{APP, INACTIVE};
use std::borrow::Cow;

const MARK: &str = "caffeine.svg";
const SIZE: f32 = 17.;

macro_rules! catalog {
    ($($role:ident => $name:ident),+ $(,)?) => {
        gpui_kit_assets::icon_assets!(PanelIcons, [$($name),+]);

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Icon {
            $($role),+
        }

        impl Icon {
            fn path(self) -> SharedString {
                match self {
                    $(Self::$role => IconName::$name.path()),+
                }
            }

            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$role),+];
        }
    };
}

catalog! {
    Coffee => Coffee,
    Minimize => WindowMinimize,
    Maximize => WindowMaximize,
    Restore => WindowRestore,
    Close => WindowClose,
    More => Ellipsis,
    Back => ArrowLeft,
    Expand => ChevronDown,
    Next => ChevronRight,
    MoveUp => ArrowUp,
    MoveDown => ArrowDown,
    Selected => Check,
    Refresh => RefreshCw,
    Add => Plus,
    Edit => Pencil,
    Run => Play,
    Stop => Square,
    Quit => LogOut,
    Settings => Settings2,
    Scenes => Layers,
    Tasks => ListChecks,
    Rules => Workflow,
    App => AppWindow,
    Power => Laptop,
    Battery => Battery,
    Charging => BatteryCharging,
    Display => Monitor,
    Sleep => Moon,
    Schedule => Calendar,
    Reading => BookOpen,
    Presentation => Presentation,
    Download => Download,
    CustomScene => Bookmark,
    Pinned => Pin,
}

pub(crate) fn mark() -> gpui::Img {
    img(MARK).size(px(32.)).flex_shrink_0()
}

impl Icon {
    pub(crate) fn scene(builtin: Option<Builtin>) -> Self {
        match builtin {
            Some(Builtin::Everyday) => Self::Coffee,
            Some(Builtin::Reading) => Self::Reading,
            Some(Builtin::Presentation) => Self::Presentation,
            Some(Builtin::Download) => Self::Download,
            None => Self::CustomScene,
        }
    }

    pub(crate) fn trigger(trigger: &Trigger) -> Self {
        match trigger {
            Trigger::Connected => Self::Charging,
            Trigger::Displays => Self::Display,
            Trigger::Process(_) => Self::App,
            Trigger::Schedule { .. } => Self::Schedule,
        }
    }

    pub(crate) fn chevron(color: Rgba) -> Svg {
        Self::Expand.glyph(color)
    }

    fn glyph(self, color: Rgba) -> Svg {
        let size = match self {
            Self::Minimize | Self::Maximize | Self::Restore | Self::Close => 12.,
            Self::More => 21.,
            _ => SIZE,
        };
        svg()
            .path(self.path())
            .size(px(size))
            .flex_shrink_0()
            .text_color(color)
    }

    pub(crate) fn view(self, color: Rgba) -> AnyElement {
        self.glyph(color).into_any_element()
    }
}

pub(crate) struct PanelAssets;

impl AssetSource for PanelAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if path == MARK {
            return Ok(Some(Cow::Borrowed(include_bytes!("mark.svg"))));
        }
        match PanelIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit_assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut names = gpui_kit_assets::Assets.list(path)?;
        names.extend(PanelIcons.list(path)?);
        if MARK.starts_with(path) {
            names.push(MARK.into());
        }
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_icon_is_embedded_and_renders() {
        let renderer = gpui::SvgRenderer::new(std::sync::Arc::new(PanelAssets));
        let names = PanelAssets.list("").unwrap();
        let mark = PanelAssets.load(MARK).unwrap().unwrap();
        renderer.render_single_frame(&mark, 1.).unwrap();
        for icon in Icon::ALL {
            let path = icon.path();
            assert!(names.contains(&path), "{icon:?}");
            let bytes = PanelAssets.load(&path).unwrap().unwrap();
            renderer.render_single_frame(&bytes, 1.).unwrap();
        }
    }
}
