//! Every token value a catalogue row states is Fluxer's: each asserted against the number as the row writes it, a table
//! for a section or a family.

use std::time::Duration;

use design::{
    AccentRole, BORDER_WIDTH, BUTTON_CHANGE, BUTTON_COMPACT_HEIGHT, BUTTON_COMPACT_LEAST, BUTTON_PAD_TIGHT, Border,
    ButtonRole, ButtonVariant, CHECK_BOX, CHECK_BOX_RADIUS, CHECK_DIM, CHECK_MARK, CONTROL_DIM, Content, ControlRole,
    DIALOG_OPEN, DIALOG_OPEN_SCALE, DestructiveRole, FIELD_CHANGE, IconSize, InputState, Interaction, Lift,
    MENU_ITEM_HEIGHT, MENU_ITEM_PAD, MENU_RADIO, MENU_RADIO_DOT, MENU_RULE_DIM, MENU_SHEET_SLIDER_GAP,
    MENU_SHEET_SLIDER_PAD, MENU_SLIDER_HANDLE, MENU_SLIDER_HEIGHT, MENU_SLIDER_TRACK, MarkupRole, Palette,
    PresenceRole, RADIO_DIM, RADIO_DOT, RADIO_RING, RADIO_SIZE, Radius, Rgb, Rgba, Role, SEGMENT_RADIUS,
    SELECT_COMPACT_HEIGHT, SLIDER_DIM, SLIDER_DRAG_SCALE, Scheme, Space, Status, StatusRole, Surface, TypeStyle,
    Weight, button, input, row, slider,
};

/// A colour as a catalogue row writes it: `RRGGBB`, or `RRGGBB@P%` for a share of opacity.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a share of 255 is a byte")]
fn fx(text: &str) -> Rgba {
    let (hex, share) = text.split_once('@').map_or((text, 100.0), |(hex, share)| {
        (hex, share.trim_end_matches('%').parse::<f64>().unwrap_or_else(|_| panic!("a share in {text}")))
    });
    let rgb = Rgb::hex(u32::from_str_radix(hex, 16).unwrap_or_else(|_| panic!("a hex in {text}")));
    Rgba::new(rgb, (share * 2.55).round() as u8)
}

/// Within one step of each channel and of alpha: Fluxer's values are rounded where they are written.
fn near(found: Rgba, wanted: Rgba) -> bool {
    found.rgb.r.abs_diff(wanted.rgb.r) <= 1
        && found.rgb.g.abs_diff(wanted.rgb.g) <= 1
        && found.rgb.b.abs_diff(wanted.rgb.b) <= 1
        && found.alpha.abs_diff(wanted.alpha) <= 1
}

/// Each role's colour in both schemes against the row's dark and light cells.
fn holds(rows: &[(Role, &str, &str)]) {
    for (role, dark, light) in rows {
        for (scheme, wanted) in [(Scheme::Dark, dark), (Scheme::Light, light)] {
            let found = Palette::new(scheme).color(*role);
            assert!(near(found, fx(wanted)), "{role:?} in {scheme:?}: {found:?}, Fluxer's {wanted}");
        }
    }
}

#[test]
fn the_surfaces_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Surface(Surface::Base), "1E1D23", "F0F1F3"),
        (Role::Surface(Surface::Raised), "1A181E", "EBECEF"),
        (Role::Surface(Surface::Chrome), "1A181E", "EBECEF"),
        (Role::Surface(Surface::Overlay), "2A2730", "FBFBFC"),
        (Role::Surface(Surface::Well), "232028", "E6E7EA"),
        (Role::Surface(Surface::Inset), "242229", "F3F4F5"),
        (Role::Surface(Surface::Toast), "0C0B0E", "FBFBFC"),
    ]);
}

#[test]
fn the_text_steps_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Content(Content::Primary), "F4F4F6", "22252A"),
        (Role::Content(Content::Secondary), "E5E4E9", "4E535F"),
        (Role::Content(Content::Muted), "CECBD4", "616876"),
        (Role::Content(Content::Tertiary), "B1ACBB", "6E7686"),
        (Role::Content(Content::Disabled), "958FA3", "777F90"),
    ]);
}

#[test]
fn the_edges_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Border(Border::Subtle), "C9C5D3@15%", "5C6370@22%"),
        (Role::Border(Border::Focus), "C9C5D3@22%", "5C6370@32%"),
        (Role::Border(Border::Dialog), "2F2C36", "D9DBE0"),
    ]);
}

#[test]
fn the_accents_text_and_tints_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Accent(AccentRole::Text), "6CCFF9", "099DDC"),
        (Role::Accent(AccentRole::Tint), "282562", "E5E4F8"),
        (Role::Accent(AccentRole::TintHover), "2D2979", "D9D9F6"),
    ]);
}

#[test]
fn the_status_colours_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Status(Status::Success, StatusRole::Fill), "1DAF6B", "1FAD6B"),
        (Role::Status(Status::Success, StatusRole::Text), "1DAF6B", "1FAD6B"),
        (Role::Status(Status::Warning, StatusRole::Fill), "F6BB09", "DAA60B"),
        (Role::Status(Status::Warning, StatusRole::Text), "F7C222", "DAA60B"),
        (Role::Status(Status::Danger, StatusRole::Fill), "E53734", "E53734"),
        (Role::Status(Status::Info, StatusRole::Fill), "6CCFF9", "099DDC"),
        (Role::Status(Status::Info, StatusRole::Text), "6CCFF9", "099DDC"),
        (Role::Status(Status::Success, StatusRole::OnFill), "FFFFFF", "FFFFFF"),
        (Role::Status(Status::Danger, StatusRole::OnFill), "FFFFFF", "FFFFFF"),
    ]);
}

#[test]
fn the_presence_dots_and_the_speaking_ring_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Presence(PresenceRole::Online), "1DAF6B", "1FAD6B"),
        (Role::Presence(PresenceRole::Idle), "F6BB09", "DAA60B"),
        (Role::Presence(PresenceRole::DoNotDisturb), "EF4343", "D92629"),
        (Role::Presence(PresenceRole::Offline), "9CA3B0", "818C98"),
        (Role::Speaking, "1DAF6B", "1FAD6B"),
    ]);
}

#[test]
fn the_danger_buttons_fills_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Destructive(DestructiveRole::Fill), "CB3437", "DE474A"),
        (Role::Destructive(DestructiveRole::FillHover), "AF2628", "C2393B"),
        (Role::Destructive(DestructiveRole::FillPressed), "941F21", "941F21"),
        (Role::Destructive(DestructiveRole::OnFill), "FFFFFF", "FFFFFF"),
    ]);
}

#[test]
fn a_buttons_edges_text_and_layers_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Button(ButtonRole::PrimaryEdge), "635FE3", "635FE3"),
        (Role::Button(ButtonRole::PrimaryEdgeHover), "5753D1", "5753D1"),
        (Role::Button(ButtonRole::SecondaryText), "FFFFFF", "2E3138"),
        (Role::Button(ButtonRole::SecondaryFillHover), "36343C", "EEEEEF"),
        (Role::Button(ButtonRole::SecondaryEdgeHover), "BEB9C7@25.2%", "636A79@31.4%"),
        (Role::Button(ButtonRole::DangerEdge), "DC383A@70%", "DC383A@70%"),
        (Role::Button(ButtonRole::DangerEdgeHover), "BD282B@72%", "BD282B@72%"),
        (Role::Button(ButtonRole::GhostHover), "F4F4F6@12%", "22252A@12%"),
        (Role::Button(ButtonRole::GhostPressed), "F4F4F6@6%", "22252A@6%"),
    ]);
}

#[test]
fn the_controls_colours_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Control(ControlRole::SwitchOff), "6B7280", "6B7280"),
        (Role::Control(ControlRole::CheckEdge), "D5D2DA@44%", "363A42"),
        (Role::Control(ControlRole::RadioFill), "414044@74.8%", "F1F2F3@73.2%"),
        (Role::Control(ControlRole::RadioEdgeOn), "413CDD", "3D38C2"),
        (Role::Control(ControlRole::SliderTrack), "5B5C7C", "7C7D9C"),
        (Role::Control(ControlRole::SliderFillEnd), "BDBAFF", "3430A4"),
        (Role::Control(ControlRole::SliderHandleEdge), "171537", "D6D5F5"),
        (Role::Control(ControlRole::SliderHandleEdgeHover), "2D2A8E", "8885E8"),
        (Role::Control(ControlRole::TriStateDeny), "CF3534", "E84F4C"),
        (Role::Control(ControlRole::TriStateAllow), "1F9F64", "39B67C"),
        (Role::Control(ControlRole::Scroller), "7F7C88", "858A92"),
        (Role::Control(ControlRole::ScrollerHover), "B5B3B9", "595C61"),
        (Role::Focus, "00B0F4", "00B0F4"),
    ]);
}

#[test]
fn the_markup_and_selection_colours_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::Markup(MarkupRole::Mention), "6CCFF9@20%", "099DDC@20%"),
        (Role::Markup(MarkupRole::Quote), "66678D", "66678D"),
        (Role::Markup(MarkupRole::ReplySpine), "A9A6AE", "4F5561"),
        (Role::NoColour, "99AAB5", "99AAB5"),
    ]);
    for (scheme, wanted) in [(Scheme::Dark, "6CCFF9@35%"), (Scheme::Light, "0D7FF2@20%")] {
        assert!(near(Palette::new(scheme).selection(), fx(wanted)), "{scheme:?}");
    }
}

#[test]
fn the_scrims_and_what_is_on_them_are_fluxers_in_both_schemes() {
    holds(&[
        (Role::PictureGround, "000000", "000000"),
        (Role::OnScrim, "FFFFFF", "FFFFFF"),
        (Role::OnScrimDanger, "E53734", "E53734"),
        (Role::OnScrimDisabled, "FFFFFF@50%", "FFFFFF@50%"),
        (Role::ScrimHover, "FFFFFF@10%", "FFFFFF@10%"),
        (Role::ScrimPressed, "FFFFFF@5%", "FFFFFF@5%"),
        (Role::PictureEdge, "FFFFFF@78%", "FFFFFF@78%"),
    ]);
    for scheme in Scheme::ALL {
        let palette = Palette::new(scheme);
        assert!(near(palette.dialog_scrim(), fx("000000@85%")), "{scheme:?}");
        assert!(near(palette.scrim(), fx("000000@78%")), "{scheme:?}");
    }
}

#[test]
fn a_buttons_hover_and_pressed_fills_are_fluxers() {
    let accent = |part| Some(Role::Accent(part));
    let danger = |part| Some(Role::Destructive(part));
    let (primary, wicked) = (ButtonVariant::Primary, ButtonVariant::Danger);
    let hover = button(primary, Interaction::Hover);
    assert_eq!(
        (hover.fill, hover.border),
        (accent(AccentRole::FillHover), Some(Role::Button(ButtonRole::PrimaryEdgeHover)))
    );
    let pressed = button(primary, Interaction::Pressed);
    assert_eq!(
        (pressed.fill, pressed.border),
        (accent(AccentRole::FillPressed), Some(Role::Button(ButtonRole::PrimaryEdgeHover)))
    );
    let hover = button(wicked, Interaction::Hover);
    assert_eq!(
        (hover.fill, hover.border),
        (danger(DestructiveRole::FillHover), Some(Role::Button(ButtonRole::DangerEdgeHover)))
    );
    let pressed = button(wicked, Interaction::Pressed);
    assert_eq!(
        (pressed.fill, pressed.border),
        (danger(DestructiveRole::FillPressed), Some(Role::Button(ButtonRole::DangerEdgeHover)))
    );
}

#[test]
fn a_secondary_button_is_the_overlay_with_a_subtle_edge_and_its_own_text() {
    let look = button(ButtonVariant::Secondary, Interaction::Idle);
    assert_eq!(look.fill, Some(Role::Surface(Surface::Overlay)));
    assert_eq!(look.border, Some(Role::Border(Border::Subtle)));
    assert_eq!(look.text, Role::Button(ButtonRole::SecondaryText));
}

#[test]
fn a_link_is_the_accents_text_and_never_filled() {
    for interaction in Interaction::ALL {
        let look = button(ButtonVariant::Link, interaction);
        assert_eq!(look.text, Role::Accent(AccentRole::Text), "{interaction:?}");
        assert_eq!((look.fill, look.border), (None, None), "{interaction:?}");
    }
}

#[test]
fn the_compact_button_is_fluxers_size() {
    assert_eq!((BUTTON_COMPACT_HEIGHT, BUTTON_COMPACT_LEAST, BUTTON_PAD_TIGHT), (32.0, 52.0, 10.0));
}

#[test]
fn the_glyph_buttons_icons_are_fluxers_sizes() {
    assert_eq!(
        [IconSize::M, IconSize::Composer, IconSize::Bar, IconSize::S, IconSize::Line].map(IconSize::px),
        [20.0, 22.0, 18.0, 16.0, 14.0]
    );
}

#[test]
fn a_fields_states_are_fluxers() {
    for invalid in [false, true] {
        assert_eq!(input(InputState::Hover, invalid), input(InputState::Idle, invalid), "{invalid}");
    }
    assert_eq!(input(InputState::Disabled, false), input(InputState::Idle, false));
    assert_eq!(CONTROL_DIM, 0.5);
    assert_eq!(input(InputState::Focused, false).border, Role::Border(Border::Focus));
    assert_eq!(input(InputState::Idle, true).border, Role::Status(Status::Danger, StatusRole::Fill));
}

#[test]
fn a_selects_sizes_are_fluxers() {
    assert_eq!(SELECT_COMPACT_HEIGHT, 34.0);
    assert_eq!(design::MENU_RADIUS.px(), 8.0);
    assert_eq!((MENU_ITEM_HEIGHT, MENU_ITEM_PAD, Radius::M.px()), (32.0, 8.0, 6.0));
}

#[test]
fn a_menus_items_and_marks_are_fluxers() {
    assert_eq!(row(false, Interaction::Hover).fill, Some(Role::Surface(Surface::Hover)));
    assert_eq!((MENU_RADIO, MENU_RADIO_DOT, MENU_RULE_DIM, BORDER_WIDTH), (16.0, 6.0, 0.55, 1.0));
    assert_eq!((MENU_SHEET_SLIDER_PAD, MENU_SHEET_SLIDER_GAP), (16.0, 12.0));
    assert_eq!((MENU_SLIDER_HEIGHT, MENU_SLIDER_TRACK, MENU_SLIDER_HANDLE), (20.0, 4.0, 12.0));
}

#[test]
fn the_check_and_radio_marks_are_fluxers() {
    assert_eq!((CHECK_BOX, CHECK_BOX_RADIUS, CHECK_MARK, CHECK_DIM), (24.0, 3.0, 18.0, 0.6));
    assert_eq!((design::CHECK_BOX_SMALL, design::CHECK_MARK_SMALL), (18.0, 13.0));
    assert_eq!((RADIO_SIZE, RADIO_RING, RADIO_DOT, RADIO_DIM), (18.0, 0.9, 7.2, 0.55));
    assert_eq!((Space::S.px(), Space::XsPlus.px()), (8.0, 6.0));
}

#[test]
fn a_sliders_handle_and_dims_are_fluxers() {
    assert_eq!(slider(Interaction::Hover).edge, Role::Control(ControlRole::SliderHandleEdgeHover));
    assert_eq!(slider(Interaction::Idle).edge, Role::Control(ControlRole::SliderHandleEdge));
    assert_eq!((SLIDER_DRAG_SCALE, SLIDER_DIM), (1.06, 0.55));
}

#[test]
fn the_type_steps_are_fluxers() {
    let steps = [
        (TypeStyle::Caption, 12.0, 16.0, Weight::Regular),
        (TypeStyle::CaptionStrong, 12.0, 16.0, Weight::SemiBold),
        (TypeStyle::Toast, 16.0, 22.0, Weight::SemiBold),
        (TypeStyle::Tab, 14.0, 18.0, Weight::SemiBold),
        (TypeStyle::OptionLabel, 15.0, 21.0, Weight::Medium),
        (TypeStyle::RowNote, 14.0, 20.0, Weight::Regular),
        (TypeStyle::Bio, 14.0, 21.0, Weight::Regular),
    ];
    for (style, size, line, weight) in steps {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
}

#[test]
fn the_space_steps_are_fluxers() {
    let steps =
        [Space::Xxs, Space::Xs, Space::XsPlus, Space::S, Space::M, Space::L, Space::LPlus, Space::Xl, Space::Xxl];
    assert_eq!(steps.map(Space::px), [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0]);
}

#[test]
fn the_radius_steps_are_fluxers() {
    let steps = [Radius::S, Radius::M, Radius::L, Radius::Xl, Radius::Xxl, Radius::Full];
    assert_eq!(steps.map(Radius::px), [4.0, 6.0, 8.0, 12.0, 16.0, 9999.0]);
    assert_eq!((SEGMENT_RADIUS, Radius::L.px()), (10.0, 8.0));
}

#[test]
fn a_tooltips_and_a_toasts_shadows_are_fluxers() {
    let layers = |lift: Lift, scheme| {
        lift.layers(scheme)
            .iter()
            .map(|s| (s.offset_y, s.blur, s.spread, s.color.rgb, s.color.alpha))
            .collect::<Vec<_>>()
    };
    let black = Rgb::hex(0);
    assert_eq!(layers(Lift::Tooltip, Scheme::Dark), [(8.0, 16.0, 0.0, black, fx("000000@22%").alpha)]);
    assert_eq!(layers(Lift::Tooltip, Scheme::Light), [(8.0, 16.0, 0.0, black, fx("000000@12%").alpha)]);
    assert_eq!(Lift::Toast.layers(Scheme::Dark).len(), 2);
    assert_eq!(Lift::Toast.layers(Scheme::Light).len(), 2);
}

#[test]
fn a_disabled_control_is_dimmed_as_fluxers() {
    assert_eq!((CONTROL_DIM, SLIDER_DIM, RADIO_DIM, CHECK_DIM), (0.5, 0.55, 0.55, 0.6));
}

#[test]
fn the_transitions_are_fluxers() {
    assert_eq!(BUTTON_CHANGE, Duration::from_millis(120));
    assert_eq!(FIELD_CHANGE, Duration::from_millis(150));
    assert_eq!(DIALOG_OPEN, Duration::from_millis(120));
    assert_eq!(DIALOG_OPEN_SCALE, 0.98);
}

#[test]
fn the_roles_fluxers_does_not_have_are_gone() {
    assert_eq!(Border::ALL, [Border::Subtle, Border::Focus, Border::Dialog]);
    assert_eq!(
        AccentRole::ALL,
        [
            AccentRole::Fill,
            AccentRole::FillHover,
            AccentRole::FillPressed,
            AccentRole::OnFill,
            AccentRole::Text,
            AccentRole::Tint,
            AccentRole::TintHover
        ]
    );
    let variants = ButtonVariant::ALL.map(|variant| format!("{variant:?}"));
    assert!(!variants.iter().any(|name| name.contains("Reversed")), "{variants:?}");
    assert!(!Role::all().any(|role| format!("{role:?}").contains("Reversed")));
}

#[test]
fn the_tab_and_permission_type_is_fluxers() {
    let sets = [
        (TypeStyle::PermissionNote, 12.0, 15.6, Weight::Regular),
        (TypeStyle::TabTitle, 20.0, 28.0, Weight::SemiBold),
        (TypeStyle::MemberName, 15.0, 20.0, Weight::SemiBold),
        (TypeStyle::SheetName, 24.0, 32.0, Weight::Bold),
        (TypeStyle::CardAction, 13.0, 16.25, Weight::Medium),
        (TypeStyle::CardUsername, 14.0, 18.0, Weight::Regular),
        (TypeStyle::EmptyTitle, 18.0, 28.0, Weight::SemiBold),
        (TypeStyle::EmptyNote, 14.0, 21.0, Weight::Regular),
    ];
    for (style, size, line, weight) in sets {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
    assert_eq!((design::REVEAL_BUTTON, design::SLATE_TEXT, design::OVERRIDE_MOBILE_ROW), (30.0, 512.0, 40.0));
}

#[test]
fn a_glyph_at_a_fields_or_a_rows_end_is_tertiary_until_the_pointer_lights_it() {
    let rest = button(ButtonVariant::Faint, Interaction::Idle);
    assert_eq!((rest.text, rest.fill, rest.border), (Role::Content(Content::Tertiary), None, None));
    let hover = button(ButtonVariant::Faint, Interaction::Hover);
    assert_eq!((hover.text, hover.fill), (Role::Content(Content::Primary), Some(Role::Button(ButtonRole::GhostHover))));
    assert_eq!((design::REVEAL_BUTTON, design::BAN_MORE_BUTTON), (30.0, 32.0));
}

#[test]
fn a_members_more_is_a_raised_round_that_sinks_a_step_under_the_pointer() {
    let rest = button(ButtonVariant::Chip, Interaction::Idle);
    assert_eq!(
        (rest.text, rest.fill, rest.border),
        (Role::Content(Content::Tertiary), Some(Role::Surface(Surface::Raised)), None)
    );
    for interaction in [Interaction::Hover, Interaction::Pressed] {
        let sunk = button(ButtonVariant::Chip, interaction);
        assert_eq!((sunk.text, sunk.fill), (Role::Content(Content::Primary), Some(Role::Surface(Surface::Well))));
    }
    assert_eq!((design::MEMBER_MORE_BUTTON, design::MEMBER_MORE_CHANGE), (28.0, Duration::from_millis(200)));
}

#[test]
fn the_invite_override_and_slate_sizes_are_fluxers() {
    assert_eq!((design::INVITE_INVITER_WIDTH, design::INVITE_INVITER_WIDE), (170.0, 190.0));
    assert_eq!((design::SLATE_FULL, design::OVERRIDE_OFFER_HEIGHT), (320.0, 30.0));
}

#[test]
fn ones_own_cards_actions_are_fluxers() {
    let group = [
        design::OWN_CARD_FOOT_GAP,
        design::OWN_CARD_ACTION_PAD_X,
        design::OWN_CARD_ACTION_PAD_Y,
        design::OWN_CARD_ACTION_GAP,
        design::OWN_CARD_ACTION_ICON,
        design::OWN_CARD_STATUS_DOT,
        design::OWN_CARD_RULE_DIM,
        design::STATUS_MENU_WIDTH,
    ];
    assert_eq!(group, [12.0, 12.0, 10.0, 10.0, 22.0, 14.0, 0.3, 280.0]);
}

#[test]
fn the_section_tree_sits_where_fluxers_wrap_and_list_gap_put_it() {
    assert_eq!((design::SECTION_TREE_ABOVE, design::SECTION_TREE_BELOW), (6.0, 4.0));
}
