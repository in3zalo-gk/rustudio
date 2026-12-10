//! Standalone Part Attacher utility adapted from RuANIMATOR r4.
//!
//! Upstream source: https://github.com/GoyDevv/Rustudio-Android/blob/664f91174efbf2dfcb475ca4051718faa1a9a05c/src/anim_editor.rs
//! The attach workflow follows upstream's Part Attacher (Motor6D / WeldConstraint
//! with preserved offset); this native-host adaptation is independently scoped.
//! Distributed under the repository's GPL-3.0-only license.

use egui::{ComboBox, Ui};
use rbx_dom_weak::{
    types::{Ref, Variant},
    InstanceBuilder,
};
use rustudio_core::{
    doc::{self, Document},
    math::Xform,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum JointKind {
    #[default]
    Motor6D,
    WeldConstraint,
}

#[derive(Default)]
pub struct PartAttacher {
    target: Option<Ref>,
    source: Option<Ref>,
    joint_kind: JointKind,
    status: Option<String>,
}

impl PartAttacher {
    pub fn render(&mut self, ui: &mut Ui, document: &mut Document, is_playing: bool) {
        ui.heading("Part Attacher");
        ui.label("Conecta duas BaseParts selecionadas com uma junta real no documento.");
        ui.label("Motor6D mantém o offset e permite animação; WeldConstraint mantém uma ligação rígida.");
        ui.separator();

        if is_playing {
            ui.label("Pare a simulação para alterar a estrutura do documento.");
            return;
        }

        let selected_parts = selected_base_parts(document);
        if selected_parts.is_empty() {
            self.target = None;
            self.source = None;
            ui.label("Selecione duas BaseParts no Explorer ou viewport para escolher alvo e peça.");
            return;
        }

        if self.target.is_none_or(|r| !selected_parts.contains(&r)) {
            self.target = selected_parts.first().copied();
        }
        if self.source.is_none_or(|r| !selected_parts.contains(&r) || Some(r) == self.target) {
            self.source = selected_parts.iter().copied().find(|r| Some(*r) != self.target);
        }

        ui.horizontal(|ui| {
            ui.label("Alvo / Part0:");
            ComboBox::from_id_salt("ruanimator_part_attacher_target")
                .selected_text(part_label(document, self.target))
                .show_ui(ui, |ui| {
                    for &part in &selected_parts {
                        ui.selectable_value(&mut self.target, Some(part), part_label(document, Some(part)));
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("Peça / Part1:");
            ComboBox::from_id_salt("ruanimator_part_attacher_source")
                .selected_text(part_label(document, self.source))
                .show_ui(ui, |ui| {
                    for &part in &selected_parts {
                        ui.selectable_value(&mut self.source, Some(part), part_label(document, Some(part)));
                    }
                });
        });

        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.joint_kind, JointKind::Motor6D, "Motor6D (animável)");
            ui.selectable_value(&mut self.joint_kind, JointKind::WeldConstraint, "WeldConstraint (rígida)");
        });

        let target = self.target.filter(|r| selected_parts.contains(r));
        let source = self.source.filter(|r| selected_parts.contains(r));
        let can_attach = target.is_some() && source.is_some() && target != source;
        if ui.add_enabled(can_attach, egui::Button::new("Conectar peças")).clicked() {
            if let (Some(target), Some(source)) = (target, source) {
                self.status = Some(match attach_parts(document, target, source, self.joint_kind) {
                    Ok(joint) => {
                        let name = document.dom.get_by_ref(joint).map(|i| i.name.clone()).unwrap_or_default();
                        format!("Junta criada: {name}.")
                    }
                    Err(error) => format!("Não foi possível conectar: {error}"),
                });
            }
        }

        if let Some(status) = &self.status {
            ui.separator();
            ui.label(status);
        }
    }
}

fn selected_base_parts(document: &Document) -> Vec<Ref> {
    let mut parts = Vec::new();
    for &selected in &document.selection {
        if !document.exists(selected) {
            continue;
        }
        let refs = document.subtree(selected);
        for part in refs {
            if document.dom.get_by_ref(part).is_some_and(|instance| doc::is_a(&instance.class, "BasePart"))
                && !parts.contains(&part)
            {
                parts.push(part);
            }
        }
    }
    parts
}

fn part_label(document: &Document, part: Option<Ref>) -> String {
    part.and_then(|r| document.dom.get_by_ref(r))
        .map(|instance| format!("{} ({})", instance.name, instance.class))
        .unwrap_or_else(|| "Selecione uma BasePart".to_owned())
}

fn attach_parts(document: &mut Document, target: Ref, source: Ref, kind: JointKind) -> Result<Ref, String> {
    if target == source {
        return Err("alvo e peça precisam ser diferentes".to_owned());
    }
    let is_base_part = |r| {
        document
            .dom
            .get_by_ref(r)
            .is_some_and(|instance| doc::is_a(&instance.class, "BasePart"))
    };
    if !document.exists(target) || !document.exists(source) || !is_base_part(target) || !is_base_part(source) {
        return Err("alvo e peça precisam existir e ser BaseParts".to_owned());
    }
    if document.is_ancestor(target, source) || document.is_ancestor(source, target) {
        return Err("não é possível conectar partes em uma relação ancestral".to_owned());
    }
    let already_connected = document
        .subtree(document.dom.root_ref())
        .into_iter()
        .any(|joint| {
            document
                .class_of(joint)
                .is_some_and(|class| rustudio_core::body::is_rigid_joint(&class))
                && rustudio_core::body::joint_parts(document, joint).is_some_and(|(part0, part1)| {
                    (part0 == target && part1 == source) || (part0 == source && part1 == target)
                })
        });
    if already_connected {
        return Err("essas peças já estão conectadas".to_owned());
    }

    let target_instance = document.dom.get_by_ref(target).expect("validated target");
    let source_instance = document.dom.get_by_ref(source).expect("validated source");
    let target_name = target_instance.name.clone();
    let source_name = source_instance.name.clone();
    let parent = target;
    let builder = match kind {
        JointKind::Motor6D => {
            let target_world = doc::xform_of(document, target)
                .ok_or_else(|| "alvo sem CFrame válido".to_owned())?;
            let source_world = doc::xform_of(document, source)
                .ok_or_else(|| "peça sem CFrame válido".to_owned())?;
            let c0 = relative_offset(&target_world, &source_world);
            let identity = Xform { pos: glam::Vec3::ZERO, rot: glam::Mat3::IDENTITY };
            InstanceBuilder::new("Motor6D")
                .with_name(format!("{target_name}_{source_name}"))
                .with_property("Part0", Variant::Ref(target))
                .with_property("Part1", Variant::Ref(source))
                .with_property("C0", Variant::CFrame(c0.to_cframe()))
                .with_property("C1", Variant::CFrame(identity.to_cframe()))
        }
        JointKind::WeldConstraint => InstanceBuilder::new("WeldConstraint")
            .with_name(format!("Weld_{source_name}"))
            .with_property("Part0", Variant::Ref(target))
            .with_property("Part1", Variant::Ref(source)),
    };
    Ok(document.insert(parent, builder))
}

fn relative_offset(target_world: &Xform, source_world: &Xform) -> Xform {
    target_world.to_local(source_world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat3, Vec3};

    #[test]
    fn motor_offset_preserves_initial_relative_pose() {
        let target = Xform { pos: Vec3::new(3.0, 1.0, -2.0), rot: Mat3::IDENTITY };
        let source = Xform { pos: Vec3::new(3.0, 4.0, 2.0), rot: Mat3::IDENTITY };
        let c0 = relative_offset(&target, &source);
        assert_eq!(c0.pos, Vec3::new(0.0, 3.0, 4.0));
        assert_eq!(c0.rot, Mat3::IDENTITY);
    }

    #[test]
    fn motor6d_insertion_links_selected_parts() {
        let mut document = Document::new_place();
        let workspace = document.workspace().expect("new place has Workspace");
        let cframe = Variant::CFrame(rbx_dom_weak::types::CFrame::identity());
        let target = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("Target")
                .with_property("CFrame", cframe.clone()),
        );
        let source = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("Source")
                .with_property("CFrame", cframe),
        );

        let joint = attach_parts(&mut document, target, source, JointKind::Motor6D)
            .expect("valid selected parts should connect");
        assert_eq!(document.class_of(joint).as_deref(), Some("Motor6D"));
        assert_eq!(rustudio_core::body::joint_parts(&document, joint), Some((target, source)));
        assert!(attach_parts(&mut document, target, source, JointKind::Motor6D).is_err());
    }
}
