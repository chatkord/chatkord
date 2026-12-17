//! Every look names the roles control does in each state, and answers the pointer.

use design::{
    AccentRole, BORDER_WIDTH, Border, ButtonRole, ButtonVariant, Content, ControlRole, InputState, Interaction,
    PillKind, PresenceRole, Role, Status, StatusMark, StatusRole, Surface, button, input, pill, row, status_mark,
};

#[test]
fn a_button_answers_the_pointer() {
    for variant in ButtonVariant::ALL.into_iter().filter(|variant| *variant != ButtonVariant::Link) {
        assert_ne!(button(variant, Interaction::Idle), button(variant, Interaction::Hover), "{variant:?}");
    }
}

#[test]
fn a_button_that_cannot_be_used_looks_as_at_rest() {
    for variant in ButtonVariant::ALL {
        assert_eq!(button(variant, Interaction::Disabled), button(variant, Interaction::Idle), "{variant:?}");
    }
}

#[test]
fn every_button_but_a_ghost_link_and_a_glyph_has_an_edge() {
    for variant in ButtonVariant::ALL {
        let edged = matches!(
            variant,
            ButtonVariant::Primary
                | ButtonVariant::Secondary
                | ButtonVariant::Danger
                | ButtonVariant::OnPicture
                | ButtonVariant::Hud
        );
        assert_eq!(button(variant, Interaction::Idle).border.is_some(), edged, "{variant:?}");
    }
}

#[test]
fn the_primary_button_is_the_accent_with_white_on_it() {
    let look = button(ButtonVariant::Primary, Interaction::Idle);
    assert_eq!(look.fill, Some(Role::Accent(AccentRole::Fill)));
    assert_eq!(look.text, Role::Accent(AccentRole::OnFill));
    assert_eq!(look.border, Some(Role::Button(ButtonRole::PrimaryEdge)));
}

#[test]
fn a_field_shows_focus_and_a_fault_by_its_edge_never_its_width() {
    for state in InputState::ALL {
        for invalid in [false, true] {
            let look = input(state, invalid);
            assert_eq!(look.border_width, BORDER_WIDTH, "{state:?}/{invalid}");
            assert_eq!(look.placeholder, Role::Content(Content::Tertiary), "{state:?}/{invalid}");
            assert_eq!(look.fill, Role::Surface(Surface::Overlay), "{state:?}/{invalid}");
        }
    }
    assert_eq!(input(InputState::Focused, false).border, Role::Border(Border::Focus));
    assert_eq!(input(InputState::Idle, false).border, Role::Border(Border::Subtle));
    assert_eq!(input(InputState::Idle, true).border, Role::Status(Status::Danger, StatusRole::Fill));
}

/// A row's selected state is told by weight and a fill, not by colour alone.
#[test]
fn a_row_and_a_pill_tell_the_chosen_one_by_weight_and_fill() {
    let (plain, chosen) = (row(false, Interaction::Idle), row(true, Interaction::Idle));
    assert!(chosen.strong && !plain.strong && chosen.fill.is_some() && plain.fill.is_none());
    for kind in PillKind::ALL {
        let (plain, chosen) = (pill(kind, false, Interaction::Idle), pill(kind, true, Interaction::Idle));
        // The current page of a list is told by its fill alone, as the canvas draws it; segmented tabs are
        // all at the tab's weight, the chosen one raised.
        assert_eq!(chosen.strong, kind != PillKind::Page, "{kind:?}");
        assert_eq!(plain.strong, kind == PillKind::Choice, "{kind:?}");
        assert!(chosen.fill.is_some() && plain.fill.is_none(), "{kind:?}");
    }
}

#[test]
fn a_switch_is_the_accent_on_and_the_designs_grey_off_with_a_white_knob() {
    use design::{SWITCH_HEIGHT, SWITCH_KNOB, SWITCH_PAD, SWITCH_WIDTH, switch};
    assert_eq!(switch(true, Interaction::Idle).track, Role::Accent(AccentRole::Fill));
    assert_eq!(switch(false, Interaction::Idle).track, Role::Control(ControlRole::SwitchOff));
    for on in [false, true] {
        assert_eq!(switch(on, Interaction::Idle).knob, Role::Accent(AccentRole::OnFill), "on={on}");
    }
    assert_eq!(SWITCH_KNOB + 2.0 * SWITCH_PAD, SWITCH_HEIGHT, "the knob fills the track's height but its room");
    const { assert!(SWITCH_WIDTH >= 2.0 * SWITCH_KNOB, "the knob has somewhere to go") };
}

/// Every control looks different hovered than at rest, but a link, whose text does not change, a switch off,
/// whose track it does not, and a segmented tab, which it does not either.
#[test]
fn every_control_looks_different_hovered() {
    use design::{CallControl, Interaction::*, PillKind};
    for variant in ButtonVariant::ALL.into_iter().filter(|variant| *variant != ButtonVariant::Link) {
        assert_ne!(design::button(variant, Idle), design::button(variant, Hover), "{variant:?}");
    }
    for control in CallControl::ALL {
        assert_ne!(design::call_button(control, Idle), design::call_button(control, Hover), "{control:?}");
    }
    for selected in [false, true] {
        // The current page keeps its fill under the pointer, and segmented tabs never change under it: each
        // shows the keyboard's focus with a ring.
        let unchanged = |kind: PillKind| kind == PillKind::Choice || (selected && kind == PillKind::Page);
        for kind in PillKind::ALL.into_iter().filter(|kind| !unchanged(*kind)) {
            assert_ne!(design::pill(kind, selected, Idle), design::pill(kind, selected, Hover), "{kind:?} {selected}");
        }
        assert_ne!(design::row(selected, Idle), design::row(selected, Hover), "row {selected}");
        assert_ne!(design::quiet_row(selected, Idle), design::quiet_row(selected, Hover), "quiet row {selected}");
    }
    assert_ne!(design::switch(true, Idle), design::switch(true, Hover));
    assert_ne!(design::danger_row(Idle), design::danger_row(Hover));
}

#[test]
fn a_presence_dot_is_in_its_presence_colour() {
    let fill = |mark| status_mark(mark).fill;
    assert_eq!(fill(StatusMark::Online), Role::Presence(PresenceRole::Online));
    assert_eq!(fill(StatusMark::Idle), Role::Presence(PresenceRole::Idle));
    assert_eq!(fill(StatusMark::DoNotDisturb), Role::Presence(PresenceRole::DoNotDisturb));
    assert_eq!(fill(StatusMark::Offline), Role::Presence(PresenceRole::Offline));
    assert_eq!(fill(StatusMark::Hollow), Role::Presence(PresenceRole::Offline));
}
