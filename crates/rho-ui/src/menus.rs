//! Menus and popovers that fit a phone's page. GPUI Kit 1.1.0 caps the
//! height of a menu only past 20 items, or where asked, and never a
//! popover's, so one runs off a phone held on its side, its last items out
//! of reach. The app's menus open through here: [`DropdownMenu`] stands in
//! for Kit's trait, and a context menu's builder calls [`fit`].

use gpui_kit::component::{
    menu::{self, PopupMenu},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    size, Anchor, AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window,
};

use crate::{
    design::Button,
    window_fit::{popover_list, popup_room, Room},
};

/// `menu`, no taller than a phone's page has room for: the rest scrolls.
pub(crate) fn fit(menu: PopupMenu, window: &Window) -> PopupMenu {
    match Room::of(window) {
        Room::Page => menu.scrollable(true).max_h(popup_room(window).height),
        Room::Sides => menu,
    }
}

/// A popover's `content`, no larger than a phone's page has room for: the
/// rest scrolls. For one whose list doesn't take what is left itself.
pub(crate) fn fit_popover(content: impl IntoElement, window: &Window) -> AnyElement {
    match Room::of(window) {
        Room::Page => {
            let room = popover_list(size(f32::MAX, f32::MAX), 0., window);
            v_flex()
                .max_w(room.width)
                .max_h(room.height)
                .overflow_y_scrollbar()
                .child(content)
                .into_any_element()
        }
        Room::Sides => content.into_any_element(),
    }
}

/// Kit's `DropdownMenu`, whose menus [`fit`].
#[expect(
    clippy::disallowed_methods,
    reason = "the one place that opens Kit's dropdown menus"
)]
pub(crate) trait DropdownMenu: menu::DropdownMenu {
    fn dropdown_menu(
        self,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + 'static,
    ) -> impl IntoElement {
        DropdownMenu::dropdown_menu_with_anchor(self, Anchor::TopLeft, build)
    }

    fn dropdown_menu_with_anchor(
        self,
        anchor: Anchor,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + 'static,
    ) -> impl IntoElement {
        menu::DropdownMenu::dropdown_menu_with_anchor(self, anchor, move |menu, window, cx| {
            build(fit(menu, window), window, cx)
        })
    }
}

impl DropdownMenu for Button {}
