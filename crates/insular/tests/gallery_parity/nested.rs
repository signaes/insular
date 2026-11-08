//! Parity tests for directory-based gallery components.

use insular::Slots;

use crate::helpers::{interpreter_render, preview_with};

fn empty_slots() -> Slots {
    Slots::default()
}

#[test]
fn about_team() {
    let rel = "about/team.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::about::Team::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn home_team() {
    let rel = "home/team.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::home::Team::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn counter() {
    let rel = "counter/counter.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::counter::Counter::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn validated_form() {
    let rel = "validated-form/validated-form.html";
    let props = preview_with(
        rel,
        [
            ("name".to_string(), insular::Value::from("Ada")),
            ("email".to_string(), insular::Value::from("ada@example.com")),
            ("password".to_string(), insular::Value::from("secret")),
            ("valid".to_string(), insular::Value::Bool(true)),
        ],
    );
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::validated_form::ValidatedForm::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn scope_demo() {
    let rel = "scope-demo/scope-demo.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::scope_demo::ScopeDemo::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn scope_island() {
    let rel = "scope-island/scope-island.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::scope_island::ScopeIsland::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn bridge_demo() {
    let rel = "bridge-demo/bridge-demo.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::bridge_demo::BridgeDemo::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn team_demo() {
    let rel = "team-demo/team-demo.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::team_demo::TeamDemo::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn aliased_demo() {
    let rel = "aliased-demo/aliased-demo.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::aliased_demo::AliasedDemo::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn button_default() {
    let rel = "button/button.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::button::Button::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn button_hidden() {
    let rel = "button/button.html";
    let props = preview_with(rel, [("hidden".to_string(), insular::Value::Bool(true))]);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::button::Button::from_parts(props, empty_slots()).render(),
        expected
    );
}

#[test]
fn button_primary() {
    let rel = "button/button.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &empty_slots());
    assert_eq!(
        crate::gallery::button::Button::from_parts(props, empty_slots()).render(),
        expected
    );
}
