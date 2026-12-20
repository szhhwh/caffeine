use super::{Icon, theme::Palette};
use gpui::{
    Animation, AnimationExt, App, Div, ElementId, FocusHandle, IntoElement, MouseButton, Rgba,
    SpringAnimation, SpringConfig, Stateful, Transformation, Window, div, prelude::*, px, radians,
};
use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

pub(super) fn system_reduces_motion() -> bool {
    let mut enabled = 1i32;
    let success = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    success != 0 && enabled == 0
}

fn ease(progress: f32) -> f32 {
    1.0 - (1.0 - progress).powi(3)
}

#[derive(Default)]
pub(super) struct PopupMotion {
    phase: f32,
    opening: bool,
    last_frame: Option<Instant>,
}

pub(super) struct PopupFrame {
    pub opacity: f32,
    pub background: f32,
    pub shadow: f32,
    pub offset: gpui::Pixels,
}

impl PopupMotion {
    fn advance(&mut self, opening: bool, now: Instant, snap: bool) -> Option<PopupFrame> {
        let target = f32::from(opening);
        if snap {
            self.phase = target;
        } else if self.opening == opening
            && let Some(last) = self.last_frame
        {
            let elapsed = now.saturating_duration_since(last).as_secs_f32();
            let step = if opening {
                elapsed / 0.16
            } else {
                -elapsed / 0.128
            };
            self.phase = (self.phase + step).clamp(0., 1.);
        }
        self.opening = opening;
        self.last_frame = (self.phase != target).then_some(now);
        if !opening && self.phase == 0. {
            return None;
        }
        let opacity = ease(self.phase);
        Some(PopupFrame {
            opacity,
            background: ease((self.phase * 1.5).min(1.)),
            shadow: ease((self.phase * 3. - 2.).max(0.)),
            offset: px(6. * (1. - opacity)),
        })
    }

    pub fn frame(&mut self, opening: bool, window: &Window, cx: &App) -> Option<PopupFrame> {
        let snap = cx.reduce_motion() || (!opening && !window.is_window_active());
        let frame = self.advance(opening, cx.background_executor().now(), snap)?;
        if self.last_frame.is_some() {
            window.request_animation_frame();
        }
        Some(frame)
    }
}

#[derive(Default)]
struct Fade {
    start: Option<Instant>,
    from: f32,
    target: bool,
}

impl Fade {
    fn sample(&mut self, now: Instant, enter: u64, leave: u64) -> f32 {
        let end = f32::from(self.target);
        let Some(start) = self.start else {
            return end;
        };
        let duration = Duration::from_millis(if self.target { enter } else { leave });
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= duration {
            self.start = None;
            return end;
        }
        self.from + (end - self.from) * ease(elapsed.div_duration_f32(duration))
    }

    fn update(&mut self, target: bool, now: Instant, enter: u64, leave: u64, snap: bool) -> f32 {
        if snap {
            self.start = None;
            self.target = target;
            return f32::from(target);
        }
        let current = self.sample(now, enter, leave);
        if self.target != target {
            self.from = current;
            self.start = (current != f32::from(target)).then_some(now);
            self.target = target;
        }
        current
    }

    fn running(&self) -> bool {
        self.start.is_some()
    }
}

#[derive(Default)]
struct Pointer {
    hover: Cell<bool>,
    press: Cell<bool>,
}

#[derive(Default)]
struct ControlState {
    pointer: Rc<Pointer>,
    focus: Option<FocusHandle>,
    hover: Fade,
    press: Fade,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Feedback {
    pub hover: f32,
    pub press: f32,
    pub focused: bool,
}

impl Feedback {
    pub fn fill(self, hover: Rgba, pressed: Rgba) -> Rgba {
        let alpha = hover.a * self.hover;
        hover.alpha(alpha + (pressed.a - alpha) * self.press)
    }

    pub fn ink(self, colors: Palette) -> Rgba {
        colors.muted.blend(colors.text.alpha(self.hover))
    }
}

#[derive(PartialEq)]
pub(super) enum Target {
    Control,
    Choice {
        handle: Rc<OnceCell<FocusHandle>>,
        stop: bool,
    },
    Primary,
    Trailing,
    Menu,
    FadingMenu,
    Input,
}

pub(super) fn outline<Element: Styled + ParentElement>(
    element: Element,
    color: Rgba,
    radius: f32,
) -> Element {
    element.relative().child(
        div()
            .id("keyboard-ring")
            .debug_selector(|| "keyboard-ring".into())
            .absolute()
            .inset_0()
            .rounded(px(radius))
            .border_2()
            .border_color(color),
    )
}

#[derive(IntoElement)]
struct Responsive<Paint: FnOnce(Stateful<Div>, Feedback) -> Stateful<Div> + 'static> {
    element: Stateful<Div>,
    target: Target,
    colors: Palette,
    paint: Paint,
}

pub(super) fn respond(
    element: Stateful<Div>,
    colors: Palette,
    target: Target,
    paint: impl FnOnce(Stateful<Div>, Feedback) -> Stateful<Div> + 'static,
) -> impl IntoElement {
    Responsive {
        element,
        target,
        colors,
        paint,
    }
}

impl<Paint> RenderOnce for Responsive<Paint>
where
    Paint: FnOnce(Stateful<Div>, Feedback) -> Stateful<Div> + 'static,
{
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.target == Target::FadingMenu {
            return (self.paint)(self.element, Feedback::default());
        }
        let id = gpui::Element::id(&self.element).expect("interactive control id");
        window.with_global_id(id, |global_id, window| {
            window.with_element_state(global_id, |state: Option<ControlState>, window| {
                let mut state = state.unwrap_or_default();
                let mut element = self.element;
                let active = window.is_window_active();
                let keyboard = window.last_input_was_keyboard();
                if !active && let Some(ElementId::Name(name)) = gpui::Element::id(&element) {
                    element.interactivity().element_id = Some(ElementId::NamedInteger(name, 0));
                }
                let focused = if matches!(self.target, Target::Menu | Target::Input) {
                    false
                } else {
                    let mut handle = state
                        .focus
                        .get_or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true))
                        .clone();
                    if let Target::Choice { handle: slot, stop } = &self.target {
                        handle = handle.tab_stop(*stop);
                        slot.get_or_init(|| handle.clone());
                    }
                    element = element.track_focus(&handle);
                    active && keyboard && handle.is_focused(window)
                };
                let pointer = &state.pointer;
                if !active {
                    pointer.hover.set(false);
                }
                let inside = window.is_window_hovered() || cx.is_test();
                let snap = !active || !inside || keyboard || window.last_input_was_touch();
                if snap {
                    pointer.press.set(false);
                }
                let now = cx.background_executor().now();
                let immediate = snap || cx.reduce_motion();
                let feedback = Feedback {
                    hover: state.hover.update(
                        !snap && pointer.hover.get(),
                        now,
                        100,
                        80,
                        immediate || (self.target == Target::Menu && !pointer.hover.get()),
                    ),
                    press: state
                        .press
                        .update(pointer.press.get(), now, 50, 100, immediate),
                    focused,
                };
                if state.hover.running() || state.press.running() {
                    window.request_animation_frame();
                }
                let hover = pointer.clone();
                let element = element
                    .on_hover(move |over, window, _| {
                        if active && hover.hover.replace(*over) != *over && !snap {
                            window.refresh();
                        }
                    })
                    .when(self.target != Target::Input, |element| {
                        let down = pointer.clone();
                        let up = pointer.clone();
                        let outside = pointer.clone();
                        element
                            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                                down.press.set(true);
                                window.refresh();
                            })
                            .capture_any_mouse_up(move |event, window, _| {
                                if event.button == MouseButton::Left && up.press.replace(false) {
                                    window.refresh();
                                }
                            })
                            .on_mouse_up_out(MouseButton::Left, move |_, window, _| {
                                if outside.press.replace(false) {
                                    window.refresh();
                                }
                            })
                    });
                let element = (self.paint)(element, feedback);
                let element = match (focused, self.target) {
                    (true, Target::Control | Target::Choice { .. }) => {
                        outline(element, self.colors.accent, 8.)
                    }
                    (true, Target::Primary) => outline(element, self.colors.on_accent, 8.),
                    _ => element,
                };
                (element, state)
            })
        })
    }
}

struct Marker {
    index: usize,
    from: gpui::Bounds<gpui::Pixels>,
    to: gpui::Bounds<gpui::Pixels>,
    started: Instant,
}

impl Marker {
    fn position(&self, now: Instant) -> gpui::Bounds<gpui::Pixels> {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= Duration::from_millis(180) || self.from == self.to {
            return self.to;
        }
        let progress = ease(elapsed.as_secs_f32() / 0.18);
        let mut bounds = self.to;
        bounds.origin.x = self.from.left() + (self.to.left() - self.from.left()) * progress;
        bounds.size.width =
            self.from.size.width + (self.to.size.width - self.from.size.width) * progress;
        bounds
    }
}

pub(super) fn choices(
    id: &'static str,
    selected: Option<usize>,
    colors: Palette,
    items: impl IntoIterator<Item = impl IntoElement>,
) -> impl IntoElement {
    let measured = Rc::new(Cell::new(None));
    let mark = measured.clone();
    super::row()
        .relative()
        .gap(px(6.))
        .flex_wrap()
        .children(items)
        .on_children_prepainted(move |children, _, _| {
            measured.set(selected.and_then(|index| children.get(index).copied()));
        })
        .id(id)
        .child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let (Some(index), Some(item)) = (selected, mark.get()) else {
                        return;
                    };
                    let mut target = item;
                    target.origin.x += px(10.) - bounds.left();
                    target.origin.y = item.bottom() - bounds.top() - px(4.);
                    target.size = gpui::size((item.size.width - px(20.)).max(px(4.)), px(2.));
                    let now = cx.background_executor().now();
                    window.with_global_id("indicator".into(), |key, window| {
                        window.with_element_state(key, |state: Option<Marker>, window| {
                            let mut marker = state.unwrap_or(Marker {
                                index,
                                from: target,
                                to: target,
                                started: now,
                            });
                            let immediate = cx.reduce_motion() || !window.is_window_active();
                            if marker.index != index || marker.to != target || immediate {
                                let slide = marker.index != index
                                    && marker.to.top() == target.top()
                                    && !immediate;
                                let from = if slide { marker.position(now) } else { target };
                                marker = Marker {
                                    index,
                                    from,
                                    to: target,
                                    started: now,
                                };
                            }
                            let mut current = marker.position(now);
                            if current != target {
                                window.request_animation_frame();
                            }
                            current.origin += bounds.origin;
                            window
                                .paint_quad(gpui::fill(current, colors.text).corner_radii(px(1.)));
                            ((), marker)
                        });
                    });
                },
            )
            .absolute()
            .inset_0(),
        )
}

pub(super) fn reveal(
    element: Div,
    id: impl Into<ElementId>,
    offset: (f32, f32),
) -> impl IntoElement {
    let duration = if offset.0 != 0. { 170 } else { 130 };
    element.with_animation(
        id,
        Animation::new(Duration::from_millis(duration)).with_easing(ease),
        move |element, progress| {
            element
                .relative()
                .left(px(offset.0 * (1. - progress)))
                .top(px(offset.1 * (1. - progress)))
                .opacity(0.35 + 0.65 * progress)
        },
    )
}

const SWITCH: SpringConfig = SpringConfig::new(2500., 100., 1.);

pub(super) fn chevron(color: Rgba, expanded: bool) -> impl IntoElement {
    Icon::chevron(color).with_spring(
        "chevron",
        SpringAnimation::new(SWITCH)
            .to(if expanded { 1f32 } else { 0. })
            .with_epsilon(0.005),
        |icon, progress| {
            icon.with_transformation(Transformation::rotate(radians(
                std::f32::consts::PI * progress,
            )))
        },
    )
}

pub(super) fn toggle(
    colors: Palette,
    selected: bool,
    large: bool,
    feedback: Feedback,
) -> impl IntoElement {
    let (width, height, inset) = if large {
        (76., 42., 4.)
    } else {
        (38., 22., 3.)
    };
    let diameter = height - inset * 2.;
    let target = if selected { 1f32 } else { 0f32 };
    let stretch = feedback.press * if large { 3. } else { 1.5 };
    let track = div()
        .flex_shrink_0()
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .debug_selector(|| "switch-track".into())
        .with_spring(
            "track",
            SpringAnimation::new(SWITCH).to(target).with_epsilon(0.003),
            move |track, progress| {
                let position = progress.clamp(0., 1.);
                track
                    .bg(colors
                        .track
                        .blend(colors.accent.alpha(position))
                        .blend(colors.text.alpha(0.09 * feedback.hover)))
                    .relative()
                    .child(
                        div()
                            .id("knob")
                            .debug_selector(|| "switch-knob".into())
                            .absolute()
                            .top(px(inset))
                            .left(px(inset + (width - height - stretch) * position))
                            .rounded_full()
                            .w(px(diameter + stretch))
                            .h(px(diameter))
                            .bg(colors.knob.blend(colors.on_accent.alpha(position)))
                            .shadow_sm(),
                    )
            },
        );
    div()
        .flex_shrink_0()
        .p(px(4.))
        .m(px(-4.))
        .child(track)
        .when(feedback.focused, |area| {
            outline(area, colors.accent, height)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::SpringState;

    #[test]
    fn feedback_reverses_from_current_value_and_goes_idle() {
        let mut fade = Fade::default();
        let start = Instant::now();
        let mut sample = |elapsed, target, reduced| {
            fade.update(
                target,
                start + Duration::from_millis(elapsed),
                100,
                80,
                reduced,
            )
        };
        assert_eq!(sample(0, true, false), 0.);
        let partial = sample(30, true, false);
        assert!(partial > 0. && partial < 1.);
        assert_eq!(sample(30, false, false), partial);
        assert!(sample(60, false, false) < partial);
        assert_eq!(sample(110, false, false), 0.);
        assert_eq!(sample(120, true, true), 1.);
        assert!(!fade.running());
    }

    #[test]
    fn popup_motion_reverses_without_jumping() {
        let mut motion = PopupMotion::default();
        let start = Instant::now();
        let opening = motion.advance(true, start, false).unwrap();
        let middle = motion
            .advance(true, start + Duration::from_millis(80), false)
            .unwrap();
        assert!(opening.opacity < middle.opacity && middle.opacity < 1.);

        let reversed = motion
            .advance(false, start + Duration::from_millis(120), false)
            .unwrap();
        assert_eq!(reversed.opacity, middle.opacity);
        let closing = motion
            .advance(false, start + Duration::from_millis(160), false)
            .unwrap();
        assert!(closing.opacity < reversed.opacity && closing.opacity > 0.);
    }

    #[test]
    fn switch_settles_and_reverses_without_overshoot() {
        let at_rest = SpringState {
            position: 0.,
            velocity: 0.,
        };
        let middle = SWITCH.step(at_rest, 1., 0.035);
        assert!((0.25..0.75).contains(&middle.position));
        let reversed = SWITCH.step(middle, 0., 0.05);
        assert!((0.0..middle.position).contains(&reversed.position));
        assert!(SWITCH.is_settled(SWITCH.step(at_rest, 1., 0.18), 1., 0.003));
        assert_eq!((ease(0.), ease(1.)), (0., 1.));
    }
}
