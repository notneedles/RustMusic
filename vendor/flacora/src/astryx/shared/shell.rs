//! Application frame and row patterns: a custom title bar, a status bar, action cards, queue
//! rows, reorderable lists, secondary navigation, a toast stack, and small helpers.
use rune::{Color, Cursor, El, Icon, Tx, col, el, icon, row, text};

use super::{
    ControlSize, IconButton, IconButtonVariant, Kit, icons,
    layout::LAYOUT,
    theme::{FOCUS_RING_OFFSET, FOCUS_RING_WIDTH},
};

/// Which window buttons a [`title_bar`] shows.
#[derive(Clone, Copy, Debug)]
pub struct WindowButtons {
    pub minimize: bool,
    pub maximize: bool,
    pub close: bool,
}

impl WindowButtons {
    pub const ALL: Self = Self {
        minimize: true,
        maximize: true,
        close: true,
    };
}

/// A borderless window's title bar: `leading` (the app's mark and name) on the left, `center`
/// in the middle (kept to its content, so a full-width control such as [`tabs`](super::tabs)
/// sits as wide as its tabs), `trailing` actions, then the window buttons. The empty space
/// drags the window; double-clicking it is the platform's business. 44 points tall.
pub fn title_bar<S: 'static>(
    k: &Kit,
    leading: El,
    center: Option<El>,
    trailing: Vec<El>,
    buttons: WindowButtons,
) -> El {
    let caption =
        |glyph: &'static Icon, label: &str, slot: &str, danger: bool, act: fn(&mut Tx)| {
            let button = IconButton::new(glyph)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Regular)
                .label(label)
                .help(label)
                .on_press_tx(move |_: &mut S, tx: &mut Tx| act(tx));
            let button = if danger { button.danger() } else { button };
            button.build(k).key(format!("window-{slot}"))
        };
    let drag = || el().grow(1.0).h_full().window_drag();
    let mut bar = row()
        .key("title-bar")
        .w_full()
        .h(44.0)
        .px(LAYOUT.spacing.group)
        .gap(LAYOUT.spacing.inline)
        .center_y()
        .fill(k.c.bg_base)
        .border_sides([0.0, 0.0, LAYOUT.border.normal, 0.0], k.c.border_base)
        .child(leading)
        .child(drag());
    if let Some(center) = center {
        // A tab strip's page hairline has no place in the bar, which has its own border.
        let center = center.border_sides([0.0; 4], Color::TRANSPARENT);
        bar = bar
            .child(row().shrink().min_w(0.0).h_full().center_y().child(center))
            .child(drag());
    }
    bar = bar.children(trailing);
    if buttons.minimize {
        bar = bar.child(caption(
            &icons::MINUS,
            "Minimize",
            "minimize",
            false,
            |tx| tx.minimize(),
        ));
    }
    if buttons.maximize {
        bar = bar.child(caption(
            &icons::MAXIMIZE,
            "Maximize",
            "maximize",
            false,
            |tx| tx.toggle_maximized(),
        ));
    }
    if buttons.close {
        bar = bar.child(caption(&icons::X, "Close", "close", true, |tx| {
            tx.close_window()
        }));
    }
    bar
}

/// A window's footer: a status line on the left (`status`), then `trailing` controls.
pub fn status_bar(k: &Kit, status: El, trailing: Vec<El>) -> El {
    row()
        .key("status-bar")
        .role("status")
        .w_full()
        .min_h(40.0)
        .px(LAYOUT.page.inset)
        .py(LAYOUT.spacing.small)
        .gap(LAYOUT.spacing.group)
        .center_y()
        .fill(k.c.bg_base)
        .border_sides([LAYOUT.border.normal, 0.0, 0.0, 0.0], k.c.border_base)
        .child(el().grow(1.0).min_w(0.0).child(status))
        .children(trailing)
}

/// A card offering something to do: a title and a line of detail on the left, `actions` on the
/// right (wrapping under the words on a narrow window).
pub fn action_card(k: &Kit, key: &str, title: &str, detail: &str, actions: Vec<El>) -> El {
    let words = col()
        .grow(1.0)
        .shrink()
        .min_w(220.0)
        .gap(LAYOUT.spacing.text)
        .child(
            text(title.to_owned())
                .font(k.ty.body_medium)
                .color(k.c.text_strong)
                .wrap(),
        )
        .child(
            text(detail.to_owned())
                .font(k.ty.small)
                .color(k.c.text_muted)
                .wrap(),
        );
    row()
        .key(key.to_owned())
        .role("group")
        .label(title.to_owned())
        .w_full()
        .padding(LAYOUT.spacing.section)
        .gap(LAYOUT.spacing.group)
        .center_y()
        .flex_wrap()
        .radius(k.card_radius)
        .fill(k.c.surface_raised)
        .border(LAYOUT.border.normal, k.c.border_base)
        .child(words)
        .child(
            row()
                .gap(LAYOUT.spacing.inline)
                .center_y()
                .children(actions),
        )
}

/// One job in a queue: cover art, a title over a detail line, a status, an optional progress
/// bar, actions on the right, and children shown while expanded.
pub struct QueueRow {
    key: String,
    cover: Option<El>,
    title: String,
    detail: String,
    status: Option<El>,
    progress: Option<El>,
    actions: Vec<El>,
    expanded: Option<El>,
}

impl QueueRow {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            cover: None,
            title: title.into(),
            detail: String::new(),
            status: None,
            progress: None,
            actions: Vec::new(),
            expanded: None,
        }
    }

    /// Artwork 44 points square, as [`cover`](super::cover) draws it.
    pub fn cover(mut self, cover: El) -> Self {
        self.cover = Some(cover);
        self
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// A [`status_badge`](super::status_badge), say.
    pub fn status(mut self, status: El) -> Self {
        self.status = Some(status);
        self
    }

    /// A [`progress_bar`](super::progress_bar) under the words.
    pub fn progress(mut self, progress: El) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn action(mut self, action: El) -> Self {
        self.actions.push(action);
        self
    }

    /// What the row shows under itself while open, such as a group's tracks.
    pub fn expanded(mut self, children: Option<El>) -> Self {
        self.expanded = children;
        self
    }

    pub fn build(self, k: &Kit) -> El {
        let mut words = col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(LAYOUT.spacing.text)
            .child(
                row()
                    .gap(LAYOUT.spacing.inline)
                    .center_y()
                    .child(
                        text(self.title.clone())
                            .font(k.ty.body_medium)
                            .color(k.c.text_strong)
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    )
                    .children(self.status),
            );
        if !self.detail.is_empty() {
            words = words.child(
                text(self.detail)
                    .font(k.ty.small)
                    .color(k.c.text_muted)
                    .truncate(),
            );
        }
        if let Some(progress) = self.progress {
            words = words.child(progress.mt(LAYOUT.spacing.small));
        }
        let line = row()
            .w_full()
            .gap(LAYOUT.spacing.group)
            .center_y()
            .children(self.cover)
            .child(words)
            .child(
                row()
                    .gap(LAYOUT.spacing.small)
                    .center_y()
                    .children(self.actions),
            );
        let mut job = col()
            .key(self.key)
            .role("group")
            .label(self.title)
            .w_full()
            .padding(LAYOUT.page.card_padding)
            .gap(LAYOUT.spacing.group)
            .radius(k.card_radius)
            .fill(k.c.surface_raised)
            .border(LAYOUT.border.normal, k.c.border_base)
            .child(line);
        if let Some(children) = self.expanded {
            job = job
                .child(el().w_full().h(LAYOUT.border.normal).fill(k.c.border_base))
                .child(children);
        }
        job
    }
}

/// A small info glyph whose tooltip says `text`: the explanation beside a setting's name.
pub fn info_tip(k: &Kit, key: &str, text: &str) -> El {
    el().key(key.to_owned())
        .role("img")
        .label(text.to_owned())
        .help(text.to_owned())
        .focusable(true)
        .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, k.c.border_focus)
        .radius(LAYOUT.icons.inline)
        .child(icon(&icons::CIRCLE_INFO, LAYOUT.icons.inline).color(k.c.icon_muted))
}

/// The round "back to top" button a long page floats at its bottom right; `press` scrolls up.
pub fn back_to_top<S: 'static>(k: &Kit, press: impl Fn(&mut S, &mut Tx) + 'static) -> El {
    IconButton::new(&icons::ARROW_UP)
        .variant(IconButtonVariant::Contrast)
        .control_size(ControlSize::Large)
        .label("Back to top")
        .help("Back to top")
        .on_press_tx(press)
        .build(k)
        .key("back-to-top")
        .radius(999.0)
}

/// Items in an order the user sets with up and down buttons, such as source priority. `shift`
/// moves item `i` by `-1` or `+1`.
pub fn reorder_list<S: 'static>(
    k: &Kit,
    key: &str,
    label: &str,
    items: &[String],
    shift: impl Fn(&mut S, usize, isize) + Clone + 'static,
) -> El {
    let last = items.len().saturating_sub(1);
    let mut list = col()
        .key(key.to_owned())
        .role("list")
        .label(label.to_owned())
        .w_full()
        .gap(LAYOUT.spacing.small);
    for (index, item) in items.iter().enumerate() {
        let arrow = |glyph: &'static Icon, what: &str, by: isize, enabled: bool| {
            let shift = shift.clone();
            IconButton::new(glyph)
                .variant(IconButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .label(format!("Move {item} {what}"))
                .help(format!("Move {what}"))
                .on_press(move |s: &mut S| shift(s, index, by))
                .disabled(!enabled)
                .build(k)
        };
        list = list.child(
            row()
                .key(format!("item{index}"))
                .w_full()
                .h(40.0)
                .pl(LAYOUT.spacing.group)
                .pr(LAYOUT.spacing.small)
                .gap(LAYOUT.spacing.inline)
                .center_y()
                .radius(k.radius.sm)
                .fill(k.c.layer_01)
                .child(
                    text(format!("{}", index + 1))
                        .font(k.ty.small_medium)
                        .color(k.c.text_muted)
                        .w(18.0),
                )
                .child(
                    text(item.clone())
                        .font(k.ty.ui)
                        .color(k.c.text_base)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(arrow(&icons::ARROW_UP, "up", -1, index > 0))
                .child(arrow(&icons::ARROW_DOWN, "down", 1, index < last)),
        );
    }
    list
}

/// One entry of a [`subnav`]: a group heading, or a destination with an optional glyph.
pub enum SubnavItem {
    Group(String),
    Page {
        label: String,
        glyph: Option<&'static Icon>,
    },
}

impl SubnavItem {
    pub fn group(label: impl Into<String>) -> Self {
        Self::Group(label.into())
    }

    pub fn page(label: impl Into<String>, glyph: Option<&'static Icon>) -> Self {
        Self::Page {
            label: label.into(),
            glyph,
        }
    }
}

/// A page's own navigation column, such as Settings sections or a Tools list: destinations
/// under optional group headings, the current one filled. Destination `i` (counting only
/// pages) is keyed `{key}/page{i}`.
pub fn subnav<S: 'static>(
    k: &Kit,
    key: &str,
    label: &str,
    items: Vec<SubnavItem>,
    current: usize,
    pick: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let mut nav = col()
        .key(key.to_owned())
        .role("navigation")
        .label(label.to_owned())
        .w(200.0)
        .gap(LAYOUT.spacing.tight);
    let mut index = 0;
    for item in items {
        match item {
            SubnavItem::Group(title) => {
                nav = nav.child(
                    text(title)
                        .font(k.ty.small_medium)
                        .color(k.c.text_muted)
                        .px(LAYOUT.spacing.row)
                        .pt(LAYOUT.spacing.group)
                        .pb(LAYOUT.spacing.small),
                );
            }
            SubnavItem::Page { label, glyph } => {
                let selected = index == current;
                let pick = pick.clone();
                let page = index;
                let mut entry = row()
                    .key(format!("page{index}"))
                    .role("link")
                    .label(label.clone())
                    .focusable(true)
                    .focus_ring(FOCUS_RING_WIDTH, FOCUS_RING_OFFSET, k.c.border_focus)
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .h(32.0)
                    .px(LAYOUT.spacing.row)
                    .gap(LAYOUT.spacing.inline)
                    .center_y()
                    .radius(k.radius.sm)
                    .on_press(move |s: &mut S| pick(s, page));
                if let Some(glyph) = glyph {
                    entry = entry.child(icon(glyph, LAYOUT.icons.standard).color(if selected {
                        k.c.icon_base
                    } else {
                        k.c.icon_muted
                    }));
                }
                entry = entry.child(
                    text(label)
                        .font(if selected { k.ty.body_medium } else { k.ty.ui })
                        .color(if selected {
                            k.c.text_strong
                        } else {
                            k.c.text_muted
                        })
                        .truncate(),
                );
                nav = nav.child(if selected {
                    entry.fill(k.c.layer_04)
                } else {
                    entry
                        .fill(Color::TRANSPARENT)
                        .hover(k.c.hover)
                        .press(k.c.pressed)
                });
                index += 1;
            }
        }
    }
    nav
}

/// Toasts stacked at the window's bottom right, newest at the bottom, for an overlay layer.
pub fn toast_stack(toasts: Vec<El>) -> El {
    toast_stack_above(toasts, 0.0)
}

/// [`toast_stack`] kept clear of a footer `clearance` points tall (a [`status_bar`]), so the
/// toasts never cover its controls.
pub fn toast_stack_above(toasts: Vec<El>, clearance: f32) -> El {
    col()
        .key("toast-stack")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(LAYOUT.page.inset)
        .pb(LAYOUT.page.inset + clearance)
        .gap(LAYOUT.spacing.inline)
        .items_end()
        .justify_end()
        .children(toasts)
}
