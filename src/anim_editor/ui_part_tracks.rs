//! UI for authoring BasePart property tracks in the Animation Editor.

use egui::{CollapsingHeader, ComboBox, DragValue, Ui};
use glam::Vec3;
use rbx_dom_weak::types::{Ref, Variant};
use rustudio_core::doc::Document;

use crate::anim_editor::constants::MAX_ANIMATION_LENGTH;
use crate::anim_editor::model::{AnimationData, EasingDirection, EasingStyle, Tick};
use crate::anim_editor::part_tracks::{
    evaluate_track_keyframe, PartPropertyKeyframe, PartPropertyTrack,
};

/// Draws the BasePart property-track editor. Selection/playhead are returned
/// through mutable references; `true` means persistent animation data changed.
pub fn show_part_tracks_editor(
    ui: &mut Ui,
    doc: &Document,
    data: &mut AnimationData,
    playhead_tick: &mut Tick,
    read_only: bool,
    selected_target: &mut Option<Ref>,
    selected_keyframe: &mut Option<(Ref, Tick)>,
) -> bool {
    let targets = collect_base_parts(doc);
    let editing_disabled = read_only;
    let mut changed = false;
    ui.heading("Part properties");
    ui.label("Size, Color e Transparency por peça");
    if read_only {
        ui.label("Somente leitura — alterações desativadas.");
    }

    let mut add_target = None;
    ui.add_enabled_ui(!editing_disabled, |ui| {
        ComboBox::from_id_salt(ui.id().with("part_track_add_target"))
            .selected_text("Adicionar trilha…")
            .show_ui(ui, |ui| {
                for (target, name) in &targets {
                    let already_tracked = data.part_tracks.iter().any(|track| track.target == *target);
                    let label = if already_tracked {
                        format!("{name} (já tem trilha)")
                    } else {
                        name.clone()
                    };
                    if ui.add_enabled(!already_tracked, egui::Button::new(label)).clicked() {
                        add_target = Some(*target);
                    }
                }
                if targets.is_empty() {
                    ui.label("Nenhuma BasePart encontrada neste documento.");
                }
            });
    });
    if let Some(target) = add_target {
        data.part_tracks.push(PartPropertyTrack {
            target,
            keyframes: vec![default_key(doc, target, *playhead_tick)],
        });
        *selected_target = Some(target);
        *selected_keyframe = Some((target, *playhead_tick));
        changed = true;
    }

    if data.part_tracks.is_empty() {
        ui.label("Adicione uma peça para começar a animar propriedades.");
        return changed;
    }

    let mut remove_track = None;
    for (track_index, track) in data.part_tracks.iter_mut().enumerate() {
        let target_name = targets
            .iter()
            .find(|(target, _)| *target == track.target)
            .map(|(_, name)| name.as_str())
            .unwrap_or("Peça removida");
        let target = track.target;
        let mut remove_this_track = false;
        CollapsingHeader::new(format!("{target_name} · {} keyframes", track.keyframes.len()))
            .id_salt(ui.id().with(("part_track", target)))
            .default_open(true)
            .show(ui, |ui| {
                if ui
                    .selectable_label(*selected_target == Some(target), format!("Selecionar {target_name}"))
                    .clicked()
                {
                    *selected_target = Some(target);
                    *selected_keyframe = None;
                }
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!editing_disabled, |ui| {
                        if ui.button("+ Keyframe no playhead").clicked() {
                            let key = evaluate_track_keyframe(track, *playhead_tick);
                            if insert_key_if_missing(&mut track.keyframes, key) {
                                *selected_target = Some(target);
                                *selected_keyframe = Some((target, *playhead_tick));
                                changed = true;
                            }
                        }
                        if ui.button("Remover trilha").clicked() {
                            remove_this_track = true;
                        }
                    });
                });

                if track.keyframes.is_empty() {
                    ui.label("Sem keyframes.");
                }
                let mut remove_key = None;
                let mut existing_ticks = track.keyframes.iter().map(|key| key.tick).collect::<Vec<_>>();
                for (key_index, key) in track.keyframes.iter_mut().enumerate() {
                    ui.separator();
                    let old_tick = key.tick;
                    ui.horizontal(|ui| {
                        ui.label("Tick");
                        ui.add_enabled_ui(!editing_disabled, |ui| {
                            if ui
                                .add(DragValue::new(&mut key.tick).range(0..=MAX_ANIMATION_LENGTH))
                                .changed()
                            {
                                let collision = existing_ticks
                                    .iter()
                                    .enumerate()
                                    .any(|(other_index, tick)| other_index != key_index && *tick == key.tick);
                                if collision {
                                    key.tick = old_tick;
                                } else {
                                    existing_ticks[key_index] = key.tick;
                                    changed = true;
                                    if *selected_keyframe == Some((target, old_tick)) {
                                        *selected_keyframe = Some((target, key.tick));
                                    }
                                }
                            }
                        });
                        if ui
                            .selectable_label(
                                *selected_keyframe == Some((target, key.tick)),
                                format!("Selecionar {}", key.tick),
                            )
                            .clicked()
                        {
                            *selected_target = Some(target);
                            *selected_keyframe = Some((target, key.tick));
                            *playhead_tick = key.tick;
                        }
                        ui.add_enabled_ui(!editing_disabled, |ui| {
                            if ui.small_button("×").on_hover_text("Remover keyframe").clicked() {
                                remove_key = Some(key_index);
                            }
                        });
                    });

                    ui.add_enabled_ui(!editing_disabled, |ui| {
                        changed |= show_channels(ui, key);
                        ui.horizontal(|ui| {
                            ui.label("Easing");
                            ComboBox::from_id_salt(ui.id().with(("style", target, key_index)))
                                .selected_text(key.easing_style.display_text())
                                .show_ui(ui, |ui| {
                                    for style in [
                                        EasingStyle::Linear,
                                        EasingStyle::Constant,
                                        EasingStyle::Elastic,
                                        EasingStyle::Cubic,
                                        EasingStyle::Bounce,
                                        EasingStyle::CubicV2,
                                    ] {
                                        if ui
                                            .selectable_value(&mut key.easing_style, style, style.display_text())
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                            ComboBox::from_id_salt(ui.id().with(("direction", target, key_index)))
                                .selected_text(direction_name(key.easing_direction))
                                .show_ui(ui, |ui| {
                                    for direction in [EasingDirection::In, EasingDirection::Out, EasingDirection::InOut] {
                                        if ui
                                            .selectable_value(
                                                &mut key.easing_direction,
                                                direction,
                                                direction_name(direction),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                        });
                    });
                }
                if let Some(index) = remove_key {
                    let removed_tick = track.keyframes.remove(index).tick;
                    if *selected_keyframe == Some((target, removed_tick)) {
                        *selected_keyframe = None;
                    }
                    changed = true;
                }
                track.keyframes.sort_by_key(|key| key.tick);
            });
        if remove_this_track {
            remove_track = Some(track_index);
        }
    }
    if let Some(index) = remove_track {
        let removed_target = data.part_tracks.remove(index).target;
        if *selected_target == Some(removed_target) {
            *selected_target = None;
            *selected_keyframe = None;
        }
        changed = true;
    }
    changed
}

fn show_channels(ui: &mut Ui, key: &mut PartPropertyKeyframe) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let mut enabled = key.size.is_some();
        if ui.checkbox(&mut enabled, "Size").changed() {
            key.size = enabled.then_some(key.size.unwrap_or(Vec3::ONE));
            changed = true;
        }
        if let Some(size) = &mut key.size {
            for (label, component) in [("X", &mut size.x), ("Y", &mut size.y), ("Z", &mut size.z)] {
                ui.label(label);
                if ui.add(DragValue::new(component).speed(0.05).range(0.01..=1000.0)).changed() {
                    changed = true;
                }
            }
        }
    });
    ui.horizontal(|ui| {
        let mut enabled = key.transparency.is_some();
        if ui.checkbox(&mut enabled, "Transparency").changed() {
            key.transparency = enabled.then_some(key.transparency.unwrap_or(0.0));
            changed = true;
        }
        if let Some(value) = &mut key.transparency {
            if ui.add(egui::Slider::new(value, 0.0..=1.0)).changed() {
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        let mut enabled = key.color.is_some();
        if ui.checkbox(&mut enabled, "Color").changed() {
            key.color = enabled.then_some(key.color.unwrap_or([1.0, 1.0, 1.0]));
            changed = true;
        }
        if let Some(rgb) = &mut key.color {
            for index in 0..3 {
                ui.label(["R", "G", "B"][index]);
                if ui.add(egui::Slider::new(&mut rgb[index], 0.0..=1.0).show_value(false)).changed() {
                    changed = true;
                }
            }
        }
    });
    changed
}

fn default_key(doc: &Document, target: Ref, tick: Tick) -> PartPropertyKeyframe {
    let size = doc
        .prop(target, "Size")
        .and_then(|value| match value {
            Variant::Vector3(value) => Some(Vec3::new(value.x, value.y, value.z)),
            _ => None,
        })
        .unwrap_or(Vec3::ONE);
    let transparency = doc
        .prop(target, "Transparency")
        .and_then(|value| match value {
            Variant::Float32(value) => Some(*value),
            _ => None,
        })
        .unwrap_or(0.0);
    let color = doc
        .prop(target, "Color")
        .and_then(|value| match value {
            Variant::Color3(value) => Some([value.r, value.g, value.b]),
            _ => None,
        })
        .unwrap_or([1.0, 1.0, 1.0]);

    PartPropertyKeyframe {
        tick: tick.clamp(0, MAX_ANIMATION_LENGTH),
        size: Some(size),
        transparency: Some(transparency),
        color: Some(color),
        easing_style: EasingStyle::default(),
        easing_direction: EasingDirection::default(),
    }
}

fn insert_key_if_missing(keys: &mut Vec<PartPropertyKeyframe>, key: PartPropertyKeyframe) -> bool {
    if keys.iter().any(|existing| existing.tick == key.tick) {
        return false;
    }
    keys.push(key);
    keys.sort_by_key(|key| key.tick);
    true
}

fn direction_name(direction: EasingDirection) -> &'static str {
    match direction {
        EasingDirection::In => "In",
        EasingDirection::Out => "Out",
        EasingDirection::InOut => "InOut",
    }
}

fn collect_base_parts(doc: &Document) -> Vec<(Ref, String)> {
    let mut result = Vec::new();
    let mut stack = doc.dom.get_by_ref(doc.dom.root_ref())
        .map(|root| root.children().iter().rev().copied().collect::<Vec<_>>())
        .unwrap_or_default();
    while let Some(reference) = stack.pop() {
        let Some(instance) = doc.dom.get_by_ref(reference) else { continue };
        if rustudio_core::doc::is_a(&instance.class, "BasePart") {
            result.push((reference, instance.name.clone()));
        }
        stack.extend(instance.children().iter().rev().copied());
    }
    result.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    result
}
