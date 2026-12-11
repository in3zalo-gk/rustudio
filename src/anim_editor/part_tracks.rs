//! RuAnimator r4 part-property track evaluation, adapted to the upstream
//! editor's tick clock, easing types, and live `Document` preview API.
//! Behavior is based on GoyDevv/Rustudio-Android v1.1.2r4's `PartKeyframe`
//! and `eval_channel` implementation; the project is GPL-3.0.
//!
//! These tracks are edited by the Animation Editor's part-track panel, stored
//! in `AnimationData`, included in clip persistence, and applied through the
//! editor's live-preview lifecycle.

use std::collections::BTreeMap;

use glam::Vec3;
use rbx_dom_weak::types::{Ref, Variant, Vector3};
use rbx_dom_weak::ustr;
use rustudio_core::doc::Document;

use crate::anim_editor::curves::easing_alpha;
use crate::anim_editor::model::{EasingDirection, EasingStyle, Tick};

/// A keyframe for a part's size, transparency, and/or color.
#[derive(Debug, Clone, PartialEq)]
pub struct PartPropertyKeyframe {
    pub tick: Tick,
    pub size: Option<Vec3>,
    pub transparency: Option<f32>,
    /// Linear RGB components in the `[0, 1]` range.
    pub color: Option<[f32; 3]>,
    pub easing_style: EasingStyle,
    pub easing_direction: EasingDirection,
}

/// Property animation for one external `BasePart` in the document.
#[derive(Debug, Clone, PartialEq)]
pub struct PartPropertyTrack {
    pub target: Ref,
    pub keyframes: Vec<PartPropertyKeyframe>,
}

/// Evaluates the track channels at `tick` and creates a fully sampled keyframe.
/// This is used when adding a key between existing keys so authoring a new
/// point does not introduce a value jump in the live preview.
pub fn evaluate_track_keyframe(track: &PartPropertyTrack, tick: Tick) -> PartPropertyKeyframe {
    let mut sampled = track
        .keyframes
        .iter()
        .min_by_key(|key| (i64::from(key.tick) - i64::from(tick)).abs())
        .cloned()
        .unwrap_or(PartPropertyKeyframe {
            tick,
            size: None,
            transparency: None,
            color: None,
            easing_style: EasingStyle::default(),
            easing_direction: EasingDirection::default(),
        });
    sampled.tick = tick;
    sampled.size = evaluate_channel(
        &channel_keys(&track.keyframes, |key| key.size.filter(|value| valid_size(*value))),
        tick,
        lerp_vec3,
    )
    .map(clamp_non_positive_size_components);
    sampled.transparency = evaluate_channel(
        &channel_keys(&track.keyframes, |key| key.transparency.filter(|value| value.is_finite())),
        tick,
        lerp_f32,
    )
    .filter(|value| value.is_finite())
    .map(|value| value.clamp(0.0, 1.0));
    sampled.color = evaluate_channel(
        &channel_keys(&track.keyframes, |key| {
            key.color
                .filter(|rgb| rgb.iter().all(|value| value.is_finite()))
                .map(|rgb| Vec3::new(rgb[0], rgb[1], rgb[2]))
        }),
        tick,
        lerp_vec3,
    )
    .map(|value| {
        let value = value.clamp(Vec3::ZERO, Vec3::ONE);
        [value.x, value.y, value.z]
    });
    sampled
}

impl PartPropertyTrack {
    /// Evaluates this track at `tick` and writes only channels with keyframes
    /// to the document as live preview changes (no undo waypoint).
    pub fn apply(&self, doc: &mut Document, tick: Tick) {
        let is_base_part = doc
            .dom
            .get_by_ref(self.target)
            .is_some_and(|instance| rustudio_core::doc::is_a(&instance.class, "BasePart"));
        if !is_base_part {
            return;
        }

        let size_keys = channel_keys(&self.keyframes, |key| {
            key.size.filter(|value| valid_size(*value))
        });
        if let Some(value) = evaluate_channel(&size_keys, tick, lerp_vec3)
            .map(clamp_non_positive_size_components)
            .filter(|value| valid_size(*value))
        {
            doc.set_prop_live(
                self.target,
                ustr("Size"),
                Variant::Vector3(Vector3::new(value.x, value.y, value.z)),
            );
        }

        let transparency_keys = channel_keys(&self.keyframes, |key| {
            key.transparency.filter(|value| value.is_finite())
        });
        if let Some(value) = evaluate_channel(&transparency_keys, tick, lerp_f32)
            .filter(|value| value.is_finite())
        {
            doc.set_prop_live(
                self.target,
                ustr("Transparency"),
                Variant::Float32(value.clamp(0.0, 1.0)),
            );
        }

        let color_keys = channel_keys(&self.keyframes, |key| {
            key.color
                .filter(|rgb| rgb.iter().all(|value| value.is_finite()))
                .map(|rgb| Vec3::new(rgb[0], rgb[1], rgb[2]))
        });
        if let Some(value) =
            evaluate_channel(&color_keys, tick, lerp_vec3).filter(|value| value.is_finite())
        {
            let color = value.clamp(Vec3::ZERO, Vec3::ONE);
            doc.set_prop_live(
                self.target,
                ustr("Color"),
                Variant::Color3(rbx_dom_weak::types::Color3::new(
                    color.x, color.y, color.z,
                )),
            );
        }
    }
}

fn valid_size(size: Vec3) -> bool {
    size.is_finite() && size.x > 0.0 && size.y > 0.0 && size.z > 0.0
}

/// Elastic easing can overshoot between valid Size keys, yielding non-positive
/// dimensions or overflowing finite `f32` bounds. Keep the result representable
/// instead of dropping the whole Size update for that preview tick.
fn clamp_non_positive_size_components(size: Vec3) -> Vec3 {
    const MIN_SIZE: f32 = 0.01;
    fn clamp_component(value: f32) -> f32 {
        if value <= 0.0 {
            MIN_SIZE
        } else if value.is_infinite() {
            f32::MAX
        } else {
            value
        }
    }
    Vec3::new(
        clamp_component(size.x),
        clamp_component(size.y),
        clamp_component(size.z),
    )
}

/// Interpolate in f64 so valid finite f32 endpoints cannot overflow while
/// computing the difference (for example, near opposite f32 limits).
fn lerp_f32(start: f32, end: f32, alpha: f32) -> f32 {
    ((start as f64) + ((end as f64) - (start as f64)) * (alpha as f64)) as f32
}

fn lerp_vec3(start: Vec3, end: Vec3, alpha: f32) -> Vec3 {
    Vec3::new(
        lerp_f32(start.x, end.x, alpha),
        lerp_f32(start.y, end.y, alpha),
        lerp_f32(start.z, end.z, alpha),
    )
}

fn channel_keys<T: Copy>(
    keyframes: &[PartPropertyKeyframe],
    value: impl Fn(&PartPropertyKeyframe) -> Option<T>,
) -> Vec<(Tick, T, EasingStyle, EasingDirection)> {
    // BTreeMap gives deterministic time order and makes the last duplicate tick
    // win, matching the editor's keyframe upsert semantics.
    let mut by_tick = BTreeMap::new();
    for keyframe in keyframes {
        if let Some(value) = value(keyframe) {
            by_tick.insert(
                keyframe.tick,
                (value, keyframe.easing_style, keyframe.easing_direction),
            );
        }
    }
    by_tick
        .into_iter()
        .map(|(tick, (value, style, direction))| (tick, value, style, direction))
        .collect()
}

fn evaluate_channel<T: Copy>(
    keyframes: &[(Tick, T, EasingStyle, EasingDirection)],
    tick: Tick,
    lerp: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    let first = *keyframes.first()?;
    if keyframes.len() == 1 || tick <= first.0 {
        return Some(first.1);
    }
    let last = *keyframes.last()?;
    if tick >= last.0 {
        return Some(last.1);
    }

    for pair in keyframes.windows(2) {
        let (start_tick, start_value, style, direction) = pair[0];
        let (end_tick, end_value, _, _) = pair[1];
        if tick >= start_tick && tick <= end_tick {
            let span = i64::from(end_tick) - i64::from(start_tick);
            let elapsed = i64::from(tick) - i64::from(start_tick);
            let alpha = (elapsed as f64 / span as f64) as f32;
            let eased = easing_alpha(alpha, style, direction);
            return Some(lerp(start_value, end_value, eased));
        }
    }
    Some(last.1)
}

/// Reversible live-preview session for part-property tracks.
///
/// Keep one instance for the lifetime of a preview. The first application
/// snapshots the document's *stored* values (including absence), subsequent
/// scrubs reuse that baseline, and properties no longer driven by the current
/// tracks are restored immediately. Call [`restore`](Self::restore) when the
/// preview ends, the clip changes, or the editor detaches.
#[derive(Debug, Clone, Default)]
pub struct PartPropertyPreview {
    snapshots: Vec<PropertySnapshot>,
}

#[derive(Debug, Clone)]
struct PropertySnapshot {
    target: Ref,
    property: &'static str,
    stored_value: Option<Variant>,
}

/// Captured live values while the editor's owned preview properties are
/// temporarily put back to their stored baseline for serialization.
#[derive(Debug)]
pub(crate) struct PartPropertyPreviewSuspension {
    live_values: Vec<PropertySnapshot>,
}

impl PartPropertyPreview {
    /// Temporarily puts preview-owned properties back to their stored values.
    ///
    /// The token captures the exact live values first (including values that
    /// another plugin may have written), so callers can always resume the
    /// visible document after serialization without ending the preview session.
    /// These temporary swaps deliberately bypass Document change tracking:
    /// serialization is synchronous and the DOM is restored before returning.
    pub(crate) fn suspend_for_serialization(
        &mut self,
        doc: &mut Document,
    ) -> PartPropertyPreviewSuspension {
        let live_values = self
            .snapshots
            .iter()
            .map(|snapshot| PropertySnapshot {
                target: snapshot.target,
                property: snapshot.property,
                stored_value: doc
                    .dom
                    .get_by_ref(snapshot.target)
                    .and_then(|instance| instance.properties.get(&ustr(snapshot.property)))
                    .cloned(),
            })
            .collect();

        for snapshot in &self.snapshots {
            set_property_without_tracking(doc, snapshot, snapshot.stored_value.as_ref());
        }

        PartPropertyPreviewSuspension { live_values }
    }

    /// Restores the live values captured by [`Self::suspend_for_serialization`].
    pub(crate) fn resume_after_serialization(
        doc: &mut Document,
        suspension: PartPropertyPreviewSuspension,
    ) {
        for live in &suspension.live_values {
            set_property_without_tracking(doc, live, live.stored_value.as_ref());
        }
    }

    /// Evaluates and applies all active part tracks at `tick`, restoring any
    /// properties that stopped being driven since the previous application.
    pub fn apply(&mut self, doc: &mut Document, tracks: &[PartPropertyTrack], tick: Tick) {
        let active = active_properties(doc, tracks);

        let mut retained = Vec::with_capacity(self.snapshots.len());
        for snapshot in self.snapshots.drain(..) {
            if active
                .iter()
                .any(|(target, property)| {
                    *target == snapshot.target && *property == snapshot.property
                })
            {
                retained.push(snapshot);
            } else {
                restore_property(doc, &snapshot);
            }
        }
        self.snapshots = retained;

        for (target, property) in active {
            if self
                .snapshots
                .iter()
                .any(|snapshot| snapshot.target == target && snapshot.property == property)
            {
                continue;
            }
            let Some(instance) = doc
                .dom
                .get_by_ref(target)
                .filter(|instance| rustudio_core::doc::is_a(&instance.class, "BasePart"))
            else {
                continue;
            };
            self.snapshots.push(PropertySnapshot {
                target,
                property,
                stored_value: instance.properties.get(&ustr(property)).cloned(),
            });
        }

        for track in tracks {
            track.apply(doc, tick);
        }
    }

    /// Restores the original stored properties and ends the preview session.
    pub fn restore(&mut self, doc: &mut Document) {
        for snapshot in self.snapshots.drain(..) {
            restore_property(doc, &snapshot);
        }
    }

    /// Whether this preview currently owns any original-property snapshots.
    pub fn is_active(&self) -> bool {
        !self.snapshots.is_empty()
    }
}

fn active_properties(doc: &Document, tracks: &[PartPropertyTrack]) -> Vec<(Ref, &'static str)> {
    let mut active = Vec::new();
    let mut add = |target, property| {
        if !active.contains(&(target, property)) {
            active.push((target, property));
        }
    };

    for track in tracks {
        // Match `PartPropertyTrack::apply`: stale refs and non-parts must not
        // acquire a preview snapshot that can outlive the actual target.
        if !doc
            .dom
            .get_by_ref(track.target)
            .is_some_and(|instance| rustudio_core::doc::is_a(&instance.class, "BasePart"))
        {
            continue;
        }
        if track.keyframes.iter().any(|key| key.size.is_some_and(valid_size)) {
            add(track.target, "Size");
        }
        if track.keyframes.iter().any(|key| key.transparency.is_some_and(f32::is_finite)) {
            add(track.target, "Transparency");
        }
        if track.keyframes.iter().any(|key| {
            key.color
                .is_some_and(|rgb| rgb.iter().all(|value| value.is_finite()))
        }) {
            // Color updates BrickColor as a paired property in Document.
            add(track.target, "Color");
            add(track.target, "BrickColor");
        }
    }
    active
}

fn set_property_without_tracking(
    doc: &mut Document,
    snapshot: &PropertySnapshot,
    value: Option<&Variant>,
) -> bool {
    let name = ustr(snapshot.property);
    let Some(instance) = doc.dom.get_by_ref_mut(snapshot.target) else {
        return false;
    };
    if instance.properties.get(&name) == value {
        return false;
    }
    if let Some(value) = value {
        instance.properties.insert(name, value.clone());
    } else {
        instance.properties.remove(&name);
    }
    true
}

fn restore_property(doc: &mut Document, snapshot: &PropertySnapshot) {
    if set_property_without_tracking(doc, snapshot, snapshot.stored_value.as_ref()) {
        doc.mark_prop(snapshot.target, ustr(snapshot.property));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::{InstanceBuilder, WeakDom};

    fn test_document() -> (Document, Ref) {
        let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
        let workspace = dom.insert(dom.root_ref(), InstanceBuilder::new("Workspace"));
        let part = dom.insert(
            workspace,
            InstanceBuilder::new("Part")
                .with_property("Size", Variant::Vector3(Vector3::new(1.0, 1.0, 1.0)))
                .with_property("Transparency", Variant::Float32(0.0))
                .with_property(
                    "Color",
                    Variant::Color3(rbx_dom_weak::types::Color3::new(0.0, 0.0, 0.0)),
                ),
        );
        (Document::from_play_dom(dom, "part_track_test".to_string()), part)
    }

    #[test]
    fn inserted_key_samples_interpolated_values_without_a_preview_jump() {
        let (_, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: Some(Vec3::splat(1.0)),
                    transparency: Some(0.2),
                    color: Some([0.0, 0.2, 0.4]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: Some(Vec3::splat(3.0)),
                    transparency: Some(0.8),
                    color: Some([1.0, 0.4, 0.8]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        let key = evaluate_track_keyframe(&track, 50);

        assert_eq!(key.tick, 50);
        assert_eq!(key.size, Some(Vec3::splat(2.0)));
        assert!((key.transparency.unwrap() - 0.5).abs() < 1e-6);
        let color = key.color.unwrap();
        assert!((color[0] - 0.5).abs() < 1e-6);
        assert!((color[1] - 0.3).abs() < 1e-6);
        assert!((color[2] - 0.6).abs() < 1e-6);
    }

    #[test]
    fn preview_scrubs_from_a_stable_baseline_and_restores_original_values() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: Some(Vec3::splat(1.0)),
                    transparency: Some(0.0),
                    color: Some([0.0, 0.0, 0.0]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: Some(Vec3::splat(3.0)),
                    transparency: Some(1.0),
                    color: Some([1.0, 1.0, 1.0]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };
        let original_color = doc.dom.get_by_ref(target).unwrap().properties.get(&ustr("Color")).cloned();
        let mut preview = PartPropertyPreview::default();

        preview.apply(&mut doc, std::slice::from_ref(&track), 50);
        preview.apply(&mut doc, std::slice::from_ref(&track), 100);
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(3.0)));
        assert!(preview.is_active());

        preview.restore(&mut doc);
        assert!(!preview.is_active());
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(1.0)));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 0.0));
        assert_eq!(doc.dom.get_by_ref(target).unwrap().properties.get(&ustr("Color")).cloned(), original_color);
        assert!(!doc.dom.get_by_ref(target).unwrap().properties.contains_key(&ustr("BrickColor")));
    }

    #[test]
    fn serialization_suspension_uses_baseline_and_restores_exact_live_values() {
        let (mut doc, target) = test_document();
        let part = doc.dom.get_by_ref_mut(target).unwrap();
        part.properties.remove(&ustr("Transparency"));
        let track = PartPropertyTrack {
            target,
            keyframes: vec![PartPropertyKeyframe {
                tick: 0,
                size: Some(Vec3::splat(2.0)),
                transparency: Some(0.5),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            }],
        };
        let mut preview = PartPropertyPreview::default();
        preview.apply(&mut doc, std::slice::from_ref(&track), 0);
        assert!(preview.is_active());

        // Simulate another plugin changing a preview-owned property between
        // editor ticks. Serialization must see the stored baseline, and the
        // exact pre-serialization live value must be put back afterwards.
        doc.dom.get_by_ref_mut(target).unwrap().properties.insert(
            ustr("Size"),
            Variant::Vector3(Vec3::splat(4.0)),
        );
        let unrelated = Variant::Bool(true);
        doc.dom.get_by_ref_mut(target).unwrap().properties.insert(
            ustr("Anchored"),
            unrelated.clone(),
        );
        let suspension = preview.suspend_for_serialization(&mut doc);
        // Result errors still return normally through the caller; resumption
        // is therefore unconditional for both successful and failed encoders.
        let simulated_encode: Result<(), &str> = (|| {
            assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(1.0)));
            assert!(doc.prop(target, "Transparency").is_none());
            assert_eq!(doc.prop(target, "Anchored"), Some(&unrelated));
            Err("encode failed")
        })();
        PartPropertyPreview::resume_after_serialization(&mut doc, suspension);
        assert_eq!(simulated_encode, Err("encode failed"));
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(4.0)));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 0.5));
        assert_eq!(doc.prop(target, "Anchored"), Some(&unrelated));
        assert!(preview.is_active(), "suspension must not end the preview session");
    }

    #[test]
    fn preview_restores_absent_properties_and_channels_removed_mid_session() {
        let (mut doc, target) = test_document();
        let part = doc.dom.get_by_ref_mut(target).unwrap();
        part.properties.remove(&ustr("Size"));
        part.properties.remove(&ustr("Transparency"));
        part.properties.remove(&ustr("Color"));
        let original = PartPropertyTrack {
            target,
            keyframes: vec![PartPropertyKeyframe {
                tick: 0,
                size: Some(Vec3::splat(2.0)),
                transparency: Some(0.4),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            }],
        };
        let mut preview = PartPropertyPreview::default();
        preview.apply(&mut doc, std::slice::from_ref(&original), 0);
        assert!(doc.dom.get_by_ref(target).unwrap().properties.contains_key(&ustr("Size")));

        let transparency_only = PartPropertyTrack {
            target,
            keyframes: vec![PartPropertyKeyframe {
                tick: 0,
                size: None,
                transparency: Some(0.8),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            }],
        };
        preview.apply(&mut doc, std::slice::from_ref(&transparency_only), 0);
        assert!(!doc.dom.get_by_ref(target).unwrap().properties.contains_key(&ustr("Size")));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 0.8));

        preview.apply(&mut doc, &[], 0);
        let properties = &doc.dom.get_by_ref(target).unwrap().properties;
        assert!(!properties.contains_key(&ustr("Size")));
        assert!(!properties.contains_key(&ustr("Transparency")));
        assert!(!properties.contains_key(&ustr("BrickColor")));
        assert!(!preview.is_active());
    }

    #[test]
    fn applies_independent_size_transparency_and_color_channels() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: Some(Vec3::new(1.0, 2.0, 3.0)),
                    transparency: Some(0.0),
                    color: Some([0.0, 0.2, 0.4]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: Some(Vec3::new(3.0, 4.0, 5.0)),
                    transparency: Some(1.0),
                    color: Some([1.0, 0.4, 0.8]),
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        track.apply(&mut doc, 50);

        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v.x == 2.0 && v.y == 3.0 && v.z == 4.0));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if (v - 0.5).abs() < 1e-6));
        assert!(matches!(doc.prop(target, "Color"), Some(Variant::Color3(c)) if (c.r - 0.5).abs() < 1e-6 && (c.g - 0.3).abs() < 1e-6 && (c.b - 0.6).abs() < 1e-6));
    }

    #[test]
    fn honors_easing_clamps_and_leaves_unkeyed_channels_untouched() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: None,
                    transparency: Some(0.0),
                    color: None,
                    easing_style: EasingStyle::CubicV2,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: None,
                    transparency: Some(1.0),
                    color: None,
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 200,
                    size: None,
                    transparency: Some(2.0),
                    color: None,
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        track.apply(&mut doc, 50);

        // CubicV2/In at 0.5 is 0.125; channels without keys stay unchanged.
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if (v - 0.125).abs() < 1e-6));
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v.x == 1.0 && v.y == 1.0 && v.z == 1.0));
        assert!(matches!(doc.prop(target, "Color"), Some(Variant::Color3(c)) if c.r == 0.0 && c.g == 0.0 && c.b == 0.0));

        track.apply(&mut doc, 200);
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 1.0));
    }

    #[test]
    fn clamps_to_endpoints_and_uses_last_key_at_duplicate_tick() {
        let keys = [
            PartPropertyKeyframe {
                tick: 0,
                size: None,
                transparency: Some(0.0),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            },
            PartPropertyKeyframe {
                tick: 100,
                size: None,
                transparency: Some(0.5),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            },
            PartPropertyKeyframe {
                tick: 100,
                size: None,
                transparency: Some(1.0),
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            },
        ];
        let channel = channel_keys(&keys, |key| key.transparency);
        assert_eq!(evaluate_channel(&channel, -20, |a, b, t| a + (b - a) * t), Some(0.0));
        assert_eq!(evaluate_channel(&channel, 70, |a, b, t| a + (b - a) * t), Some(0.7));
        assert_eq!(evaluate_channel(&channel, 100, |a, b, t| a + (b - a) * t), Some(1.0));
        assert_eq!(evaluate_channel(&channel, 150, |a, b, t| a + (b - a) * t), Some(1.0));
    }

    #[test]
    fn interpolation_handles_the_full_i32_tick_span() {
        let keys = [
            (i32::MIN, 0.0, EasingStyle::Linear, EasingDirection::In),
            (i32::MAX, 1.0, EasingStyle::Linear, EasingDirection::In),
        ];

        let value = evaluate_channel(&keys, 0, lerp_f32).unwrap();
        assert!((value - 0.5).abs() < 1e-6);
    }

    #[test]
    fn elastic_size_overshoot_keeps_interpolated_size_valid() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: Some(Vec3::splat(0.01)),
                    transparency: None,
                    color: None,
                    easing_style: EasingStyle::Elastic,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: Some(Vec3::splat(1000.0)),
                    transparency: None,
                    color: None,
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        // Elastic/In at alpha 0.5 is negative, which previously caused the
        // entire Size channel to be skipped by `apply`.
        assert_eq!(evaluate_track_keyframe(&track, 50).size, Some(Vec3::splat(0.01)));
        track.apply(&mut doc, 50);
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(0.01)));
    }

    #[test]
    fn elastic_size_overflow_saturates_instead_of_skipping_preview() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: Some(Vec3::splat(0.01)),
                    transparency: None,
                    color: None,
                    easing_style: EasingStyle::Elastic,
                    easing_direction: EasingDirection::Out,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: Some(Vec3::splat(f32::MAX)),
                    transparency: None,
                    color: None,
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        // Elastic/Out at alpha 0.5 exceeds 1.0, overflowing the f32 result
        // when the destination is f32::MAX.
        assert_eq!(
            evaluate_track_keyframe(&track, 50).size,
            Some(Vec3::splat(f32::MAX)),
        );
        track.apply(&mut doc, 50);
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(f32::MAX)));
    }

    #[test]
    fn inserted_transparency_matches_clamped_elastic_preview() {
        let (mut doc, target) = test_document();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                PartPropertyKeyframe {
                    tick: 0,
                    size: None,
                    transparency: Some(0.0),
                    color: None,
                    easing_style: EasingStyle::Elastic,
                    easing_direction: EasingDirection::In,
                },
                PartPropertyKeyframe {
                    tick: 100,
                    size: None,
                    transparency: Some(1.0),
                    color: None,
                    easing_style: EasingStyle::Linear,
                    easing_direction: EasingDirection::In,
                },
            ],
        };

        let sampled = evaluate_track_keyframe(&track, 50);
        track.apply(&mut doc, 50);
        assert_eq!(sampled.transparency, Some(0.0));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(value)) if value == 0.0));
    }

    #[test]
    fn skips_non_finite_values_and_non_positive_sizes() {
        let (mut doc, target) = test_document();
        let linear = |tick: Tick,
                      size: Option<Vec3>,
                      transparency: Option<f32>,
                      color: Option<[f32; 3]>| PartPropertyKeyframe {
            tick,
            size,
            transparency,
            color,
            easing_style: EasingStyle::Linear,
            easing_direction: EasingDirection::In,
        };
        let track = PartPropertyTrack {
            target,
            keyframes: vec![
                linear(
                    0,
                    Some(Vec3::new(f32::NAN, 1.0, 1.0)),
                    Some(f32::NAN),
                    Some([f32::INFINITY, 0.0, 0.0]),
                ),
                linear(
                    25,
                    Some(Vec3::new(-1.0, 1.0, 1.0)),
                    Some(f32::INFINITY),
                    Some([0.0, f32::NAN, 0.0]),
                ),
                linear(
                    50,
                    Some(Vec3::new(0.0, 1.0, 1.0)),
                    None,
                    None,
                ),
                linear(
                    100,
                    Some(Vec3::new(4.0, 5.0, 6.0)),
                    Some(0.75),
                    Some([0.2, 0.4, 0.6]),
                ),
            ],
        };

        track.apply(&mut doc, 0);

        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v.x == 4.0 && v.y == 5.0 && v.z == 6.0));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 0.75));
        assert!(matches!(doc.prop(target, "Color"), Some(Variant::Color3(c)) if (c.r - 0.2).abs() < 1e-6 && (c.g - 0.4).abs() < 1e-6 && (c.b - 0.6).abs() < 1e-6));
    }

    #[test]
    fn ignores_targets_that_are_not_base_parts() {
        let (mut doc, _) = test_document();
        let target = doc.dom.insert(
            doc.dom.root_ref(),
            InstanceBuilder::new("Folder")
                .with_property("Size", Variant::Vector3(Vector3::new(2.0, 2.0, 2.0)))
                .with_property("Transparency", Variant::Float32(0.25))
                .with_property(
                    "Color",
                    Variant::Color3(rbx_dom_weak::types::Color3::new(0.1, 0.2, 0.3)),
                ),
        );
        let track = PartPropertyTrack {
            target,
            keyframes: vec![PartPropertyKeyframe {
                tick: 0,
                size: Some(Vec3::splat(8.0)),
                transparency: Some(1.0),
                color: Some([1.0, 1.0, 1.0]),
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            }],
        };

        track.apply(&mut doc, 0);

        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v.x == 2.0 && v.y == 2.0 && v.z == 2.0));
        assert!(matches!(doc.prop(target, "Transparency"), Some(Variant::Float32(v)) if v == 0.25));
        assert!(matches!(doc.prop(target, "Color"), Some(Variant::Color3(c)) if (c.r - 0.1).abs() < 1e-6 && (c.g - 0.2).abs() < 1e-6 && (c.b - 0.3).abs() < 1e-6));

        let mut preview = PartPropertyPreview::default();
        preview.apply(&mut doc, &[track], 0);
        assert!(!preview.is_active(), "non-parts must not acquire preview snapshots");
    }

    #[test]
    fn preview_restoration_is_not_an_undoable_document_edit() {
        let (mut doc, target) = test_document();
        let undo_len = doc.undo_len();
        let track = PartPropertyTrack {
            target,
            keyframes: vec![PartPropertyKeyframe {
                tick: 0,
                size: Some(Vec3::splat(4.0)),
                transparency: None,
                color: None,
                easing_style: EasingStyle::Linear,
                easing_direction: EasingDirection::In,
            }],
        };
        let mut preview = PartPropertyPreview::default();

        preview.apply(&mut doc, std::slice::from_ref(&track), 0);
        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(4.0)));
        preview.restore(&mut doc);

        assert!(matches!(doc.prop(target, "Size"), Some(Variant::Vector3(v)) if v == Vec3::splat(1.0)));
        assert_eq!(doc.undo_len(), undo_len, "preview and restore must not add undo steps");
    }
}
