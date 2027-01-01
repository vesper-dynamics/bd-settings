//! Settings as a panel growing out of the shell's quick settings.
//! The surface has its full size throughout; only the visible part moves.
//! The shell owns quick settings and hears about each step over stdout;
//! `bd_desktop::settings_panel` describes the conversation.
use super::ControlCenter;
use bd_desktop::settings_panel::{self as link, PanelRequest};
use bd_gui::{
    Role, canvas_bg, color,
    motion::{MORPH, MotionValue},
};
use bd_gui::{
    prelude::*,
    ui::{
        App, AsyncApp, Context, Div, Entity, EventEmitter, FocusHandle, KeyDownEvent, MouseButton,
        MouseMoveEvent, Pixels, Point, QuitMode, WeakEntity, Window, WindowHandle, div, px,
    },
};
use std::time::{Duration, Instant};

/// Where the pages are shown now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Panel,
    /// Leaving the panel; its ordinary window is not open yet.
    Moving,
    Window,
}
/// What a page or its header asks of the panel around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Back,
    Window,
    /// The header was pressed here; moving on pulls the panel loose.
    Grip(Point<Pixels>),
}
impl EventEmitter<Ask> for ControlCenter {}

/// File pickers and password prompts are ordinary windows, which the panel
/// would cover. Continue once Settings is an ordinary window itself.
pub async fn uncover(view: &WeakEntity<ControlCenter>, cx: &mut AsyncApp) {
    let _ = view.update(cx, |v, cx| {
        if v.place == Place::Panel {
            cx.emit(Ask::Window);
        }
    });
    while view
        .update(cx, |v, _| v.place != Place::Window)
        .unwrap_or(false)
    {
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
    }
}

struct Grown {
    control: Entity<ControlCenter>,
    request: PanelRequest,
    /// Escape works before anything on the page is focused.
    focus: FocusHandle,
    /// 0 is exactly quick settings, 1 is full Settings.
    extent: MotionValue,
    ready: bool,
    shrinking: bool,
    grip: Option<Point<Pixels>>,
    /// The button that pulled the panel loose is still down. The compositor
    /// ends a drag whose first surface is gone, so stay, unseen, until then.
    held: bool,
    /// Going back once more gives up unsaved changes.
    warned: bool,
}

/// Open `control` as the panel the shell asked for.
pub fn open(control: Entity<ControlCenter>, request: PanelRequest, cx: &mut App) {
    control.update(cx, |v, _| v.place = Place::Panel);
    let shown = control.clone();
    let opening = cx.open_window(request.options(), move |window, cx| {
        let panel = cx.new(|cx| Grown::new(shown, request, cx));
        window.focus(&panel.read(cx).focus.clone(), cx);
        panel
    });
    // A click elsewhere removes the surface. Unsaved work moves to a window,
    // so this process, not its last window, decides when to end.
    cx.set_quit_mode(QuitMode::Explicit);
    let kept = control.clone();
    cx.on_window_closed(move |cx, _| {
        if cx.windows().is_empty() && kept.read(cx).place != Place::Moving {
            if kept.read(cx).place == Place::Panel && kept.read(cx).unsaved(cx) {
                to_window(kept.clone(), None, false, cx);
            } else {
                finish(&kept, cx);
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let Ok(panel) = opening.await else {
            // The shell notices the exit and opens an ordinary window.
            eprintln!("Cannot open the Settings panel");
            return cx.update(|cx| cx.quit());
        };
        cx.update(|cx| {
            cx.subscribe(&control, move |control, ask, cx| match ask {
                Ask::Window => to_window(control, Some(panel), false, cx),
                Ask::Grip(at) => {
                    let _ = panel.update(cx, |p, _, _| p.grip = Some(*at));
                }
                Ask::Back => {
                    let _ = panel.update(cx, |p, _, cx| p.back(cx));
                }
            })
            .detach();
        });
        let mut messages = link::receive(std::io::stdin());
        while let Ok(message) = messages.recv().await {
            if message == link::WINDOW {
                cx.update(|cx| to_window(control.clone(), Some(panel), false, cx));
            }
        }
        // The shell has quick settings back, closed the panel, or is gone.
        cx.update(|cx| {
            if control.read(cx).place != Place::Panel {
                return;
            }
            let back = panel.update(cx, |p, w, _| {
                w.remove_window();
                p.shrinking
            });
            if back.unwrap_or(false) {
                control.update(cx, |v, _| v.place = Place::Window);
            }
        });
    })
    .detach();
}

/// Leave once a change already asked for has reached the system.
fn finish(control: &Entity<ControlCenter>, cx: &mut App) {
    let control = control.downgrade();
    cx.spawn(async move |cx| {
        for _ in 0..50 {
            if !control.update(cx, |v, _| v.busy).unwrap_or(false) {
                break;
            }
            cx.background_executor()
                .timer(Duration::from_millis(20))
                .await;
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// The same pages, drafts included, in an ordinary window. It takes the place
/// and size of the panel and, while `held`, follows the pointer.
fn to_window(
    control: Entity<ControlCenter>,
    panel: Option<WindowHandle<Grown>>,
    held: bool,
    cx: &mut App,
) {
    if control.read(cx).place != Place::Panel {
        return;
    }
    control.update(cx, |v, _| v.place = Place::Moving);
    let shown = control.clone();
    cx.spawn(async move |cx| {
        let size = panel.and_then(|p| p.update(cx, |_, w, _| w.viewport_size()).ok());
        let opening = cx.update(|cx| super::open_window(cx, size, move |_| shown));
        let window = match opening.await {
            Ok(window) => window,
            Err(error) => {
                eprintln!("Cannot open Settings: {error}");
                return cx.update(|cx| cx.quit());
            }
        };
        // The panel stays until the window has been drawn beneath it.
        let _ = window.update(cx, |v, w, cx| {
            v.place = Place::Window;
            cx.notify();
            w.on_next_frame(move |w, _| {
                w.on_next_frame(move |w, cx| {
                    if held {
                        w.start_window_move();
                    }
                    if let Some(panel) = panel {
                        let _ = panel.update(cx, |p, w, cx| p.leave(w, cx));
                    }
                    link::send(std::io::stdout(), link::WINDOW);
                    cx.activate(true);
                });
                w.refresh();
            });
        });
    })
    .detach();
}

impl Grown {
    fn new(control: Entity<ControlCenter>, request: PanelRequest, cx: &mut Context<Self>) -> Self {
        cx.observe(&control, |_, _, cx| cx.notify()).detach();
        let now = Instant::now();
        Self {
            control,
            request,
            focus: cx.focus_handle(),
            extent: MotionValue::new(0., now),
            ready: false,
            shrinking: false,
            grip: None,
            held: false,
            warned: false,
        }
    }
    /// Close once Settings has its window and nothing is being dragged.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.held && self.control.read(cx).place == Place::Window {
            window.remove_window();
        }
        cx.notify();
    }
    fn released(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.grip = None;
        if std::mem::take(&mut self.held) {
            self.leave(window, cx);
        }
    }
    fn back(&mut self, cx: &mut Context<Self>) {
        if self.shrinking || self.control.read(cx).modal.is_open() {
            return;
        }
        if !self.warned && self.control.read(cx).unsaved(cx) {
            self.warned = true;
            return self.control.update(cx, |v, cx| {
                v.status = "You have unsaved changes. Go back again to discard them.".into();
                cx.notify();
            });
        }
        self.shrinking = true;
        self.extent.retarget(0., duration(cx), Instant::now());
        cx.notify();
        // Quick settings fades in over the shrinking panel, and the shell then
        // ends it. Never linger if the shell cannot take over.
        link::send(std::io::stdout(), link::BACK);
        let control = self.control.clone();
        cx.spawn(async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            cx.update(|cx| finish(&control, cx));
        })
        .detach();
    }
}

fn duration(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        MORPH
    }
}

/// Visible left edge, width and height at this point of the growth.
fn visible(request: &PanelRequest, extent: f32) -> (f32, f32, f32) {
    let (x, w, h) = request.from;
    let mix = |from: f32, to: f32| from + (to - from) * extent;
    (mix(x, 0.), mix(w, request.width), mix(h, request.height))
}

impl Render for Grown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        if !self.ready && !self.shrinking {
            // Starts on the first frame, so a slow start is never skipped.
            self.extent.retarget(1., duration(cx), now);
        }
        let extent = self.extent.value(now).clamp(0., 1.);
        if self.extent.moving(now) {
            window.request_animation_frame();
        }
        // Fade in over quick settings, which leaves once it is covered.
        let covered = self.ready || self.shrinking || extent > 0.2;
        if covered && !self.ready && !self.shrinking {
            self.ready = true;
            window.on_next_frame(|_, _| link::send(std::io::stdout(), link::READY));
        }
        // The shell reserves room for its bars, so the surface may be smaller.
        let request = PanelRequest {
            height: f32::from(window.viewport_size().height).min(self.request.height),
            ..self.request
        };
        let (left, width, height) = visible(&request, extent);
        let bottom = request.bottom;
        let edge = |d: Div| if bottom { d.bottom_0() } else { d.top_0() };
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .on_mouse_move(cx.listener(|v, event: &MouseMoveEvent, window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    v.released(window, cx);
                }
                let moved = v
                    .grip
                    .is_some_and(|at| (event.position - at).magnitude() > 6.);
                if moved && !v.shrinking {
                    v.grip = None;
                    v.held = true;
                    let panel = window.window_handle().downcast();
                    to_window(v.control.clone(), panel, true, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, _, window, cx| v.released(window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|v, _, window, cx| v.released(window, cx)),
            )
            .on_key_down(cx.listener(|v, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && !window.default_prevented() {
                    window.prevent_default();
                    cx.stop_propagation();
                    v.back(cx);
                }
            }))
            .when(self.control.read(cx).place != Place::Window, |d| {
                d.child(
                    edge(div().absolute())
                        .left(px(left))
                        .w(px(width))
                        .h(px(height))
                        .rounded(px(16.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(color(Role::Border).opacity(0.75))
                        .bg(canvas_bg())
                        .opacity(if covered { 1. } else { extent / 0.2 })
                        .child(
                            // The pages keep still while more of them appears.
                            edge(div().absolute())
                                .left(px(-left))
                                .w(px(request.width))
                                .h(px(request.height))
                                .opacity(extent)
                                .child(self.control.clone()),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn growth_runs_from_quick_settings_to_the_whole_panel() {
        let request = PanelRequest {
            bottom: false,
            left: 152.,
            margin: 56.,
            width: 1120.,
            height: 720.,
            from: (700., 420., 260.),
        };
        assert_eq!(visible(&request, 0.), request.from);
        assert_eq!(visible(&request, 1.), (0., 1120., 720.));
        let (x, w, _) = visible(&request, 0.5);
        assert_eq!(x + w, 1120.); // the shared right edge never moves
    }
}
