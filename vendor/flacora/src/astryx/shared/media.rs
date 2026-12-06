//! Media patterns: transport controls, a volume slider, lyrics that follow playback, a bar
//! meter, and the colour scale and legend a spectrogram is drawn and read with. The audio
//! itself, its analysis and the spectrogram's pixels stay the app's.
use rune::{Color, El, Shape, Tx, canvas_with, col, el, icon, row, text};

use super::{ControlSize, IconButton, IconButtonVariant, Kit, Slider, icons, layout::LAYOUT};

/// A press handler a control may lack.
pub type Action<S> = Option<Box<dyn Fn(&mut S)>>;

/// Previous, play or pause, and next. A missing callback leaves its button disabled.
pub fn media_controls<S: 'static>(
    k: &Kit,
    key: &str,
    playing: bool,
    previous: Action<S>,
    toggle: impl Fn(&mut S) + 'static,
    next: Action<S>,
) -> El {
    let side = |glyph: &'static rune::Icon, label: &str, slot: &str, press: Action<S>| {
        let mut button = IconButton::new(glyph)
            .variant(IconButtonVariant::Ghost)
            .label(label)
            .help(label);
        let enabled = press.is_some();
        if let Some(press) = press {
            button = button.on_press(move |s: &mut S| press(s));
        }
        button
            .disabled(!enabled)
            .build(k)
            .key(format!("{key}-{slot}"))
    };
    let (glyph, label) = if playing {
        (&icons::PAUSE, "Pause")
    } else {
        (&icons::PLAY, "Play")
    };
    row()
        .key(key.to_owned())
        .role("group")
        .label("Playback")
        .gap(LAYOUT.spacing.small)
        .center_y()
        .child(side(&icons::SKIP_BACK, "Previous", "previous", previous))
        .child(
            IconButton::new(glyph)
                .variant(IconButtonVariant::Contrast)
                .control_size(ControlSize::Large)
                .label(label)
                .help(label)
                .on_press(toggle)
                .build(k)
                .key(format!("{key}-toggle")),
        )
        .child(side(&icons::SKIP_FORWARD, "Next", "next", next))
}

/// A volume slider from 0 to 1 behind a speaker glyph, crossed out at 0.
pub fn volume<S: 'static>(
    k: &Kit,
    key: &str,
    value: f32,
    width: f32,
    change: impl Fn(&mut S, f32) + 'static,
) -> El {
    let glyph = if value <= 0.0 {
        &icons::VOLUME_X
    } else {
        &icons::VOLUME_2
    };
    row()
        .gap(LAYOUT.spacing.inline)
        .center_y()
        .child(
            icon(glyph, LAYOUT.icons.large)
                .color(k.c.icon_muted)
                .a11y_hidden(),
        )
        .child(
            Slider::new(key, value.clamp(0.0, 1.0))
                .range(0.0..=1.0)
                .step(0.01)
                .label("Volume")
                .hide_label()
                .width(width)
                .on_change(move |s: &mut S, v, _| change(s, v))
                .build(k),
        )
}

/// Lines of lyrics with the one being sung in full ink and the rest muted; pressing a line
/// seeks to it. Line `i` is keyed `{key}/line{i}`: [`follow_line`] scrolls it into view.
pub fn synced_lines<S: 'static>(
    k: &Kit,
    key: &str,
    lines: &[String],
    active: Option<usize>,
    seek: impl Fn(&mut S, usize) + Clone + 'static,
) -> El {
    let mut list = col()
        .key(key.to_owned())
        .role("list")
        .label("Lyrics")
        .w_full()
        .gap(LAYOUT.spacing.row);
    for (index, line) in lines.iter().enumerate() {
        let current = Some(index) == active;
        let seek = seek.clone();
        list = list.child(
            text(line.clone())
                .key(format!("line{index}"))
                .role("button")
                .focusable(true)
                .cursor(rune::Cursor::Pointer)
                .font(if current {
                    k.subheading
                } else {
                    k.ty.body_medium
                })
                .color(if current {
                    k.c.text_strong
                } else {
                    k.c.text_muted
                })
                .opacity(match active {
                    Some(active) if index < active => 0.6,
                    _ => 1.0,
                })
                .wrap()
                .on_press(move |s: &mut S| seek(s, index)),
        );
    }
    list
}

/// Scrolls line `index` of the [`synced_lines`] keyed `key` to the middle of its scroll, as
/// playback reaches it.
pub fn follow_line(tx: &mut Tx, key: &str, index: usize) {
    tx.scroll_center(format!("{key}/line{index}"));
}

/// Bars from `values` (0 to 1) side by side, in the accent: a level meter or a visualizer.
pub fn bar_meter(k: &Kit, values: Vec<f32>, height: f32, gap: f32) -> El {
    let ink = k.c.bg_accent;
    canvas_with(move |[w, h], _| {
        let n = values.len().max(1) as f32;
        let bar = ((w - gap * (n - 1.0)) / n).max(1.0);
        values
            .iter()
            .enumerate()
            .fold(Shape::new(), |shape, (i, value)| {
                let top = h * (1.0 - value.clamp(0.0, 1.0));
                shape.rounded_rect(
                    [i as f32 * (bar + gap), top, bar, h - top],
                    (bar / 2.0).min(2.0),
                    ink,
                )
            })
    })
    .w_full()
    .h(height)
    .a11y_hidden()
}

/// A perceptual colour scale from deep blue through green to yellow (viridis), for `t` from 0
/// to 1: the colours a spectrogram's levels are painted in.
pub fn colormap(t: f32) -> Color {
    const STOPS: [&str; 5] = ["#440154", "#3b528b", "#21918c", "#5ec962", "#fde725"];
    let t = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let i = (t.floor() as usize).min(STOPS.len() - 2);
    let stop = |s: &str| rune::color::hex(s).expect("viridis stop");
    stop(STOPS[i]).mix(stop(STOPS[i + 1]), t - i as f32)
}

/// The [`colormap`] as a horizontal bar between its two labels, such as "-120 dB" and "0 dB".
pub fn colormap_legend(k: &Kit, low: &str, high: &str, width: f32) -> El {
    let label = |s: &str| text(s.to_owned()).font(k.ty.small).color(k.c.text_muted);
    row()
        .gap(LAYOUT.spacing.inline)
        .center_y()
        .child(label(low))
        .child(
            canvas_with(|[w, h], _| {
                let steps = 64;
                (0..steps).fold(Shape::new(), |shape, i| {
                    let x = w * i as f32 / steps as f32;
                    shape.rect(
                        [x, 0.0, w / steps as f32 + 0.5, h],
                        colormap(i as f32 / (steps - 1) as f32),
                    )
                })
            })
            .w(width)
            .h(10.0)
            .radius(k.radius.xs)
            .clip_rounded(k.radius.xs)
            .a11y_hidden(),
        )
        .child(label(high))
}

/// A frame for an app-drawn picture such as a spectrogram: the picture, a frequency axis beside
/// it as tall as the picture, and a time axis under it as wide, each with labels the app gives
/// (top to bottom, left to right).
pub fn chart_frame(k: &Kit, picture: El, x_labels: &[&str], y_labels: &[&str]) -> El {
    const AXIS: f32 = 52.0;
    let label = |s: &str| text(s.to_owned()).font(k.ty.small).color(k.c.text_muted);
    let y_axis = y_labels.iter().fold(
        col()
            .w(AXIS)
            .justify_between()
            .items_end()
            .pr(LAYOUT.spacing.inline),
        |axis, s| axis.child(label(s)),
    );
    let x_axis = x_labels
        .iter()
        .fold(row().grow(1.0).min_w(0.0).justify_between(), |axis, s| {
            axis.child(label(s))
        });
    col()
        .w_full()
        .gap(LAYOUT.spacing.small)
        .child(
            row().w_full().items_stretch().child(y_axis).child(
                el().grow(1.0)
                    .min_w(0.0)
                    .radius(k.radius.sm)
                    .clip_rounded(k.radius.sm)
                    .child(picture),
            ),
        )
        .child(row().w_full().child(el().w(AXIS)).child(x_axis))
}
