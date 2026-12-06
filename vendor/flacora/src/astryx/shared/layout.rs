//! Layout geometry the components share and Rune Kit's metrics don't cover: spacing, badge,
//! sidebar, page, icon and swatch sizes, borders and focus rings. Dimensions are logical
//! points; ratios are unitless. Colours, type and radii that change with the preset stay on
//! `Kit`. An app's own sizes (its tiles, rows, artwork) stay in the app, which can build its
//! metrics from these.

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub spacing: Spacing,
    pub badge: BadgeMetrics,
    pub sidebar: SidebarMetrics,
    pub page: PageMetrics,
    pub icons: IconMetrics,
    pub swatch: SwatchMetrics,
    pub border: BorderMetrics,
    pub focus: FocusMetrics,
    pub parts: PartMetrics,
}

#[derive(Clone, Copy, Debug)]
pub struct Spacing {
    pub tight: f32,
    pub text: f32,
    pub small: f32,
    pub label: f32,
    pub inline: f32,
    pub row: f32,
    pub group: f32,
    pub media: f32,
    pub section: f32,
    pub inset: f32,
    pub shelf: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BadgeMetrics {
    pub height: f32,
    pub padding_x: f32,
    pub sidecar_padding_x: f32,
    pub radius: f32,
    pub status_radius: f32,
    pub interactive_height: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SidebarMetrics {
    pub width: f32,
    pub row_height: f32,
    pub inset: f32,
    pub header_padding: f32,
    pub header_padding_top_macos: f32,
    pub row_gap: f32,
    pub brand_padding: f32,
    pub update_height: f32,
    pub update_radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PageMetrics {
    pub inset: f32,
    pub content_max_width: f32,
    pub card_padding: f32,
    pub empty_text_width: f32,
    pub empty_icon: f32,
    pub header_min_width: f32,
    pub segmented_max_width: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct IconMetrics {
    pub badge: f32,
    pub small: f32,
    pub inline: f32,
    pub warning: f32,
    pub standard: f32,
    pub large: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SwatchMetrics {
    pub outer: f32,
    pub outer_radius: f32,
    pub inner: f32,
    pub inner_radius: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BorderMetrics {
    pub normal: f32,
    pub emphasis: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct FocusMetrics {
    pub width: f32,
    pub offset: f32,
}

/// Sizes particular components use.
#[derive(Clone, Copy, Debug)]
pub struct PartMetrics {
    pub dialog_max_width: f32,
    /// Between a dialog and the window's edge.
    pub overlay_margin: f32,
    pub toast_width: f32,
    /// The indeterminate progress sweep's width, as a fraction of the track, and its period.
    pub progress_sweep_fraction: f32,
    pub progress_period: f64,
    pub switch_min_height: f32,
    pub wrapping_picker_max_width: f32,
    /// A placeholder glyph's size relative to its artwork box.
    pub placeholder_ratio: f32,
}

pub const LAYOUT: Layout = Layout {
    spacing: Spacing {
        tight: 2.0,
        text: 3.0,
        small: 4.0,
        label: 6.0,
        inline: 8.0,
        row: 10.0,
        group: 12.0,
        media: 14.0,
        section: 16.0,
        inset: 20.0,
        shelf: 22.0,
    },
    badge: BadgeMetrics {
        height: 20.0,
        padding_x: 8.0,
        sidecar_padding_x: 7.0,
        radius: 999.0,
        status_radius: 10.0,
        interactive_height: 28.0,
    },
    sidebar: SidebarMetrics {
        width: 232.0,
        row_height: 36.0,
        inset: 12.0,
        header_padding: 16.0,
        header_padding_top_macos: 40.0,
        row_gap: 4.0,
        brand_padding: 6.0,
        update_height: 28.0,
        update_radius: 10.0,
    },
    page: PageMetrics {
        inset: 24.0,
        content_max_width: 1120.0,
        card_padding: 12.0,
        empty_text_width: 360.0,
        empty_icon: 32.0,
        header_min_width: 220.0,
        segmented_max_width: 760.0,
    },
    icons: IconMetrics {
        badge: 12.0,
        small: 13.0,
        inline: 14.0,
        warning: 15.0,
        standard: 16.0,
        large: 18.0,
    },
    swatch: SwatchMetrics {
        outer: 18.0,
        outer_radius: 4.0,
        inner: 8.0,
        inner_radius: 2.0,
    },
    border: BorderMetrics {
        normal: 1.0,
        emphasis: 2.0,
    },
    focus: FocusMetrics {
        width: 2.0,
        offset: 2.0,
    },
    parts: PartMetrics {
        dialog_max_width: 416.0,
        overlay_margin: 16.0,
        toast_width: 340.0,
        progress_sweep_fraction: 0.30,
        progress_period: 1.4,
        switch_min_height: 28.0,
        wrapping_picker_max_width: 520.0,
        placeholder_ratio: 0.42,
    },
};

pub const PAGE_INSET: f32 = LAYOUT.page.inset;
pub const PAGE_CONTENT_MAX_WIDTH: f32 = LAYOUT.page.content_max_width;
pub const CARD_PADDING: f32 = LAYOUT.page.card_padding;
