//! Small animation helpers. Every one of them leaves the element still when
//! motion is reduced, by the user in Settings or by Windows' "Animation
//! effects" switch.

use gpui_kit::*;
use std::time::Duration;

/// Fast start, gentle stop.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// Progress of an animation that starts `delay` (0..1 of the duration) late.
pub fn delayed(delay: f32, t: f32) -> f32 {
    if delay >= 1.0 {
        return if t >= 1.0 { 1.0 } else { 0.0 };
    }
    ease_out(((t - delay) / (1.0 - delay)).clamp(0.0, 1.0))
}

/// Fades the element in while it slides `dx`, `dy` pixels into place. A new
/// `id` plays it again; the same id keeps the finished state.
pub fn enter<E>(el: E, id: impl Into<ElementId>, ms: u64, delay: f32, dx: f32, dy: f32, cx: &App) -> AnyElement
where
    E: Styled + IntoElement + 'static,
{
    if cx.reduce_motion() {
        return el.into_any_element();
    }
    el.with_animation(id, Animation::new(Duration::from_millis(ms)), move |el, t| {
        let p = delayed(delay, t);
        el.opacity(p).relative().left(px(dx * (1.0 - p))).top(px(dy * (1.0 - p)))
    })
    .into_any_element()
}

/// A bright band that sweeps across its parent, over and over. The parent
/// must be `relative` and clip its content.
pub fn shimmer(id: impl Into<ElementId>, color: Hsla, cx: &App) -> Option<AnyElement> {
    if cx.reduce_motion() {
        return None;
    }
    let band = div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(relative(0.35))
        .bg(linear_gradient(
            90.,
            linear_color_stop(color.opacity(0.0), 0.0),
            linear_color_stop(color.opacity(0.55), 1.0),
        ));
    Some(
        band.with_animation(id, Animation::new(Duration::from_millis(1400)).repeat(), |el, t| {
            el.left(relative(-0.35 + 1.35 * ease_out(t)))
        })
        .into_any_element(),
    )
}

/// Fades a highlight from `color` to transparent once, for a status change.
pub fn flash(id: impl Into<ElementId>, color: Hsla, cx: &App) -> Option<AnyElement> {
    if cx.reduce_motion() {
        return None;
    }
    let glow = div().absolute().top_0().left_0().size_full().bg(color);
    Some(
        glow.with_animation(id, Animation::new(Duration::from_millis(1200)), move |el, t| {
            el.opacity(0.35 * (1.0 - ease_out(t)))
        })
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::delayed;

    #[test]
    fn delayed_starts_late_and_ends_on_time() {
        assert_eq!(delayed(0.5, 0.25), 0.0);
        assert_eq!(delayed(0.5, 0.5), 0.0);
        assert_eq!(delayed(0.5, 1.0), 1.0);
        assert!(delayed(0.0, 0.5) > 0.5);
        assert_eq!(delayed(1.0, 0.9), 0.0);
    }
}
