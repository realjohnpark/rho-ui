//! How a session or a draft shares a phone's page ([`Room::Page`]), of which
//! the phone's own keyboard leaves half upright, and a few lines on its side.
//!
//! What the user writes in ([`Writes`]) comes first. A request that waits
//! gets the room of the message under it, which keeps to one line, until
//! the user writes the message: then the request folds to its header. In a
//! page the keyboard leaves little of ([`CRAMPED`]), the field has it alone.

use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    rems, AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Rems,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::{
    composer::{Beside, CRAMPED, FOCUS_RING},
    design::space,
    input_card::Shape,
    view_focus::ViewFocus,
    window_fit::Room,
};

/// The share of a phone's page a request takes at most: more than in a
/// window ([`crate::input_card::CARD_MAX_SHARE`]), as the message under it
/// gives way. At 731 px it leaves the transcript five lines.
const CARD_SHARE: f32 = 0.7;

/// What a field with the page to itself leaves, in rems: the footer's edges
/// ([`Page::is_cramped`]), then a folded request, with the gap under it, and
/// a line of what went wrong, with its own.
const EDGES: f32 = 0.75;
const FOLDED: f32 = 2.75;
const NOTICE: f32 = 2.5;

/// What the user writes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Writes {
    /// The composer.
    Message,
    /// A field of the request that waits.
    Answer,
    /// The find bar.
    Find,
}

/// Whether the user writes the message of a view with `focus`, as
/// [`Writes::Message`]. A menu opened from the composer takes the keyboard,
/// and would go with its button, so one who wrote it `before` still does.
pub(crate) fn writes_message(
    before: Option<Writes>,
    focus: &ViewFocus,
    window: &Window,
    cx: &App,
) -> Option<Writes> {
    let in_menu = before == Some(Writes::Message) && focus.is_elsewhere(window, cx);
    (in_menu || focus.in_message(window, cx)).then_some(Writes::Message)
}

/// A phone's page, as the view in it shares it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Page {
    writes: Option<Writes>,
    /// Whether a request waits.
    asks: bool,
    /// Its height, in rems.
    height: f32,
}

impl Page {
    /// The page of a phone where the user `writes`; `None` in any other
    /// window.
    pub(crate) fn of(window: &Window, writes: Option<Writes>) -> Option<Self> {
        (Room::of(window) == Room::Page).then(|| Self {
            writes,
            asks: false,
            height: window.viewport_size().height / window.rem_size(),
        })
    }

    /// The page with a request that waits on it.
    pub(crate) fn asking(self) -> Self {
        Self { asks: true, ..self }
    }

    /// Whether what the user writes in has the page to itself.
    pub(crate) fn is_cramped(self) -> bool {
        self.writes.is_some() && self.height < CRAMPED
    }

    /// Whether the find bar has the page to itself, with the transcript.
    pub(crate) fn finds_alone(self) -> bool {
        self.is_cramped() && self.writes == Some(Writes::Find)
    }

    /// Whether the composer shows.
    pub(crate) fn has_composer(self) -> bool {
        !(self.is_cramped() && self.writes == Some(Writes::Answer))
    }

    /// How much of the request shows.
    pub(crate) fn card(self) -> Shape {
        match self.writes {
            Some(Writes::Message | Writes::Find) => Shape::Folded,
            Some(Writes::Answer) if self.is_cramped() => Shape::Cramped,
            Some(Writes::Answer) | None => Shape::Whole,
        }
    }

    /// The most of the page the request takes; in a short one, what it needs.
    pub(crate) fn card_most(self) -> Option<Rems> {
        (self.height >= CRAMPED && self.card() == Shape::Whole)
            .then(|| rems(self.height * CARD_SHARE))
    }

    /// What the composer makes room for.
    pub(crate) fn beside(self) -> Beside {
        if self.asks && self.writes != Some(Writes::Message) {
            Beside::Busy
        } else {
            Beside::Nothing
        }
    }

    /// The most of the page the composer takes, where that isn't its usual
    /// share: all of a cramped one, but for what must show over it.
    pub(crate) fn composer_most(self, notices: Notices) -> Option<Rems> {
        self.is_cramped().then(|| {
            let folded = if self.asks { FOLDED } else { 0. };
            let notice = match notices {
                Notices::None => 0.,
                Notices::Some => NOTICE + space::SIBLING.0,
            };
            rems(self.height - EDGES - folded - notice)
        })
    }
}

/// Whether the view in the main pane has its title bar, which the button that
/// opens the sidebar lies on ([`crate::app`]'s `over.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitleBar {
    Shown,
    Hidden,
}

impl TitleBar {
    /// A view's in `page`; [`Self::Shown`] in any other window.
    pub(crate) fn on(page: Option<Page>) -> Self {
        if page.is_some_and(Page::is_cramped) {
            Self::Hidden
        } else {
            Self::Shown
        }
    }
}

/// Whether something went wrong that shows over the composer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notices {
    None,
    Some,
}

impl Notices {
    pub(crate) fn of(notices: &[AnyElement]) -> Self {
        if notices.is_empty() {
            Self::None
        } else {
            Self::Some
        }
    }
}

/// `notices` one under the other; in a phone's `page` they scroll in what it
/// has left for them. Under one ID either way, so a button in one keeps the
/// keyboard as the phone turns.
pub(crate) fn notices(notices: Vec<AnyElement>, page: Option<Page>) -> impl IntoElement {
    v_flex()
        .id("session-notices")
        .gap(space::SIBLING)
        .when(page.is_some(), |this| {
            // What scrolls cuts off the focus ring of a button at its edge.
            (this.p(FOCUS_RING).m(-FOCUS_RING))
                .min_h(rems(NOTICE))
                .overflow_y_scroll()
        })
        .children(notices)
}
