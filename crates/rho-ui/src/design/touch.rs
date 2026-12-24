//! Sizes for a finger. On a phone's page ([`Room::Page`]) a control takes
//! at least [`FINGER`] of touch area; in a wider window it is drawn as its
//! `Size` says, to the pixel.
//!
//! [`Button`], [`Switch`] and [`Clipboard`] are Kit's with that built in,
//! and [`TouchMenu::row`] adds a menu's row so; `clippy.toml` keeps the rest
//! of the crate from Kit's own. Every other control ends its chain with one of
//! [`Touch`]'s methods, which says how it grows ([`Reach`]). Each finds the
//! room as it draws, so nothing has to hand it the window.

use std::{rc::Rc, time::Duration};

use gpui_kit::component::{
    button::{self, ButtonRounded, ButtonVariant, ButtonVariants},
    h_flex,
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    switch, ActiveTheme as _, Disableable, FocusableExt, Icon, IconName, Placement, Selectable,
    Sizable, Size,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, rems, Action, AnyElement, App, ClickEvent, ClipboardItem, Div, ElementId, FocusHandle,
    InteractiveElement, Interactivity, IntoElement, ParentElement, Pixels, Rems, RenderOnce,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
};

use crate::window_fit::Room;

/// The side of what a finger hits without hitting its neighbour, by
/// Apple's design guide.
#[expect(
    clippy::disallowed_methods,
    reason = "a finger's width doesn't follow the UI scale"
)]
pub(crate) const FINGER: Pixels = px(44.);

/// The height of controls beside each other in a page under
/// [`SHORT_REMS`]: a finger needs [`FINGER`] only the way its neighbours lie.
#[expect(
    clippy::disallowed_methods,
    reason = "a finger's width doesn't follow the UI scale"
)]
const FINGER_ACROSS: Pixels = px(40.);

/// The height of a page as low as a phone's on its side, or over its
/// keyboard: 512 px.
const SHORT_REMS: f32 = 32.;

fn is_short(window: &Window) -> bool {
    window.viewport_size().height < rems(SHORT_REMS).to_pixels(window.rem_size())
}

/// The height, on a phone's page, of a row of controls beside each other.
pub(crate) fn beside_height(window: &Window) -> Pixels {
    if is_short(window) {
        FINGER_ACROSS
    } else {
        FINGER
    }
}

/// The margin above and under a row of [`beside_height`] whose controls are
/// drawn at `size`: in a short page it grows into the space around it, which
/// must be that big, and leaves the rest of the page its room.
pub(crate) fn beside_margin(size: Size, window: &Window) -> Pixels {
    let drawn = rems(icon_side(size)).to_pixels(window.rem_size());
    match Room::of(window) {
        Room::Page if is_short(window) => (drawn - FINGER_ACROSS).min(Pixels::ZERO) / 2.,
        Room::Page | Room::Sides => Pixels::ZERO,
    }
}

/// The side of an icon's button of `size`, Kit's (gpui-component 1.1.0's
/// `button/button.rs`).
const fn icon_side(size: Size) -> f32 {
    match size {
        Size::XSmall => 1.25,
        Size::Small => 1.5,
        Size::Medium | Size::Large | Size::Size(_) => 2.,
    }
}

/// `drawn`, or a finger's height or width where that is more, on a phone's
/// page: for what is measured from its controls.
pub(crate) fn touch_size(drawn: Rems, window: &Window) -> Pixels {
    let drawn = drawn.to_pixels(window.rem_size());
    match Room::of(window) {
        Room::Sides => drawn,
        Room::Page => drawn.max(FINGER),
    }
}

/// How much wider a finger's icon button of `size` is than its own, on a
/// phone's page.
pub(crate) fn touch_growth(size: Size, window: &Window) -> Pixels {
    let drawn = rems(icon_side(size));
    touch_size(drawn, window) - drawn.to_pixels(window.rem_size())
}

/// The padding, on a phone's page, that makes `line` a finger's height:
/// for what a least height would leave at its top.
pub(crate) fn touch_pad(line: Pixels, window: &Window) -> Pixels {
    match Room::of(window) {
        Room::Sides => Pixels::ZERO,
        Room::Page => (FINGER - line).max(Pixels::ZERO) / 2.,
    }
}

/// The size of a Kit list, which sets only its search box's: a finger's
/// height on a phone's page.
pub(crate) fn search_size(window: &Window) -> Size {
    match Room::of(window) {
        Room::Sides => Size::Medium,
        Room::Page => Size::Large,
    }
}

/// How a control reaches [`FINGER`] on a phone's page.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reach {
    /// In height alone: a row or a field, as wide as what holds it.
    Row,
    /// Each way: one of several beside each other ([`beside_height`]).
    Area,
    /// By padding above and under its words' first line, which Kit keeps at
    /// its top: a checkbox or a radio with a label.
    Line,
    /// In height, with what holds it padding it this much, above and below
    /// together: what fills a row of Kit's command palette.
    Within(Rems),
    /// Over what is around it, which must take no clicks of its own, as
    /// both would take one: a checkbox alone, which keeps its place.
    Mark,
    /// As [`Self::Mark`], for an icon's button of this size.
    Over(Size),
}

/// The first line of a labelled checkbox or radio: Kit's small text at a
/// line height of 1.25 (gpui-component 1.1.0's `checkbox.rs`).
const LABEL_LINE_REMS: f32 = 0.875 * 1.25;

/// The side of Kit's medium checkbox.
const CHECKBOX_REMS: f32 = 1.;

/// Ends the chain of a control that isn't a [`Button`].
pub(crate) trait Touch: Styled + Sized {
    /// A control sized once, for a part of Kit's that takes nothing but its
    /// own: a tab bar's tabs, a radio group's radios.
    #[must_use]
    fn touch_in(self, reach: Reach, window: &Window) -> Self {
        let pad = |rem: f32| touch_pad(rems(rem).to_pixels(window.rem_size()), window);
        match (Room::of(window), reach) {
            (Room::Sides, _) => self,
            (Room::Page, Reach::Row) => self.min_h(FINGER),
            (Room::Page, Reach::Area) => self.min_h(beside_height(window)).min_w(FINGER),
            (Room::Page, Reach::Line) => self.py(pad(LABEL_LINE_REMS)),
            (Room::Page, Reach::Within(padding)) => {
                self.min_h(FINGER - padding.to_pixels(window.rem_size()))
            }
            (Room::Page, Reach::Mark) => {
                let around = pad(CHECKBOX_REMS);
                self.p(around).m(-around)
            }
            (Room::Page, Reach::Over(size)) => {
                self.min_h(FINGER).min_w(FINGER).m(-pad(icon_side(size)))
            }
        }
    }

    /// See [`Reach::Row`].
    fn touch_row(self) -> Touched<Self>
    where
        Self: IntoElement + 'static,
    {
        Touched::new(self, Reach::Row)
    }

    /// See [`Reach::Area`]. A [`Button`] needs it only where it is a pill;
    /// the rest have it built in.
    fn touch_area(self) -> Touched<Self>
    where
        Self: IntoElement + 'static,
    {
        Touched::new(self, Reach::Area)
    }

    /// See [`Reach::Line`].
    fn touch_line(self) -> Touched<Self>
    where
        Self: IntoElement + 'static,
    {
        Touched::new(self, Reach::Line)
    }

    /// See [`Reach::Mark`].
    fn touch_mark(self) -> Touched<Self>
    where
        Self: IntoElement + 'static,
    {
        Touched::new(self, Reach::Mark)
    }

    /// See [`Reach::Over`].
    fn touch_over(self, size: Size) -> Touched<Self>
    where
        Self: IntoElement + 'static,
    {
        Touched::new(self, Reach::Over(size))
    }
}

impl<E: Styled> Touch for E {}

/// A control sized for a finger as it draws; see [`Touch`].
#[derive(IntoElement)]
pub(crate) struct Touched<E: Styled + IntoElement + 'static> {
    control: E,
    reach: Reach,
}

impl<E: Styled + IntoElement + 'static> Touched<E> {
    fn new(control: E, reach: Reach) -> Self {
        Self { control, reach }
    }
}

impl<E: Styled + IntoElement + 'static> RenderOnce for Touched<E> {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.control.touch_in(self.reach, window)
    }
}

impl<E: Styled + Selectable + IntoElement + 'static> Selectable for Touched<E> {
    fn selected(mut self, selected: bool) -> Self {
        self.control = self.control.selected(selected);
        self
    }

    fn is_selected(&self) -> bool {
        self.control.is_selected()
    }
}

/// Rows a finger hits in a menu.
pub(crate) trait TouchMenu {
    /// As Kit's `item`, but a finger's height on a phone's page.
    ///
    /// Kit gives every row one height (gpui-component 1.1.0's
    /// `menu/popup_menu.rs`, `item_height`) but for those that draw
    /// themselves, so there this draws the row's words.
    #[must_use]
    fn row(self, item: PopupMenuItem, window: &Window) -> Self;
}

impl TouchMenu for PopupMenu {
    #[expect(clippy::disallowed_methods, reason = "the one place that adds rows")]
    fn row(self, item: PopupMenuItem, window: &Window) -> Self {
        self.item(match Room::of(window) {
            Room::Sides => item,
            Room::Page => tall_item(item),
        })
    }
}

fn tall_item(item: PopupMenuItem) -> PopupMenuItem {
    match item {
        PopupMenuItem::Item {
            icon,
            label,
            disabled,
            checked,
            danger,
            action,
            handler,
            is_link: false,
        } => {
            let words = label.clone();
            PopupMenuItem::ElementItem {
                icon,
                accessibility_label: Some(label),
                disabled,
                checked,
                action,
                handler,
                render: Box::new(move |_, cx| {
                    let words = div().min_w_0().truncate().child(words.clone());
                    tall()
                        .when(danger && !disabled, |row| row.text_color(cx.theme().danger))
                        .child(words)
                        .into_any_element()
                }),
            }
        }
        PopupMenuItem::ElementItem {
            icon,
            accessibility_label,
            disabled,
            checked,
            action,
            handler,
            render,
        } => PopupMenuItem::ElementItem {
            icon,
            accessibility_label,
            disabled,
            checked,
            action,
            handler,
            render: Box::new(move |window, cx| tall().child(render(window, cx)).into_any_element()),
        },
        item => item,
    }
}

/// What a menu's row holds, a finger's height.
fn tall() -> Div {
    h_flex().flex_1().min_w_0().min_h(FINGER)
}

/// The icon of a menu's row that opens another: on a phone's page as tall
/// as a finger with the space around it, as only its icon can make such a
/// row of Kit's taller.
pub(crate) fn submenu_icon(icon: impl Into<Icon>, window: &Window) -> Icon {
    let side = rems(MENU_ICON_REMS).to_pixels(window.rem_size());
    icon.into().xsmall().my(touch_pad(side, window))
}

/// The side of a menu's icon, Kit's [`Size::XSmall`] one's.
const MENU_ICON_REMS: f32 = 0.75;

/// Kit's `Button`, which on a phone's page a finger hits: there it takes
/// [`FINGER`] each way, its glyph and text as large as ever. An
/// [`Size::XSmall`] one with words, a pill in a line of text, stays as it is
/// unless [`Touch::touch_area`] ends its chain.
#[derive(IntoElement)]
pub(crate) struct Button {
    kit: button::Button,
    size: Size,
    /// It holds more than an icon.
    worded: bool,
    keep_size: bool,
}

/// Kit's methods of the same names.
macro_rules! as_kit {
    ($($name:ident($($arg:ident: $of:ty),*);)*) => {
        $(pub(crate) fn $name(mut self, $($arg: $of),*) -> Self {
            self.kit = self.kit.$name($($arg),*);
            self
        })*
    };
}

impl Button {
    #[expect(clippy::disallowed_methods, reason = "the one place that makes Kit's")]
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        Self {
            kit: button::Button::new(id),
            size: Size::default(),
            worded: false,
            keep_size: false,
        }
    }

    /// Keeps it at its `Size` on a phone's page too: for one that shows only
    /// under a mouse, over what a finger taps.
    pub(crate) fn keep_size(mut self) -> Self {
        self.keep_size = true;
        self
    }

    pub(crate) fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.kit = self.kit.label(label);
        self.worded = true;
        self
    }

    as_kit! {
        accessibility_label(label: impl Into<SharedString>);
        aria_expanded(expanded: bool);
        compact();
        dropdown_caret(shown: bool);
        icon(icon: impl Into<Icon>);
        loading(loading: bool);
        on_click(handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static);
        on_hover(handler: impl Fn(&bool, &mut Window, &mut App) + 'static);
        outline();
        rounded(rounded: impl Into<ButtonRounded>);
        tab_stop(stops: bool);
        toggled(toggled: bool);
        tooltip(tooltip: impl Into<SharedString>);
        tooltip_placement(placement: Placement);
        tooltip_with_action(
            tooltip: impl Into<SharedString>,
            action: &dyn Action,
            context: Option<&str>
        );
        track_focus(focus: &FocusHandle);
    }

    /// Kit's own, at its size in `window`, for a part of Kit's that takes
    /// nothing else: a notice's action.
    pub(crate) fn into_kit(self, window: &Window) -> button::Button {
        let pill = self.size == Size::XSmall && self.worded;
        if self.keep_size || pill {
            return self.kit;
        }
        self.kit.touch_in(Reach::Area, window)
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        self.into_kit(window)
    }
}

impl Sizable for Button {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self.kit = self.kit.with_size(self.size);
        self
    }
}

impl ButtonVariants for Button {
    fn with_variant(mut self, variant: ButtonVariant) -> Self {
        self.kit = self.kit.with_variant(variant);
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        self.kit.style()
    }
}

impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.kit.extend(elements);
        self.worded = true;
    }
}

impl InteractiveElement for Button {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.kit.interactivity()
    }
}

impl Disableable for Button {
    fn disabled(mut self, disabled: bool) -> Self {
        self.kit = self.kit.disabled(disabled);
        self
    }
}

impl FocusableExt for Button {
    fn focus_ring(mut self, enabled: bool) -> Self {
        self.kit = self.kit.focus_ring(enabled);
        self
    }

    fn is_focus_ring_enabled(&self) -> bool {
        self.kit.is_focus_ring_enabled()
    }
}

impl Selectable for Button {
    fn selected(mut self, selected: bool) -> Self {
        self.kit = self.kit.selected(selected);
        self
    }

    fn is_selected(&self) -> bool {
        self.kit.is_selected()
    }

    fn open(mut self, open: bool) -> Self {
        self.kit = self.kit.open(open);
        self
    }

    fn is_open(&self) -> bool {
        self.kit.is_open()
    }
}

impl DropdownMenu for Button {}

/// The width of a switch's track, Kit's (gpui-component 1.1.0's
/// `switch.rs`).
#[expect(
    clippy::disallowed_methods,
    reason = "Kit's track doesn't follow the UI scale"
)]
const fn track_width(size: Size) -> Pixels {
    match size {
        Size::XSmall | Size::Small => px(28.),
        Size::Large => px(44.),
        Size::Medium | Size::Size(_) => px(36.),
    }
}

/// A switch's click.
type OnToggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Kit's `Switch`, which on a phone's page a finger hits: a click beside its
/// track, which is all Kit's takes one on, switches it too.
#[derive(IntoElement)]
pub(crate) struct Switch {
    id: ElementId,
    kit: switch::Switch,
    size: Size,
    checked: bool,
    disabled: bool,
    on_click: Option<OnToggle>,
}

impl Switch {
    #[expect(clippy::disallowed_methods, reason = "the one place that makes Kit's")]
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            kit: switch::Switch::new(id.clone()),
            id,
            size: Size::default(),
            checked: false,
            disabled: false,
            on_click: None,
        }
    }

    pub(crate) fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.kit = self.kit.accessibility_label(label);
        self
    }

    #[expect(clippy::fn_params_excessive_bools, reason = "as Kit's takes it")]
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.kit = self.kit.checked(checked);
        self.checked = checked;
        self
    }

    pub(crate) fn on_click(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let kit = self.kit.when_some(self.on_click.clone(), |kit, on_click| {
            kit.on_click(move |on, window, cx| {
                // The area around it takes this click too.
                cx.stop_propagation();
                on_click(on, window, cx);
            })
        });
        if Room::of(window) == Room::Sides {
            return kit.into_any_element();
        }
        let next = !self.checked;
        // The track keeps its place across: the area is half on each side.
        h_flex()
            .id((self.id, "touch"))
            .min_h(FINGER)
            .w(FINGER)
            .mx((track_width(self.size) - FINGER) / 2.)
            .justify_center()
            .when_some(
                self.on_click.filter(|_| !self.disabled),
                |area, on_click| area.on_click(move |_, window, cx| on_click(&next, window, cx)),
            )
            .child(kit)
            .into_any_element()
    }
}

impl Sizable for Switch {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self.kit = self.kit.with_size(self.size);
        self
    }
}

impl Disableable for Switch {
    fn disabled(mut self, disabled: bool) -> Self {
        self.kit = self.kit.disabled(disabled);
        self.disabled = disabled;
        self
    }
}

/// Tells what a [`Clipboard`] copies.
type Copied = Rc<dyn Fn(&mut Window, &mut App) -> SharedString>;

/// Kit's `Clipboard`, which on a phone's page a finger hits: Kit's takes no
/// style, so this is its button and behavior on a [`Button`].
#[derive(IntoElement)]
pub(crate) struct Clipboard {
    id: ElementId,
    button: Button,
    named: bool,
    value: Copied,
}

/// How long a [`Clipboard`] shows a check after it copies, as Kit's does.
const COPIED_FOR: Duration = Duration::from_secs(2);

impl Clipboard {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            button: Button::new(id.clone()).ghost().xsmall(),
            id,
            named: false,
            value: Rc::new(|_, _| SharedString::default()),
        }
    }

    pub(crate) fn value(self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value_fn(move |_, _| value.clone())
    }

    pub(crate) fn value_fn(
        mut self,
        value: impl Fn(&mut Window, &mut App) -> SharedString + 'static,
    ) -> Self {
        self.value = Rc::new(value);
        self
    }

    pub(crate) fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.button = self.button.label(label);
        self.named = true;
        self
    }

    pub(crate) fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.button = self.button.tooltip(tooltip);
        self
    }

    pub(crate) fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.button = self.button.accessibility_label(label);
        self.named = true;
        self
    }

    /// See [`Button::keep_size`].
    pub(crate) fn keep_size(mut self) -> Self {
        self.button = self.button.keep_size();
        self
    }
}

impl Styled for Clipboard {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl Sizable for Clipboard {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.button = self.button.with_size(size);
        self
    }
}

impl RenderOnce for Clipboard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state(self.id, cx, |_, _| false);
        let shows_check = *copied.read(cx);
        let value = self.value;
        self.button
            .icon(if shows_check {
                IconName::Check
            } else {
                IconName::Copy
            })
            .when(!self.named, |button| button.accessibility_label("Copy"))
            .when(!shows_check, |button| {
                button.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let text = value(window, cx);
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                    copied.write(cx, true);
                    let copied = copied.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(COPIED_FOR).await;
                        copied.write(cx, false);
                    })
                    .detach();
                })
            })
    }
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the test presses at pixels")]
mod tests {
    use std::cell::Cell;

    use gpui_kit::{point, size, Context, Modifiers, Render, TestAppContext, TestDispatcher};

    use super::*;

    struct Counted(Rc<Cell<usize>>);

    impl Render for Counted {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let switched = Rc::clone(&self.0);
            div().pl(FINGER).child(
                Switch::new("switch").on_click(move |_, _, _| switched.set(switched.get() + 1)),
            )
        }
    }

    /// A press on a switch's track is a press on the area around it too, and
    /// switches it once, as one beside the track does.
    #[test]
    fn a_press_switches_once_on_the_track_and_beside_it() {
        let text_system = crate::ui_tests::text_system();
        let mut cx =
            TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text_system);
        cx.update(gpui_kit::init);
        let switched = Rc::<Cell<usize>>::default();
        let (_, cx) = cx.add_window_view(|_, _| Counted(Rc::clone(&switched)));
        cx.simulate_resize(size(px(402.), px(731.)));
        let middle = point(FINGER + track_width(Size::Medium) / 2., FINGER / 2.);
        cx.simulate_click(middle, Modifiers::none());
        assert_eq!(switched.get(), 1, "on the track");
        let beside = middle + point(Pixels::ZERO, FINGER / 2. - px(1.));
        cx.simulate_click(beside, Modifiers::none());
        assert_eq!(switched.get(), 2, "beside it");
    }
}
