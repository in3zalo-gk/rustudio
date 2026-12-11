//! Separate dock widget hosting an independent RuANIMATOR r4 Part Attacher.
//!
//! This utility does not redirect to or replace the native Animation Editor.

use std::any::Any;

use egui::Ui;

use crate::anim_editor::part_attacher::PartAttacher;

use crate::plugin_host::native::{
    NativeHostCtx, NativePlugin, NativePluginEntry, NativePluginMeta, NativeWidgetSpec,
};

pub const PLUGIN_ID: &str = "rustudio_RuAnimatorR4";
pub const CAPABILITY: &str = "ru_animator_r4";
pub const PLACEMENT_KEY: &str = "ru_animator";

const META: NativePluginMeta = NativePluginMeta {
    id: PLUGIN_ID,
    display_name: "RuANIMATOR",
    description: "Independent r4 Part Attacher for selected BaseParts; separate from Animation Editor",
    builtin_tool: None,
    capability: Some(CAPABILITY),
    widget: Some(NativeWidgetSpec {
        id: "RuANIMATOR",
        title: "RuANIMATOR",
        placement_key: Some(PLACEMENT_KEY),
        dock_state: "Right",
        float_size: [720.0, 300.0],
    }),
    has_bottom_bar: false,
};

#[derive(Default)]
pub struct RuAnimatorPlugin {
    part_attacher: PartAttacher,
}

pub fn plugin_entry() -> NativePluginEntry {
    NativePluginEntry {
        meta: META,
        factory: Box::new(|| Box::new(RuAnimatorPlugin::default())),
    }
}

impl NativePlugin for RuAnimatorPlugin {
    fn meta(&self) -> NativePluginMeta {
        META
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn widget_open_by_default(&self) -> bool {
        true
    }

    fn on_place_changed(&mut self, _ctx: &mut NativeHostCtx<'_>) {
        // Instance refs are document-local and may be reused in the next place.
        // Drop selections and any success/error message from the old document.
        self.part_attacher = PartAttacher::default();
    }

    fn render_widget(&mut self, ui: &mut Ui, ctx: &mut NativeHostCtx<'_>) {
        ui.label(format!("Documento: {}", ctx.doc.title));
        self.part_attacher.render(ui, ctx.doc, ctx.is_playing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_a_dedicated_registration_and_dock_placement() {
        let entry = plugin_entry();
        assert_eq!(entry.meta.id, PLUGIN_ID);
        assert_ne!(entry.meta.capability, Some(crate::anim_editor::host::CAPABILITY));
        assert_eq!(entry.meta.widget.unwrap().placement_key, Some(PLACEMENT_KEY));
        assert_ne!(PLACEMENT_KEY, "clip_editor");
    }

    #[test]
    fn place_change_lifecycle_hook_is_safe_for_a_fresh_document() {
        let mut plugin = RuAnimatorPlugin::default();
        let mut doc = rustudio_core::doc::Document::new_place();
        let mut cam = rustudio_render::camera::Camera::default();
        let mut requests = Vec::new();
        let mut ctx = NativeHostCtx {
            doc: &mut doc,
            cam: &mut cam,
            is_playing: false,
            play_side: None,
            interactive: false,
            requests: &mut requests,
        };

        plugin.on_place_changed(&mut ctx);
        assert_eq!(plugin.meta().id, PLUGIN_ID);
    }
}
