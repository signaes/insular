//! Parity tests for top-level gallery components.

use insular::Slots;

use crate::helpers::{interpreter_render, preview_with};

fn default_slots() -> Slots {
    Slots::default()
}

#[test]
fn avatar() {
    let rel = "avatar.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::Avatar::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn badge_list() {
    let rel = "badge-list.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::BadgeList::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn card_default() {
    let rel = "card.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::Card::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn card_with_footer() {
    let rel = "card.html";
    let props = preview_with(rel, []);
    let mut slots = Slots::default();
    slots.default.push("Main content".into());
    slots
        .named
        .insert("footer".to_string(), vec!["Footer".into()]);
    let expected = interpreter_render(rel, props.clone(), &slots);
    assert_eq!(
        crate::gallery::Card::from_parts(props, slots).render(),
        expected
    );
}

#[test]
fn motion_card() {
    let rel = "motion-card/motion-card.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::motion_card::MotionCard::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn svg_motion_card() {
    let rel = "svg-motion-card/svg-motion-card.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::svg_motion_card::SvgMotionCard::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn feedback_alert() {
    let rel = "feedback/alert.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::feedback::Alert::from_parts(props, default_slots()).render(),
        expected
    );
}

#[test]
fn motion_override() {
    let rel = "motion-override/motion-override.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::motion_override::MotionOverride::from_parts(props, default_slots())
            .render(),
        expected
    );
}

#[test]
fn motion_swap_demo() {
    let rel = "motion-swap-demo/motion-swap-demo.html";
    let props = preview_with(rel, []);
    let expected = interpreter_render(rel, props.clone(), &default_slots());
    assert_eq!(
        crate::gallery::motion_swap_demo::MotionSwapDemo::from_parts(props, default_slots())
            .render(),
        expected
    );
}
