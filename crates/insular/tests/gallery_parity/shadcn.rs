//! Parity tests for shadcn gallery components.

use insular::Slots;

use crate::helpers::{interpreter_render, preview_with};

fn empty_slots() -> Slots {
    Slots::default()
}

#[test]
fn alert() {
    let rel = "shadcn/alert/alert.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::alert::Alert::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn badge() {
    let rel = "shadcn/badge/badge.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::badge::Badge::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn button() {
    let rel = "shadcn/button/button.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::button::Button::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn card_default() {
    let rel = "shadcn/card/card.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::card::Card::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn card_with_footer() {
    let rel = "shadcn/card/card.html";
    let props = preview_with(rel, []);
    let mut slots = Slots::default();
    slots
        .named
        .insert("footer".to_string(), vec!["Action".into()]);
    let expected = interpreter_render(rel, props.clone(), &slots);
    assert_eq!(
        crate::gallery::shadcn::card::Card::from_parts(props, slots).render(),
        expected
    );
}

#[test]
fn checkbox() {
    let rel = "shadcn/checkbox/checkbox.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::checkbox::Checkbox::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn dialog() {
    let rel = "shadcn/dialog/dialog.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::dialog::Dialog::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn switch_() {
    let rel = "shadcn/switch/switch.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::switch::Switch::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn tabs() {
    let rel = "shadcn/tabs/tabs.html";
    let props = preview_with(
        rel,
        [("active".to_string(), insular::Value::from("account"))],
    );
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::tabs::Tabs::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn accordion() {
    let rel = "shadcn/accordion/accordion.html";
    let props = preview_with(rel, [("open".to_string(), insular::Value::from("item-1"))]);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::accordion::Accordion::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn toggle() {
    let rel = "shadcn/toggle/toggle.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::toggle::Toggle::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn toggle_pressed() {
    let rel = "shadcn/toggle/toggle.html";
    let props = preview_with(rel, [("pressed".to_string(), insular::Value::Bool(true))]);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::shadcn::toggle::Toggle::from_parts(props, empty_slots()).render(),
        expected
    );
}
