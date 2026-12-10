//! Separate dock widget for the r4 RuANIMATOR surface.
//!
//! This deliberately does not reuse or replace the upstream clip editor's
//! `clip_editor` capability or placement. The r4 property-track evaluator is
//! present in `part_tracks`; its editing, timeline, undo and persistence wiring
//! is still incomplete and is called out in this panel rather than implied.

use std::any::Any;

use egui::Ui;

use crate::plugin_host::native::{
    NativeHostCtx, NativePlugin, NativePluginEntry, NativePluginMeta, NativeWidgetSpec,
};

pub const PLUGIN_ID: &str = "rustudio_RuAnimatorR4";
pub const CAPABILITY: &str = "ru_animator_r4";
pub const PLACEMENT_KEY: &str = "ru_animator";

const META: NativePluginMeta = NativePluginMeta {
    id: PLUGIN_ID,
    display_name: "RuANIMATOR",
    description: "Dedicated r4 RuANIMATOR dock surface; separate from Animation Editor",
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
pub struct RuAnimatorPlugin;

pub fn plugin_entry() -> NativePluginEntry {
    NativePluginEntry {
        meta: META,
        factory: Box::new(|| Box::new(RuAnimatorPlugin)),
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

    fn render_widget(&mut self, ui: &mut Ui, ctx: &mut NativeHostCtx<'_>) {
        ui.heading("RuANIMATOR");
        ui.label("Painel independente do Animation Editor upstream.");
        ui.separator();
        ui.label(format!("Documento: {}", ctx.doc.title));
        ui.label(format!("Em reprodução: {}", if ctx.is_playing { "sim" } else { "não" }));
        ui.add_space(8.0);
        ui.label("Integração visível do widget r4 ativa.");
        ui.label("Ainda falta ligar edição de trilhas de propriedades à timeline, ao histórico e à serialização do clip.");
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
}
