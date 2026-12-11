//! Standalone Part Attacher utility adapted from RuANIMATOR r4.
//!
//! Upstream source: https://github.com/GoyDevv/Rustudio-Android/blob/664f91174efbf2dfcb475ca4051718faa1a9a05c/src/anim_editor.rs
//! The attach workflow follows upstream's Part Attacher (Motor6D / WeldConstraint
//! with preserved offset); this native-host adaptation is independently scoped.
//! Distributed under the repository's GPL-3.0-only license.

use egui::{ComboBox, Ui};
use rbx_dom_weak::{
    types::{Ref, Variant},
    ustr, InstanceBuilder,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum OffsetMode {
    #[default]
    KeepCurrentOffset,
    SnapToLimbGrip,
}

#[derive(Default)]
pub struct PartAttacher {
    target: Option<Ref>,
    source: Option<Ref>,
    joint_kind: JointKind,
    offset_mode: OffsetMode,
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
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.offset_mode, OffsetMode::KeepCurrentOffset, "Manter offset atual");
            ui.selectable_value(&mut self.offset_mode, OffsetMode::SnapToLimbGrip, "Alinhar ao grip do membro");
        });

        let target = self.target.filter(|r| selected_parts.contains(r));
        let source = self.source.filter(|r| selected_parts.contains(r));
        let can_attach = target.is_some() && source.is_some() && target != source;
        if ui.add_enabled(can_attach, egui::Button::new("Conectar peças")).clicked() {
            if let (Some(target), Some(source)) = (target, source) {
                self.status = Some(match attach_parts(document, target, source, self.joint_kind, self.offset_mode) {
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

fn attach_parts(document: &mut Document, target: Ref, source: Ref, kind: JointKind, offset_mode: OffsetMode) -> Result<Ref, String> {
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

    let target_name = document.dom.get_by_ref(target).expect("validated target").name.clone();
    let source_name = document.dom.get_by_ref(source).expect("validated source").name.clone();
    let motor_offsets = match (kind, offset_mode) {
        (_, OffsetMode::SnapToLimbGrip) => {
            let target_world = doc::xform_of(document, target).ok_or_else(|| "alvo sem CFrame válido".to_owned())?;
            let source_world = doc::xform_of(document, source).ok_or_else(|| "peça sem CFrame válido".to_owned())?;
            let (target_grip, source_grip) = limb_grip_offsets(document, target, source, &target_name);
            let moving_parts: Vec<_> = document
                .subtree(source)
                .into_iter()
                .filter(|&part| document.class_of(part).is_some_and(|class| doc::is_a(&class, "BasePart")))
                .collect();
            let breaks_existing_joint = document
                .subtree(document.dom.root_ref())
                .into_iter()
                .filter(|&joint| document.class_of(joint).is_some_and(|class| rustudio_core::body::is_rigid_joint(&class)))
                .filter_map(|joint| rustudio_core::body::joint_parts(document, joint))
                .any(|(part0, part1)| moving_parts.contains(&part0) != moving_parts.contains(&part1));
            if breaks_existing_joint {
                return Err("a peça contém uma junta com outra parte; desconecte-a antes de alinhar".to_owned());
            }
            let desired_source_world = xform_mul(&xform_mul(&target_world, &target_grip), &source_grip.inverse());
            let mut changes = Vec::new();
            for part in moving_parts {
                let world = doc::xform_of(document, part)
                    .ok_or_else(|| "uma BasePart da peça não tem CFrame válido".to_owned())?;
                let snapped = snap_about(&source_world, &desired_source_world, &world);
                changes.push((part, ustr("CFrame"), Variant::CFrame(snapped.to_cframe())));
            }
            document.set_props("Snap Part to Limb", changes, None);
            Some((target_grip, source_grip))
        }
        (JointKind::Motor6D, OffsetMode::KeepCurrentOffset) => {
            let target_world = doc::xform_of(document, target).ok_or_else(|| "alvo sem CFrame válido".to_owned())?;
            let source_world = doc::xform_of(document, source).ok_or_else(|| "peça sem CFrame válido".to_owned())?;
            Some((relative_offset(&target_world, &source_world), Xform { pos: glam::Vec3::ZERO, rot: glam::Mat3::IDENTITY }))
        }
        (JointKind::WeldConstraint, OffsetMode::KeepCurrentOffset) => None,
    };
    let builder = match kind {
        JointKind::Motor6D => {
            let (c0, c1) = motor_offsets.expect("Motor6D always has offsets");
            InstanceBuilder::new("Motor6D")
                .with_name(format!("{target_name}_{source_name}"))
                .with_property("Part0", Variant::Ref(target))
                .with_property("Part1", Variant::Ref(source))
                .with_property("C0", Variant::CFrame(c0.to_cframe()))
                .with_property("C1", Variant::CFrame(c1.to_cframe()))
        }
        JointKind::WeldConstraint => InstanceBuilder::new("WeldConstraint")
            .with_name(format!("Weld_{source_name}"))
            .with_property("Part0", Variant::Ref(target))
            .with_property("Part1", Variant::Ref(source)),
    };
    Ok(document.insert(target, builder))
}

fn relative_offset(target_world: &Xform, source_world: &Xform) -> Xform {
    target_world.to_local(source_world)
}

fn xform_mul(a: &Xform, b: &Xform) -> Xform {
    Xform { pos: a.apply(b.pos), rot: a.rot * b.rot }
}

fn snap_about(source: &Xform, desired: &Xform, part: &Xform) -> Xform {
    let delta_rot = desired.rot * source.rot.transpose();
    Xform {
        pos: desired.pos + delta_rot * (part.pos - source.pos),
        rot: delta_rot * part.rot,
    }
}

fn limb_grip_offsets(document: &Document, target: Ref, source: Ref, limb_name: &str) -> (Xform, Xform) {
    let attachment_name = match limb_name {
        "RightHand" | "Right Arm" => Some("RightGripAttachment"),
        "LeftHand" | "Left Arm" => Some("LeftGripAttachment"),
        "Head" => Some("HatAttachment"),
        "UpperTorso" | "Torso" => Some("BodyBackAttachment"),
        "HumanoidRootPart" => Some("RootAttachment"),
        _ => None,
    };
    let attachment_offset = |part: Ref, name: &str| {
        document.find_child(part, name).and_then(|attachment| match document.prop(attachment, "CFrame") {
            Some(Variant::CFrame(cframe)) => Some(Xform::from_cframe(&cframe)),
            _ => None,
        })
    };
    let identity = Xform { pos: glam::Vec3::ZERO, rot: glam::Mat3::IDENTITY };
    let target_offset = attachment_name
        .and_then(|name| attachment_offset(target, name))
        .unwrap_or_else(|| match limb_name {
            "RightHand" | "LeftHand" => Xform { pos: glam::Vec3::new(0.0, -0.15, 0.0), rot: glam::Mat3::IDENTITY },
            "Right Arm" | "Left Arm" => Xform { pos: glam::Vec3::new(0.0, -1.0, 0.0), rot: glam::Mat3::IDENTITY },
            _ => identity,
        });
    let source_offset = attachment_name
        .and_then(|name| attachment_offset(source, name))
        .or_else(|| attachment_offset(source, "GripAttachment"))
        .unwrap_or(identity);
    (target_offset, source_offset)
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
    fn snap_to_grip_aligns_attachments_and_moves_source() {
        let mut document = Document::new_place();
        let workspace = document.workspace().expect("new place has Workspace");
        let target_world = Xform { pos: Vec3::new(4.0, 2.0, -3.0), rot: Mat3::from_rotation_y(0.6) };
        let source_world = Xform { pos: Vec3::new(-2.0, 1.0, 5.0), rot: Mat3::from_rotation_x(-0.3) };
        let target = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("RightHand")
                .with_property("CFrame", Variant::CFrame(target_world.to_cframe())),
        );
        let source = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("Tool")
                .with_property("CFrame", Variant::CFrame(source_world.to_cframe())),
        );
        let target_grip = Xform { pos: Vec3::new(0.0, -0.2, 0.1), rot: Mat3::from_rotation_z(0.2) };
        let source_grip = Xform { pos: Vec3::new(0.2, 0.0, -0.1), rot: Mat3::from_rotation_y(-0.15) };
        document.insert(
            target,
            InstanceBuilder::new("Attachment")
                .with_name("RightGripAttachment")
                .with_property("CFrame", Variant::CFrame(target_grip.to_cframe())),
        );
        document.insert(
            source,
            InstanceBuilder::new("Attachment")
                .with_name("GripAttachment")
                .with_property("CFrame", Variant::CFrame(source_grip.to_cframe())),
        );
        let child_world = Xform { pos: Vec3::new(-1.0, 3.5, 7.0), rot: Mat3::from_rotation_y(0.4) };
        let child = document.insert(
            source,
            InstanceBuilder::new("Part")
                .with_name("NestedPart")
                .with_property("CFrame", Variant::CFrame(child_world.to_cframe())),
        );

        let joint = attach_parts(&mut document, target, source, JointKind::Motor6D, OffsetMode::SnapToLimbGrip)
            .expect("valid grip snap should connect parts");
        let moved_source = doc::xform_of(&document, source).expect("source CFrame remains valid");
        let aligned_target = xform_mul(&target_world, &target_grip);
        let aligned_source = xform_mul(&moved_source, &source_grip);
        assert!((aligned_target.pos - aligned_source.pos).length() < 1e-5);
        assert!((aligned_target.rot - aligned_source.rot).to_cols_array().iter().all(|value| value.abs() < 1e-5));
        let desired_source_world = xform_mul(&aligned_target, &source_grip.inverse());
        let moved_child = doc::xform_of(&document, child).expect("nested BasePart CFrame remains valid");
        let expected_child = snap_about(&source_world, &desired_source_world, &child_world);
        assert!((moved_child.pos - expected_child.pos).length() < 1e-5);
        assert!((moved_child.rot - expected_child.rot).to_cols_array().iter().all(|value| value.abs() < 1e-5));
        let c0 = match document.prop(joint, "C0") { Some(Variant::CFrame(cf)) => Xform::from_cframe(&cf), other => panic!("unexpected C0: {other:?}") };
        let c1 = match document.prop(joint, "C1") { Some(Variant::CFrame(cf)) => Xform::from_cframe(&cf), other => panic!("unexpected C1: {other:?}") };
        assert!((c0.pos - target_grip.pos).length() < 1e-5);
        assert!((c1.pos - source_grip.pos).length() < 1e-5);
    }

    #[test]
    fn snap_about_preserves_offsets_at_large_world_coordinates() {
        let source = Xform { pos: Vec3::new(16_777_216.0, 16_777_216.0, 0.0), rot: Mat3::IDENTITY };
        let desired = Xform { pos: Vec3::new(16_777_232.0, 16_777_216.0, 0.0), rot: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2) };
        let part = Xform { pos: source.pos + Vec3::new(0.0, 0.0, 16.0), rot: Mat3::IDENTITY };
        let snapped = snap_about(&source, &desired, &part);
        let expected = desired.pos + desired.rot * (part.pos - source.pos);
        assert!((snapped.pos - expected).length() < 1e-5);
        assert!((snapped.rot - desired.rot).to_cols_array().iter().all(|value| value.abs() < 1e-5));
    }

    #[test]
    fn invalid_descendant_cframe_does_not_partially_snap_or_connect() {
        let mut document = Document::new_place();
        let workspace = document.workspace().expect("new place has Workspace");
        let target = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("RightHand")
                .with_property("CFrame", Variant::CFrame(rbx_dom_weak::types::CFrame::identity())),
        );
        let source_world = Xform { pos: Vec3::new(3.0, 2.0, 1.0), rot: Mat3::IDENTITY };
        let source = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("Tool")
                .with_property("CFrame", Variant::CFrame(source_world.to_cframe())),
        );
        document.insert(
            source,
            InstanceBuilder::new("Part")
                .with_name("MalformedChild")
                .with_property("CFrame", Variant::String("not a CFrame".into())),
        );

        let error = attach_parts(&mut document, target, source, JointKind::Motor6D, OffsetMode::SnapToLimbGrip)
            .expect_err("invalid descendant transform must reject the entire snap");
        assert!(error.contains("CFrame válido"));
        let current_source = doc::xform_of(&document, source).expect("source remains valid");
        assert!((current_source.pos - source_world.pos).length() < 1e-5);
        assert!(!document.subtree(document.dom.root_ref()).into_iter().any(|r| document.class_of(r).as_deref() == Some("Motor6D")));
    }

    #[test]
    fn snap_rejects_a_subtree_joint_to_an_external_part() {
        let mut document = Document::new_place();
        let workspace = document.workspace().expect("new place has Workspace");
        let target = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("RightHand")
                .with_property("CFrame", Variant::CFrame(rbx_dom_weak::types::CFrame::identity())),
        );
        let source = document.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_name("Tool")
                .with_property("CFrame", Variant::CFrame(rbx_dom_weak::types::CFrame::identity())),
        );
        let child = document.insert(
            source,
            InstanceBuilder::new("Part")
                .with_name("ToolPart")
                .with_property("CFrame", Variant::CFrame(rbx_dom_weak::types::CFrame::identity())),
        );
        document.insert(
            workspace,
            InstanceBuilder::new("WeldConstraint")
                .with_property("Part0", Variant::Ref(child))
                .with_property("Part1", Variant::Ref(target)),
        );

        let error = attach_parts(&mut document, target, source, JointKind::Motor6D, OffsetMode::SnapToLimbGrip)
            .expect_err("moving only one side of an existing joint must be rejected");
        assert!(error.contains("junta com outra parte"));
        let unchanged = doc::xform_of(&document, source).expect("source remains valid");
        assert_eq!(unchanged.pos, Vec3::ZERO);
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

        let joint = attach_parts(&mut document, target, source, JointKind::Motor6D, OffsetMode::KeepCurrentOffset)
            .expect("valid selected parts should connect");
        assert_eq!(document.class_of(joint).as_deref(), Some("Motor6D"));
        assert_eq!(rustudio_core::body::joint_parts(&document, joint), Some((target, source)));
        assert!(attach_parts(&mut document, target, source, JointKind::Motor6D, OffsetMode::KeepCurrentOffset).is_err());
    }
}
