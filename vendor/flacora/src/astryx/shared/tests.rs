use rune::{Cx, El, Env, Runtime, TextEdit, col};

use super::*;

#[derive(Default)]
struct Demo {
    presses: usize,
    enabled: bool,
    bare: bool,
    choice: usize,
    picked: usize,
    input: TextEdit,
}

fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let k = kit(ThemePreset::Neutral, true);
    col()
        .gap(16.0)
        .child(
            Button::new("Run")
                .action()
                .on_press(|s: &mut Demo| s.presses += 1)
                .build(k)
                .key("run"),
        )
        .child(
            TextInput::new(&s.input)
                .on_edit(|s: &mut Demo| &mut s.input)
                .trailing(
                    clear_input_button(k, "input", "Clear", |s: &mut Demo| &mut s.input)
                        .key("clear"),
                )
                .build(k)
                .key("input"),
        )
        .child(switch(
            k,
            "enabled",
            "Enabled",
            s.enabled,
            |s: &mut Demo| s.enabled = !s.enabled,
        ))
        .child(
            Switch::new("bare", "Bare", s.bare)
                .bare()
                .build(k, |s: &mut Demo| s.bare = !s.bare),
        )
        .child(
            Switch::new("off", "Off", false)
                .disabled(true)
                .build(k, |s: &mut Demo| s.presses += 100),
        )
        .child(Switch::new("tx", "Tx", s.enabled).build_tx(k, |s: &mut Demo, _| s.presses += 10))
        .child(wrapping_picker(
            k,
            "choice",
            "Choice",
            &["First".into(), "Second".into()],
            s.choice,
            |s: &mut Demo, i| s.choice = i,
        ))
        .child(picker(
            k,
            "pick",
            "Pick",
            &["A".into(), "B".into(), "C".into()],
            s.picked,
            |s: &mut Demo, i| s.picked = i,
        ))
}

fn tap<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

#[test]
fn components_work_with_an_independent_application_state() {
    let mut rt = Runtime::new(
        Demo::default(),
        view,
        (640.0, 640.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    tap(&mut rt, "run");
    assert_eq!(rt.state.presses, 1);
    tap(&mut rt, "enabled");
    assert!(rt.state.enabled);
    tap(&mut rt, "bare");
    assert!(rt.state.bare);
    tap(&mut rt, "tx");
    assert_eq!(
        rt.state.presses, 11,
        "build_tx toggles with the transaction"
    );
    rt.state.presses = 1;
    tap(&mut rt, "off");
    assert_eq!(rt.state.presses, 1, "a disabled switch ignores presses");
    tap(&mut rt, "choice/segment1");
    assert_eq!(rt.state.choice, 1);
    tap(&mut rt, "pick/segment2");
    assert_eq!(rt.state.picked, 2);
    tap(&mut rt, "input");
    rt.paste("independent state");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.input.text, "independent state");
    tap(&mut rt, "clear");
    assert!(rt.state.input.text.is_empty());
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("input") && el.focused)
    );
}

#[test]
fn every_preset_builds_in_light_and_dark_and_saved_names_round_trip() {
    for preset in ThemePreset::ALL {
        for dark in [false, true] {
            let k = kit(preset, dark);
            assert_eq!(k.dark, dark || preset.always_dark());
            assert!(k.c.page.a > 0.99, "{preset:?} page is opaque");
        }
        assert_eq!(ThemePreset::from_key(preset.key()), preset);
    }
    // Schemes from the earlier look fall back to Neutral.
    assert_eq!(ThemePreset::from_key("catppuccin"), ThemePreset::Neutral);
}

#[test]
fn selection_follows_click_ctrl_and_shift() {
    let ids: Vec<String> = (0..6).map(|i| format!("row{i}")).collect();
    let plain = rune::Mods::default();
    let ctrl = rune::Mods { cmd: true, ..plain };
    let shift = rune::Mods {
        shift: true,
        ..plain
    };
    let mut selection = Selection::default();
    selection.press("row1", plain, &ids);
    assert_eq!(selection.ids().collect::<Vec<_>>(), ["row1"]);
    selection.press("row4", shift, &ids);
    assert_eq!(
        selection.ids().collect::<Vec<_>>(),
        ["row1", "row2", "row3", "row4"]
    );
    selection.press("row2", ctrl, &ids);
    assert!(
        !selection.contains("row2"),
        "Ctrl toggles a selected row off"
    );
    assert_eq!(selection.select_all_state(ids.len()), SelectAll::Some);
    selection.select_all(ids.iter().cloned());
    assert_eq!(selection.select_all_state(ids.len()), SelectAll::All);
    selection.clear();
    assert_eq!(selection.select_all_state(ids.len()), SelectAll::None);
}

#[test]
fn colormap_runs_from_viridis_purple_to_yellow() {
    assert_eq!(colormap(0.0).hex(), "#440154ff");
    assert_eq!(colormap(1.0).hex(), "#fde725ff");
}

#[derive(Default)]
struct Player {
    position: f32,
    open: bool,
}

fn player(s: &Player, _: &mut Cx<Player>) -> El {
    let k = kit(ThemePreset::Neutral, true);
    col()
        .gap(16.0)
        .child(seek_bar(
            k,
            "seek",
            "Position",
            s.position,
            3700.0,
            200.0,
            |s: &mut Player, v| s.position = v,
        ))
        .child(
            Accordion::new()
                .item(
                    AccordionItem::new("One")
                        .expanded(s.open)
                        .on_toggle(|s: &mut Player| s.open = !s.open),
                )
                .build(k)
                .key("accordion"),
        )
}

#[test]
fn seek_bar_holds_still_and_accordion_toggles() {
    let mut rt = Runtime::new(
        Player::default(),
        player,
        (640.0, 400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    let mut centers = Vec::new();
    for position in [1.0, 71.0, 1111.0, 3699.0f32] {
        rt.update(|s, _| s.position = position);
        rt.frame(1.0 / 60.0);
        centers.push(rt.find("seek").expect("seek slider").0);
    }
    assert!(
        centers
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < 0.01),
        "slider moved: {centers:?}"
    );
    rt.frame(0.0);
    tap(&mut rt, "accordion/item0/trigger");
    assert!(rt.state.open);
}
