//! RuAnimator r4 part-property track evaluation, adapted to the upstream
//! editor's tick clock, easing types, and live `Document` preview API.
//! Behavior is based on GoyDevv/Rustudio-Android v1.1.2r4's `PartKeyframe`
//! and `eval_channel` implementation; the project is GPL-3.0.
//!
//! This is the evaluation slice of the r4 part-property feature. Wiring these
//! tracks into editor state, timeline editing, undo, and clip persistence is
//! intentionally left to follow-up work.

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
        if let Some(value) =
            evaluate_channel(&size_keys, tick, lerp_vec3).filter(|value| valid_size(*value))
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
    }
}
