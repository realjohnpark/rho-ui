//! Buttons of a row that show once the person reaches for them: while the
//! pointer is on the row, once a finger taps it, as a finger can't hover, or
//! while the keyboard is on one of them.

use std::{cell::Cell, rc::Rc};

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement as _, Pixels,
    Rems, RenderOnce, SharedString, Styled, Window,
};

use crate::{design::FINGER, window_fit::Room};

/// What ties a row to its [`OnReach`] buttons. Make one per row as it is
/// built, give it to the buttons, then make the row itself with [`Self::row`].
pub(crate) struct Reach {
    group: &'static str,
    /// Whether a finger last tapped the row, which tells its buttons as it
    /// is drawn, before them.
    tapped: Rc<Cell<bool>>,
}

impl Reach {
    /// Of a row that is a hover group `group`.
    pub(crate) fn new(group: &'static str) -> Self {
        Self {
            group,
            tapped: Rc::default(),
        }
    }

    /// `element` as the row, named `id` among its siblings.
    pub(crate) fn row<E: InteractiveElement + IntoElement + 'static>(
        self,
        id: impl Into<SharedString>,
        element: E,
    ) -> impl IntoElement {
        Row {
            id: id.into(),
            reach: self,
            element,
        }
    }
}

/// `control`, drawn small in a line under text, which a finger hits on a
/// phone's page: as wide as one, and `while_shown` as tall, over the text.
/// While hidden it keeps to its line, or it would take the text's taps.
/// `None` is for one drawn only where it shows.
pub(crate) fn over_text<E: Styled + IntoElement + 'static>(
    control: E,
    while_shown: Option<&Reach>,
) -> impl IntoElement {
    OverText {
        control,
        tapped: while_shown.map(|reach| Rc::clone(&reach.tapped)),
    }
}

/// The height of the line that [`over_text`]'s controls are centered in.
pub(crate) const LINE: Rems = Rems(1.5);

#[derive(IntoElement)]
struct OverText<E: Styled + IntoElement + 'static> {
    control: E,
    tapped: Option<Rc<Cell<bool>>>,
}

impl<E: Styled + IntoElement + 'static> RenderOnce for OverText<E> {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        if Room::of(window) == Room::Sides {
            return self.control;
        }
        let shown = self.tapped.is_none_or(|tapped| tapped.get());
        let above = (FINGER - LINE.to_pixels(window.rem_size())).max(Pixels::ZERO);
        // Only upward: a press under the row counts as one beside it, which
        // hides the control before the finger lifts.
        (self.control.min_w(FINGER)).when(shown, |it| it.min_h(FINGER).mt(-above).pt(above))
    }
}

#[derive(IntoElement)]
struct Row<E: InteractiveElement + IntoElement + 'static> {
    id: SharedString,
    reach: Reach,
    element: E,
}

impl<E: InteractiveElement + IntoElement + 'static> RenderOnce for Row<E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tapped = window.use_keyed_state((ElementId::from(self.id), "tapped"), cx, |_, _| false);
        // Hover comes back with a mouse, and the next tap is a first one.
        if !window.last_input_was_touch() && *tapped.read(cx) {
            tapped.update(cx, |tapped, _| *tapped = false);
        }
        let shows = *tapped.read(cx);
        self.reach.tapped.set(shows);
        let set = move |to: bool, cx: &mut App| {
            tapped.update(cx, |tapped, cx| {
                if std::mem::replace(tapped, to) != to {
                    cx.notify();
                }
            });
        };
        let leave = set.clone();
        self.element
            .group(self.reach.group)
            .capture_any_mouse_down(move |_, window, cx| {
                if window.last_input_was_touch() {
                    set(true, cx);
                }
            })
            .when(shows, |this| {
                this.on_mouse_down_out(move |_, _, cx| leave(false, cx))
            })
    }
}

/// What hidden buttons do with their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Kept,
    Given,
}

/// Buttons in a [`Reach`]'s row, drawn only while it is reached for. They
/// keep their place while hidden, unless they give it up
/// ([`Self::gives_way`]), and a finger can't press them there.
#[derive(IntoElement)]
pub(crate) struct OnReach {
    id: SharedString,
    group: &'static str,
    tapped: Rc<Cell<bool>>,
    /// `false` keeps them hidden whatever is on them.
    live: bool,
    place: Place,
    buttons: AnyElement,
}

impl OnReach {
    pub(crate) fn new(
        id: impl Into<SharedString>,
        reach: &Reach,
        buttons: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            group: reach.group,
            tapped: Rc::clone(&reach.tapped),
            live: true,
            place: Place::Kept,
            buttons: buttons.into_any_element(),
        }
    }

    /// Takes no room while they are hidden. The pointer on the row doesn't
    /// show them then, as what is under it would move: only a tap does.
    pub(crate) fn gives_way(self) -> Self {
        Self {
            place: Place::Given,
            ..self
        }
    }

    /// Keeps them hidden whatever is on them.
    pub(crate) fn hidden(self) -> Self {
        Self {
            live: false,
            ..self
        }
    }
}

impl RenderOnce for OnReach {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Around the buttons, to tell when one of them has the keyboard.
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.contains_focused(window, cx);
        let shown = self.live && (focused || self.tapped.get());
        if !shown && self.place == Place::Given {
            return div().into_any_element();
        }
        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex_none()
            .track_focus(&focus)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .opacity(if shown { 1. } else { 0. })
            .when(self.live, |this| {
                this.group_hover(self.group, |style| style.opacity(1.))
            })
            .child(self.buttons)
            // Over the hidden buttons, so it has a finger's tap before them.
            .when(!shown, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .on_any_mouse_down(|_, window, cx| {
                            if window.last_input_was_touch() {
                                cx.stop_propagation();
                            }
                        }),
                )
            })
            .into_any_element()
    }
}
