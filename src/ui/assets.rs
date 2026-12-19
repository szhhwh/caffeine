use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

gpui_kit_assets::icon_assets!(
    ExtraIcons,
    [
        Layers,
        AppWindow,
        ListChecks,
        Workflow,
        LogOut,
        Pencil,
        Monitor,
        Laptop,
        Presentation,
        Download,
        Coffee,
        Bookmark,
        Pin,
    ]
);

pub(super) struct PanelAssets;

impl AssetSource for PanelAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit_assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut names = gpui_kit_assets::Assets.list(path)?;
        names.extend(ExtraIcons.list(path)?);
        Ok(names)
    }
}
