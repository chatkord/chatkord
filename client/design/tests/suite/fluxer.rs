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
    SELECT_COMPACT_HEIGHT, SLIDER_DIM, SLIDER_DRAG_SCALE, Scheme, ShellRole, Space, Status, StatusRole, Surface,
    TypeStyle, Weight, button, input, row, slider,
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
        (TypeStyle::SheetUsername, 16.0, 20.0, Weight::Medium),
        (TypeStyle::SheetAction, 16.0, 20.0, Weight::Medium),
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
        design::STATUS_MENU_WIDTH,
    ];
    assert_eq!(group, [12.0, 12.0, 10.0, 10.0, 22.0, 14.0, 280.0]);
}

#[test]
fn the_section_tree_sits_where_fluxers_wrap_and_list_gap_put_it() {
    assert_eq!((design::SECTION_TREE_ABOVE, design::SECTION_TREE_BELOW), (6.0, 4.0));
}

#[test]
fn the_shells_colours_are_fluxers_in_both_schemes() {
    // `UserArea.module.css`, `GuildsLayout.module.css` and `FloatingUnreadIndicators.module.css` through the theme's tokens.
    holds(&[
        (Role::Shell(ShellRole::RailItem), "29262F", "E5E6E9"),
        (Role::Shell(ShellRole::PanelControl), "201E24", "F2F3F4"),
        (Role::Shell(ShellRole::PanelRing), "C9C5D3@3%", "5C6370@4.4%"),
        (Role::Shell(ShellRole::ControlButtonText), "CECBD4", "737B8C"),
        (Role::Shell(ShellRole::DangerText), "E84D4A", "D92629"),
        (Role::Shell(ShellRole::TertiaryMuted), "9D97AA", "7E8696"),
        (Role::Shell(ShellRole::NewPill), "484B51", "484B51"),
        (Role::Shell(ShellRole::CallCardEdge), "C9C5D3@6.8%", "5C6370@9.9%"),
        (Role::OwnerCrown, "D8B36F", "D8B36F"),
        // bg-secondary-alt is the well, which the person card's action group stands on.
        (Role::Surface(Surface::Well), "232028", "E6E7EA"),
    ]);
}

#[test]
fn the_rails_sizes_are_fluxers() {
    // `SN/GuildListIndicator.ts:15-19`, `GuildsLayout.module.css:138-139, 245-352, 420-444`, `MentionBadge.module.css`.
    assert_eq!([design::RAIL_PILL_CHOSEN, design::RAIL_PILL_POINTED, design::RAIL_PILL_UNREAD], [40.0, 20.0, 8.0]);
    assert_eq!([design::RAIL_PILL_TRACK, design::RAIL_PILL_WIDTH, design::RAIL_PILL_OUT], [8.0, 5.6, 2.4]);
    assert_eq!((design::RAIL_TOP_PAD, design::RAIL_FOOT_PAD, design::RAIL_SQUARE_SHARE), (4.0, 8.0, 0.3));
    assert_eq!(
        (design::RAIL_DIVIDER_WIDTH, design::RAIL_DIVIDER_HEIGHT, design::RAIL_DIVIDER_RADIUS),
        (32.0, 2.0, 1.0)
    );
    assert_eq!((design::MENTION_BADGE, design::MENTION_BADGE_PAD_X), (20.0, 6.0));
    assert_eq!((design::MENTION_BADGE_RADIUS, design::MENTION_BADGE_OUT, design::BADGE_CUTOUT), (6.0, 4.0, 3.0));
    assert_eq!((design::MENTION_BADGE_FROM_SCALE, design::MENTION_BADGE_CURVE.points()[1] > 1.0), (0.85, true));
    assert_eq!(
        (design::RAIL_CALL_MARK, design::RAIL_CALL_OUT, design::RAIL_CALL_ICON, design::RAIL_ERROR_MARK),
        (20.0, 6.0, 12.0, 16.0)
    );
}

#[test]
fn the_panel_and_call_card_washes_are_fluxers_in_both_schemes() {
    // `UserArea.module.css:81` (the person's wash), `:235, 241` (a button's hover), `:246, 252, 263` (muted, muted
    // under the pointer, disabled under the pointer); `VoiceConnectionStatus.module.css:103` (a button's hover),
    // `:108-115` (selected, and under the pointer), `:241` (a media button: the hover surface at 70 %), `:253`, `:266-268`,
    // `:277` (on, its edge, on under the pointer). The tokens are `ThemeVariableManifest.ts:1604-1606, 1858` (dark) and
    // `:2079-2081, 2333` (light).
    holds(&[
        (Role::Shell(ShellRole::ControlButtonHoverText), "F4F4F6", "2E3138"),
        (Role::Shell(ShellRole::PanelPersonHover), "F4F4F6@3%", "22252A@3%"),
        (Role::Shell(ShellRole::ControlButtonHover), "CECBD4@10%", "737B8C@10%"),
        (Role::Shell(ShellRole::DangerWash), "E84D4A@10%", "D92629@10%"),
        (Role::Shell(ShellRole::DangerWashHover), "E84D4A@20%", "D92629@20%"),
        (Role::Shell(ShellRole::DangerWashDisabledHover), "E84D4A@15%", "D92629@15%"),
        (Role::Shell(ShellRole::SelectedHover), "F4F4F6@12%", "22252A@12%"),
        // The hover surface (white or ink at 5 %, `ThemeVariableManifest.ts:1509, 1984`) at 70 %: 3.5 %.
        (Role::Shell(ShellRole::MediaRest), "FFFFFF@3.5%", "17191C@3.5%"),
        (Role::Shell(ShellRole::MediaOn), "1DAF6B@15%", "1FAD6B@15%"),
        (Role::Shell(ShellRole::MediaOnEdge), "1DAF6B@30%", "1FAD6B@30%"),
        (Role::Shell(ShellRole::MediaOnHover), "1DAF6B@20%", "1FAD6B@20%"),
        // The selected button's ground and the media button's edges are the theme's own two modifiers (5 % and 10 %).
        (Role::Surface(Surface::Hover), "FFFFFF@5%", "17191C@5%"),
        (Role::Surface(Surface::Pressed), "FFFFFF@10%", "17191C@10%"),
    ]);
}

#[test]
fn the_panels_and_the_rails_type_is_fluxers() {
    // `UserArea.module.css:94-117`, `VoiceConnectionStatus.module.css:50-64`, `MentionBadge.module.css:3-24` on the
    // body's 1.5 leading (`globals.css:380`), `GuildsLayout.module.css:526-529` on the tooltip's 13/18 500
    // (`Tooltip.module.css:27-38`).
    let sets = [
        (TypeStyle::UserName, 14.0, 18.0, Weight::Medium),
        (TypeStyle::UserStatus, 11.0, 14.0, Weight::Medium),
        (TypeStyle::CallState, 14.0, 18.0, Weight::SemiBold),
        (TypeStyle::MentionBadge, 11.0, 16.5, Weight::SemiBold),
        (TypeStyle::RailTipNote, 14.0, 18.0, Weight::Medium),
        // `GuildsLayout.module.css:516-524` (16, 1.4, 600) and `:621-631` (13, 1.2, no weight: the tooltip's 500).
        (TypeStyle::RailTipName, 16.0, 22.4, Weight::SemiBold),
        (TypeStyle::RailTipStat, 13.0, 15.6, Weight::Medium),
        // `KeybindHint.module.css:20-35`: 11, line-height 1, 600.
        (TypeStyle::KeyCap, 11.0, 11.0, Weight::SemiBold),
    ];
    for (style, size, line, weight) in sets {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
}

#[test]
fn the_rail_tooltips_bars_gap_and_the_muted_tile_are_fluxers() {
    // `GuildListItemTooltip.tsx:57-59` (34, 40 and 11 px; `SkeletonLine.tsx` is a pill), `GuildsLayout.module.css:587-595`
    // (`gap: 0.25rem 0.625rem`), `GuildListDMItem.module.css:18-21` (`.muted`: opacity 0.5), and
    // `UserAreaPopout.module.css:173-179` (the durations' popup, 13.75rem).
    assert_eq!(
        [design::RAIL_TIP_ONLINE_BAR, design::RAIL_TIP_MEMBERS_BAR, design::RAIL_TIP_BAR_HEIGHT],
        [34.0, 40.0, 11.0]
    );
    assert_eq!(design::RAIL_TIP_BAR_RADIUS, 5.5);
    assert_eq!(design::RAIL_TIP_STAT_GAP, 10.0);
    assert_eq!(design::RAIL_MUTED_DIM, 0.5);
    assert_ne!(
        design::RAIL_MUTED_DIM,
        design::RAIL_DIM,
        "a conversation muted is Fluxer's; a server signed out is ours"
    );
    assert_eq!(design::STATUS_EXPIRY_WIDTH, 220.0);
}

#[test]
fn the_new_pills_shadow_is_fluxers_in_both_schemes() {
    // `FloatingUnreadIndicators.module.css:37-39`: `0 0.625rem 1.25rem -0.75rem` at 0.75 and `0 0.25rem 0.375rem -0.125rem` at 0.45.
    for scheme in [Scheme::Dark, Scheme::Light] {
        let layers: Vec<_> = Lift::NewPill
            .layers(scheme)
            .iter()
            .map(|s| (s.offset_y, s.blur, s.spread, s.color.rgb, s.color.alpha))
            .collect();
        let black = Rgb::hex(0);
        assert_eq!(
            layers,
            [(10.0, 20.0, -12.0, black, fx("000000@75%").alpha), (4.0, 6.0, -2.0, black, fx("000000@45%").alpha)]
        );
    }
}

#[test]
fn a_rail_conversation_slides_in_from_88_above_its_place() {
    // `GuildsLayout.module.css:326-343`: the slide a row makes as it arrives and leaves.
    assert_eq!(design::RAIL_DM_SLIDE, 88.0);
}

#[test]
fn the_new_pill_and_the_rail_tooltip_are_fluxers() {
    // `FloatingUnreadIndicators.module.css:10-48`, `.tsx:98-145, 210-221`; `GuildListItemTooltip.tsx`, `AvatarStack`.
    assert_eq!((design::NEW_PILL_EDGE, design::NEW_PILL_PAD_Y, design::NEW_PILL_PAD_X), (8.0, 4.0, 12.0));
    assert_eq!((design::NEW_PILL_SHIFT, design::NEW_PILL_CLEAR), (10.0, 12.0));
    assert_eq!((design::NEW_PILL_FROM_SCALE, design::NEW_PILL_POINTED_SCALE), (0.96, 1.05));
    assert_eq!(
        (design::RAIL_TIP_WIDTH, design::RAIL_TIP_LEAST, design::RAIL_TIP_GAP, design::RAIL_TIP_ROW_GAP),
        (260.0, 220.0, 6.0, 6.0)
    );
    assert_eq!((design::RAIL_TIP_FACE, design::RAIL_TIP_STEP, design::RAIL_TIP_RING), (28.0, 18.0, 1.0));
    assert_eq!(design::RAIL_TIP_FACES, 3);
}

#[test]
fn the_rails_motion_is_fluxers() {
    // `GuildRailLayoutAnimation.tsx:7-19`, `GuildListDMAnimation.tsx:7-8`, `GuildListItemPresentation.tsx`,
    // `FloatingUnreadIndicators.tsx`, `UserArea.module.css`, `UserAreaPopout.tsx`.
    let ms = Duration::from_millis;
    assert_eq!(
        [
            design::RAIL_SHAPE,
            design::RAIL_PILL,
            design::RAIL_DM_IN,
            design::RAIL_DM_OUT,
            design::RAIL_DM_GONE,
            design::NEW_PILL_IN,
            design::NEW_PILL_OUT,
            design::ADD_EDGE,
            design::USER_ROLL,
            design::STATUS_SUB_OPEN,
            design::STATUS_MENU_CLOSE,
        ],
        [ms(70), ms(200), ms(260), ms(200), ms(320), ms(180), ms(160), ms(70), ms(220), ms(200), ms(120)]
    );
    assert_eq!(design::RAIL_SHAPE_CURVE.points(), [0.0, 0.0, 0.58, 1.0]);
    assert_eq!(design::RAIL_PILL_CURVE.points(), [0.25, 0.1, 0.25, 1.0]);
    assert_eq!(design::RAIL_DM_IN_CURVE.points(), [0.165, 0.84, 0.44, 1.0]);
    assert_eq!(design::RAIL_DM_OUT_CURVE.points(), [0.645, 0.045, 0.355, 1.0]);
    assert_eq!(design::CURVES.len(), 5);
}

#[test]
fn the_user_panel_and_the_call_card_are_fluxers() {
    // `UserArea.module.css:3-26, 51-82, 211-243`, `VoiceConnectionStatus.module.css:3-29`.
    assert_eq!((design::USER_PANEL_SIDE, design::USER_PANEL_BOTTOM, design::USER_PANEL_RADIUS), (6.0, 7.0, 8.0));
    assert_eq!(
        (design::USER_PANEL_ROW, design::USER_PANEL_PAD_Y, design::USER_PANEL_PAD_START, design::USER_PANEL_PAD_END),
        (58.0, 13.0, 14.0, 8.0)
    );
    assert_eq!((design::USER_PANEL_GAP, design::USER_PANEL_AVATAR), (12.0, 32.0));
    assert_eq!(
        [
            design::USER_PANEL_BUTTON,
            design::USER_PANEL_BUTTON_RADIUS,
            design::USER_PANEL_BUTTON_GAP,
            design::USER_PANEL_BUTTON_ICON
        ],
        [32.0, 6.0, 4.0, 20.0]
    );
    assert_eq!((design::USER_PANEL_WASH_INSET, design::USER_PANEL_WASH_RADIUS), (4.0, 10.0));
    assert_eq!(
        [design::CALL_CARD_PAD, design::CALL_CARD_GAP, design::CALL_CARD_ROW_GAP, design::SIGNAL_BOX],
        [8.0, 12.0, 8.0, 24.0]
    );
    assert_eq!(
        [design::CALL_CARD_BUTTON, design::CALL_CARD_BUTTON_GAP, design::CALL_CARD_MEDIA, design::CALL_CARD_MEDIA_GAP],
        [32.0, 8.0, 32.0, 4.0]
    );
}

#[test]
fn the_status_menu_the_custom_status_dialog_and_the_bottom_bar_are_fluxers() {
    // `UserAreaPopout.module.css:164-240`, `CustomStatusModal.module.css:3-22`, the mobile bottom bar.
    assert_eq!(
        [design::STATUS_MENU_DOT, design::STATUS_MENU_CARET, design::STATUS_MENU_WIDTH, design::STATUS_MENU_AWAY],
        [14.0, 14.0, 280.0, 12.0]
    );
    assert_eq!((design::CUSTOM_STATUS_WIDTH, design::CUSTOM_STATUS_EMOJI), (457.0, 32.0));
    assert_eq!(
        [design::BOTTOM_BAR_HEIGHT, design::BOTTOM_TAB_ICON, design::BOTTOM_TAB_GAP, design::BOTTOM_TAB_PAD],
        [60.0, 24.0, 4.0, 8.0]
    );
    // `MobileBottomNav.module.css:50-53` (`.label`: 0.625rem, 600) on the body's line-height 1.5, `globals.css:380`.
    let label = TypeStyle::TabLabel;
    assert_eq!((label.size(), label.line_height(), label.weight()), (10.0, 15.0, Weight::SemiBold));
}

#[test]
fn homes_list_is_fluxers() {
    // The canvas's `rail.home` frame, nodes 7025 to 7038, drawn from `DirectMessageList`.
    assert_eq!(
        [
            design::HOME_LIST_PAD_TOP,
            design::HOME_LIST_PAD,
            design::HOME_LIST_GAP,
            design::HOME_HEADING,
            design::HOME_ROW,
            design::HOME_ROW_PAD,
            design::HOME_ROW_GAP
        ],
        [16.0, 8.0, 8.0, 24.0, 42.0, 8.0, 12.0]
    );
    for (style, wanted) in [
        (TypeStyle::HomeHeading, (14.0, 18.0, Weight::SemiBold)),
        (TypeStyle::HomeName, (16.0, 20.0, Weight::Medium)),
        (TypeStyle::FaceCount, (10.0, 13.0, Weight::SemiBold)),
    ] {
        assert_eq!((style.size(), style.line_height(), style.weight()), wanted, "{style:?}");
    }
    assert_eq!((design::AVATAR_GLYPH_SHARE, design::OWNER_CROWN, design::OWNER_CROWN_GAP), (0.625, 14.0, 4.0));
    assert!((design::OWNER_CROWN_DROP - design::OWNER_CROWN * 0.1).abs() < 1e-6, "a tenth of the crown");
}

#[test]
fn the_day_and_new_lines_are_fluxers() {
    // `ChannelDivider.module.css` (`.container`, `.text`, `.line`, `.unreadLine`, `.unreadBadge`),
    // `ChannelMessageStream.tsx:154`, the canvas's nodes 7152 and 7153.
    assert_eq!(
        (design::DAY_LINE, design::DAY_LINE_PAD, design::DAY_LINE_ABOVE, design::DAY_LINE_BELOW),
        (20.0, 20.0, 16.0, 16.0)
    );
    assert_eq!(design::DAY_LABEL_PAD, 12.0);
    assert_eq!((design::DIVIDER_RULE, design::DIVIDER_RULE_OPACITY, design::UNREAD_RULE_OPACITY), (2.0, 0.3, 0.4));
    assert_eq!(
        (design::NEW_LINE, design::NEW_LINE_PAD, design::NEW_LINE_ABOVE, design::NEW_LINE_BELOW),
        (16.0, 16.0, 9.0, 9.0)
    );
    assert_eq!(
        (design::NEW_TAG_PAD, design::NEW_TAG_RADIUS, design::NEW_TAG_OPACITY, design::NEW_TAG_TRACKING),
        (8.0, 3.0, 0.9, 0.5)
    );
    assert_eq!(
        (TypeStyle::DayLabel.size(), TypeStyle::DayLabel.line_height(), TypeStyle::DayLabel.weight()),
        (12.0, 16.0, Weight::Medium)
    );
    assert_eq!(
        (TypeStyle::NewTag.size(), TypeStyle::NewTag.line_height(), TypeStyle::NewTag.weight()),
        (10.0, 13.0, Weight::Bold)
    );
}

#[test]
fn the_edited_mark_is_set_on_the_messages_line_and_grows_with_it() {
    // `Message.module.css:1177-1188`, `.editedLabel`, `.editedTimestamp`.
    assert_eq!(design::EDITED_GAP, 1.0);
    for style in [TypeStyle::EditedBox, TypeStyle::EditedMark] {
        assert!(style.in_message(), "{style:?}");
        assert_eq!(style.line_height(), TypeStyle::Message.line_height(), "{style:?}");
    }
    assert_eq!((TypeStyle::EditedBox.size(), TypeStyle::EditedBox.weight()), (12.0, Weight::SemiBold));
    assert_eq!((TypeStyle::EditedMark.size(), TypeStyle::EditedMark.weight()), (10.0, Weight::Regular));
    let bigger = design::MessageSize::of_px(20).expect("a step");
    assert_eq!(bigger.line_height(TypeStyle::EditedMark), bigger.line_height(TypeStyle::Message));
}

#[test]
fn the_composers_box_is_fluxers_58_and_48_on_mobile() {
    // The canvas's node 209 and Fluxer's textarea wrapper.
    let line = TypeStyle::Message.line_height();
    assert_eq!(line + 2.0 * design::COMPOSER_TEXT_INSET, design::HIT_TARGET);
    assert_eq!(design::HIT_TARGET + 2.0 * design::COMPOSER_PAD_Y, 58.0);
    assert_eq!(design::HIT_TARGET + 2.0 * design::COMPOSER_PAD_Y_MOBILE, 48.0);
    assert_eq!((design::COMPOSER_PAD_X, design::COMPOSER_GAP, design::COMPOSER_FIELD_PAD_X), (8.0, 4.0, 4.0));
    assert_eq!(design::COMPOSER_ROOM, 58.0 + 2.0 * design::FOOTER_INSET);
}

#[test]
fn the_status_popups_distances_the_key_cap_and_the_skeleton_are_fluxers() {
    // `UserAreaPopout.module.css:164-179`: `.statusMenu` margin 1rem, `.expiryPopup` 0.375rem; the menu hangs 8 off
    // the status row (`UserAreaPopout.tsx:530`), which stands 0.75rem inside the card (`ProfileCardFooter.module.css`).
    assert_eq!((design::STATUS_MENU_AWAY, design::STATUS_EXPIRY_AWAY), (12.0, 6.0));
    // `KeybindHint.module.css:3-8, 14-35`: gap 0.375rem over the tooltip, 0.125rem between keys; 1.25rem square at least,
    // 0.3125rem each side, 0.25rem corners.
    assert_eq!((design::KEY_HINT_TIP_GAP, design::KEY_HINT_GAP), (6.0, 2.0));
    assert_eq!(
        (design::KEY_CAP_LEAST, design::KEY_CAP_HEIGHT, design::KEY_CAP_PAD_X, design::KEY_CAP_RADIUS),
        (20.0, 20.0, 5.0, 4.0)
    );
    // `KeybindHint.module.css:28-29, 43-46` through `ThemeVariableManifest.ts:1512, 1860, 1857` (dark: the secondary
    // ground and text) and the light theme's `hsl(0, 0%, 18%)` with `--text-on-dark`.
    holds(&[
        (Role::Shell(ShellRole::KeyCapGround), "1A181E", "2E2E2E"),
        (Role::Shell(ShellRole::KeyCapText), "E5E4E9", "FAFAFA"),
        // `Skeleton.module.css:4, 9`: the bar is `--background-modifier-accent` (`ThemeVariableManifest.ts:1507, 1982`).
        (Role::Border(Border::Subtle), "C9C5D3@15%", "5C6370@22%"),
    ]);
    // `Skeleton.module.css:4, 11-24, 29-38`: 0.45, a 105 degree band of the primary text at 7 % on a 200 % ground that
    // moves from -50 % to 150 % over 3.2 s, linear.
    assert_eq!(design::SKELETON_OPACITY, 0.45);
    assert_eq!((design::SKELETON_SHIMMER_DEGREES, design::SKELETON_SHIMMER_SHARE), (105.0, 0.07));
    assert_eq!(
        (design::SKELETON_SHIMMER_WIDTH_SHARE, design::SKELETON_SHIMMER_FROM_SHARE, design::SKELETON_SHIMMER_TO_SHARE),
        (2.0, -0.5, 1.5)
    );
    assert_eq!(design::SKELETON_SHIMMER, Duration::from_millis(3200));
}
