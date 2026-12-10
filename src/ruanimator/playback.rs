// SPDX-License-Identifier: GPL-3.0-or-later
// Playback logic follows GoyDevv's RuANIMATOR v1.1.2 implementation,
// src/anim_editor.rs:2226-2285. Kept as a standalone, dependency-free module.
// Preserve the upstream license and attribution when redistributing this file.

/// Advances playback time with optional looping and ping-pong bounce.
///
/// Returns `(new_time, new_reverse_flag, still_playing)`. This is the pure
/// playback-time calculation extracted from the original RuANIMATOR logic.
pub fn advance_playback_time(
    time: f32,
    dt: f32,
    speed: f32,
    duration: f32,
    looping: bool,
    ping_pong: bool,
    reverse: bool,
) -> (f32, bool, bool) {
    let dur = duration.max(1e-4);
    let step = dt.max(0.0) * speed.max(0.0);
    if !ping_pong {
        let next = time + step;
        if next > dur {
            if looping {
                (next % dur, false, true)
            } else {
                (dur, false, false)
            }
        } else {
            (next.max(0.0), false, true)
        }
    } else {
        let mut t = time.clamp(0.0, dur);
        let mut rev = reverse;
        let mut rem = step;
        let mut guard = 0;
        while rem > 1e-6 && guard < 16 {
            guard += 1;
            if !rev {
                let to_end = dur - t;
                if rem >= to_end {
                    t = dur;
                    rem -= to_end;
                    rev = true;
                } else {
                    t += rem;
                    rem = 0.0;
                }
            } else {
                let to_start = t;
                if rem >= to_start {
                    t = 0.0;
                    rem -= to_start;
                    if looping {
                        rev = false;
                    } else {
                        return (0.0, false, false);
                    }
                } else {
                    t -= rem;
                    rem = 0.0;
                }
            }
        }
        (t.clamp(0.0, dur), rev, true)
    }
}

#[cfg(test)]
mod tests {
    use super::advance_playback_time;

    #[test]
    fn ordinary_loop_wraps_only_after_duration() {
        let (at_end, reverse, playing) =
            advance_playback_time(0.9, 0.1, 1.0, 1.0, true, false, true);
        assert!((at_end - 1.0).abs() < 1e-6);
        assert!(!reverse && playing);

        let (wrapped, reverse, playing) =
            advance_playback_time(0.9, 0.2, 1.0, 1.0, true, false, false);
        assert!((wrapped - 0.1).abs() < 1e-6);
        assert!(!reverse && playing);
    }

    #[test]
    fn ordinary_non_looping_playback_stops_at_duration() {
        let (time, reverse, playing) =
            advance_playback_time(0.9, 0.2, 1.0, 1.0, false, false, false);
        assert_eq!(time, 1.0);
        assert!(!reverse && !playing);

        let (time, reverse, playing) =
            advance_playback_time(0.9, 0.1, 1.0, 1.0, false, false, false);
        assert_eq!(time, 1.0);
        assert!(!reverse && playing);
    }

    #[test]
    fn ping_pong_bounces_at_both_ends_when_looping() {
        let (time, reverse, playing) =
            advance_playback_time(0.85, 0.25, 1.0, 1.0, true, true, false);
        assert!((time - 0.9).abs() < 1e-6);
        assert!(reverse && playing);

        let (time, reverse, playing) =
            advance_playback_time(0.1, 0.25, 1.0, 1.0, true, true, true);
        assert!((time - 0.15).abs() < 1e-6);
        assert!(!reverse && playing);
    }

    #[test]
    fn ping_pong_without_loop_stops_at_start_on_reverse_leg() {
        let (time, reverse, playing) =
            advance_playback_time(0.1, 0.25, 1.0, 1.0, false, true, true);
        assert_eq!(time, 0.0);
        assert!(!reverse && !playing);
    }

    #[test]
    fn negative_step_inputs_are_clamped_and_duration_has_floor() {
        let (time, reverse, playing) =
            advance_playback_time(-0.5, -1.0, 2.0, 0.0, false, false, true);
        assert_eq!(time, 0.0);
        assert!(!reverse && playing);

        let (time, reverse, playing) =
            advance_playback_time(0.0, 0.001, 1.0, 0.0, false, false, false);
        assert!((time - 1e-4).abs() < 1e-8);
        assert!(!reverse && !playing);
    }

    #[test]
    fn ping_pong_clamps_initial_time_and_honors_reverse_flag() {
        let (time, reverse, playing) =
            advance_playback_time(2.0, 0.25, 1.0, 1.0, true, true, true);
        assert!((time - 0.75).abs() < 1e-6);
        assert!(reverse && playing);

        let (time, reverse, playing) =
            advance_playback_time(-2.0, 0.25, 1.0, 1.0, true, true, true);
        assert!((time - 0.25).abs() < 1e-6);
        assert!(!reverse && playing);
    }
}
