//! Every token value a catalogue row states is the design's: each asserted against the number as the row writes it, a table
//! for a section or a family.

use std::time::Duration;

use design::{
    AccentRole, BORDER_WIDTH, BUTTON_CHANGE, BUTTON_COMPACT_HEIGHT, BUTTON_COMPACT_LEAST, BUTTON_PAD_TIGHT, Border,
    ButtonRole, ButtonVariant, CHECK_BOX, CHECK_BOX_RADIUS, CHECK_DIM, CHECK_MARK, CONTROL_DIM, ChipRole, Content,
    ControlRole, DIALOG_OPEN, DIALOG_OPEN_SCALE, DestructiveRole, FIELD_CHANGE, IconSize, InputState, Interaction,
    Lift, MENU_ITEM_HEIGHT, MENU_ITEM_PAD, MENU_RADIO, MENU_RADIO_DOT, MENU_RULE_DIM, MENU_SHEET_SLIDER_GAP,
    MENU_SHEET_SLIDER_PAD, MENU_SLIDER_HANDLE, MENU_SLIDER_HEIGHT, MENU_SLIDER_TRACK, MarkupRole, Palette,
    PresenceRole, RADIO_DIM, RADIO_DOT, RADIO_RING, RADIO_SIZE, Radius, Rgb, Rgba, Role, SEGMENT_RADIUS,
    SELECT_COMPACT_HEIGHT, SLIDER_DIM, SLIDER_DRAG_SCALE, Scheme, ShellRole, Space, Status, StatusRole, Surface,
    TypeStyle, Weight, button, button_glyph, input, row, slider,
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

/// Within one step of each channel and of alpha: values are rounded where they are written.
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
            assert!(near(found, fx(wanted)), "{role:?} in {scheme:?}: {found:?}, design {wanted}");
        }
    }
}

#[test]
fn the_surfaces_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Surface(Surface::Base), "1E1D23", "F0F1F3"),
        (Role::Surface(Surface::Raised), "1A181E", "EBECEF"),
        (Role::Surface(Surface::Chrome), "1A181E", "EBECEF"),
        (Role::Surface(Surface::Overlay), "2A2730", "FBFBFC"),
        (Role::Surface(Surface::Well), "232028", "E6E7EA"),
        (Role::Surface(Surface::Inset), "242229", "F3F4F5"),
        (Role::Surface(Surface::Tertiary), "2A2730", "DEE0E4"),
        (Role::Surface(Surface::Toast), "0C0B0E", "FBFBFC"),
    ]);
}

#[test]
fn the_text_steps_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Content(Content::Primary), "F4F4F6", "22252A"),
        (Role::Content(Content::Secondary), "E5E4E9", "4E535F"),
        (Role::Content(Content::Muted), "CECBD4", "616876"),
        (Role::Content(Content::Tertiary), "B1ACBB", "6E7686"),
        (Role::Content(Content::Disabled), "958FA3", "777F90"),
    ]);
}

#[test]
fn the_edges_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Border(Border::Subtle), "C9C5D3@15%", "5C6370@22%"),
        (Role::Border(Border::Focus), "C9C5D3@22%", "5C6370@32%"),
        (Role::Border(Border::Dialog), "2F2C36", "D9DBE0"),
    ]);
}

#[test]
fn the_accents_text_and_tints_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Accent(AccentRole::Text), "6CCFF9", "099DDC"),
        (Role::Accent(AccentRole::Tint), "282562", "E5E4F8"),
        (Role::Accent(AccentRole::TintHover), "2D2979", "D9D9F6"),
    ]);
}

#[test]
fn the_status_colours_are_the_designs_in_both_schemes() {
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
fn the_presence_dots_and_the_speaking_ring_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Presence(PresenceRole::Online), "1DAF6B", "1FAD6B"),
        (Role::Presence(PresenceRole::Idle), "F6BB09", "DAA60B"),
        (Role::Presence(PresenceRole::DoNotDisturb), "EF4343", "D92629"),
        (Role::Presence(PresenceRole::Offline), "9CA3B0", "818C98"),
        (Role::Speaking, "1DAF6B", "1FAD6B"),
    ]);
}

#[test]
fn the_danger_buttons_fills_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Destructive(DestructiveRole::Fill), "CB3437", "DE474A"),
        (Role::Destructive(DestructiveRole::FillHover), "AF2628", "C2393B"),
        (Role::Destructive(DestructiveRole::FillPressed), "941F21", "941F21"),
        (Role::Destructive(DestructiveRole::OnFill), "FFFFFF", "FFFFFF"),
    ]);
}

#[test]
fn a_buttons_edges_text_and_layers_are_the_designs_in_both_schemes() {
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
fn the_controls_colours_are_the_designs_in_both_schemes() {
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
fn the_markup_and_selection_colours_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Markup(MarkupRole::Mention), "6CCFF9@20%", "099DDC@20%"),
        (Role::Markup(MarkupRole::Quote), "66678D", "66678D"),
        (Role::Markup(MarkupRole::ReplySpine), "A9A6AE", "4F5561"),
        (Role::Markup(MarkupRole::ChatText), "EEEDF0", "30343B"),
        (Role::Markup(MarkupRole::CodeText), "E8E2E8", "614A5B"),
        (Role::Markup(MarkupRole::CodeBlock), "211F26", "F9F9FA"),
        (Role::Markup(MarkupRole::CodeBlockEdge), "A19AAD@28%", "5E5968@22%"),
        (Role::Markup(MarkupRole::TableEdge), "7A738C@20%", "5C6370@15%"),
        (Role::Markup(MarkupRole::TableHeader), "2A2730", "DEE0E4"),
        (Role::Markup(MarkupRole::TableRowOdd), "0C0B0E", "FBFBFC"),
        (Role::Markup(MarkupRole::TableRowEven), "1A181E", "EBECEF"),
        (Role::Markup(MarkupRole::AlertNote), "6CCFF9", "099DDC"),
        (Role::Markup(MarkupRole::AlertTip), "20C578", "12A159"),
        (Role::Markup(MarkupRole::AlertImportant), "BA5AF2", "9C13EC"),
        (Role::Markup(MarkupRole::AlertWarning), "F7C222", "DAA60B"),
        (Role::Markup(MarkupRole::AlertCaution), "E64C4F", "E61920"),
        (Role::Markup(MarkupRole::AltBadge), "000000@95%", "000000@95%"),
        (Role::Markup(MarkupRole::AltBadgeText), "FFFFFF", "FFFFFF"),
        (Role::Markup(MarkupRole::SpoilerCover), "000000@20%", "000000@10%"),
        (Role::Markup(MarkupRole::SpoilerCoverHover), "000000@30%", "000000@15%"),
        (Role::Markup(MarkupRole::SpoilerPill), "000000@60%", "000000@60%"),
        (Role::Markup(MarkupRole::SpoilerPillHover), "000000@80%", "000000@80%"),
        (Role::Markup(MarkupRole::SpoilerPillText), "FFFFFF", "FFFFFF"),
        (Role::NoColour, "99AAB5", "99AAB5"),
    ]);
    for (scheme, wanted) in [(Scheme::Dark, "6CCFF9@35%"), (Scheme::Light, "0D7FF2@20%")] {
        assert!(near(Palette::new(scheme).selection(), fx(wanted)), "{scheme:?}");
    }
}

#[test]
fn a_chips_colours_are_the_designs_in_both_schemes() {
    holds(&[
        (Role::Chip(ChipRole::Fill), "1A181E", "E7E8F0"),
        (Role::Chip(ChipRole::Edge), "000000@0%", "E5E6F1"),
        (Role::Chip(ChipRole::Ink), "B1ACBB", "22252A"),
        (Role::Chip(ChipRole::FillHover), "FFFFFF@5%", "E6E7F0"),
        (Role::Chip(ChipRole::EdgeHover), "C9C5D3@15%", "D7D7ED"),
        (Role::Chip(ChipRole::OwnEdge), "413CDD", "413CDD@45%"),
        (Role::Chip(ChipRole::OwnInk), "FAFAFA", "413CDD"),
    ]);
    // The parts are painted with those roles: another's on its own fill, one's own on the accent's tint.
    let rest = design::reaction(false, Interaction::Idle);
    assert_eq!(
        (rest.fill, rest.text, rest.edge),
        (Role::Chip(ChipRole::Fill), Role::Chip(ChipRole::Ink), Role::Chip(ChipRole::Edge))
    );
    let hover = design::reaction(false, Interaction::Hover);
    assert_eq!(
        (hover.fill, hover.text, hover.edge),
        (Role::Chip(ChipRole::FillHover), Role::Chip(ChipRole::Ink), Role::Chip(ChipRole::EdgeHover))
    );
    let own = design::reaction(true, Interaction::Idle);
    assert_eq!(
        (own.fill, own.text, own.edge),
        (Role::Accent(AccentRole::Tint), Role::Chip(ChipRole::OwnInk), Role::Chip(ChipRole::OwnEdge))
    );
    let own_hover = design::reaction(true, Interaction::Hover);
    assert_eq!(own_hover.fill, Role::Accent(AccentRole::TintHover));
    assert_eq!((own_hover.text, own_hover.edge), (Role::Chip(ChipRole::OwnInk), Role::Chip(ChipRole::OwnEdge)));
    // The Add reaction smiley after them: tertiary on no ground, lit with the hover ground under the pointer.
    let add = button(ButtonVariant::React, Interaction::Idle);
    assert_eq!((add.fill, add.text, add.border), (None, Role::Content(Content::Tertiary), None));
    let lit = button(ButtonVariant::React, Interaction::Hover);
    assert_eq!((lit.fill, lit.text), (Some(Role::Surface(Surface::Hover)), Role::Content(Content::Primary)));
    assert_eq!(button_glyph(ButtonVariant::React, Interaction::Hover), Role::Content(Content::Primary), "it lights");
}

#[test]
fn the_scrims_and_what_is_on_them_are_the_designs_in_both_schemes() {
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
fn a_buttons_hover_and_pressed_fills_are_the_designs() {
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
fn the_compact_button_is_the_designs_size() {
    assert_eq!((BUTTON_COMPACT_HEIGHT, BUTTON_COMPACT_LEAST, BUTTON_PAD_TIGHT), (32.0, 52.0, 10.0));
}

#[test]
fn the_glyph_buttons_icons_are_the_designs_sizes() {
    assert_eq!(
        [IconSize::M, IconSize::Composer, IconSize::Bar, IconSize::S, IconSize::Line].map(IconSize::px),
        [20.0, 22.0, 18.0, 16.0, 14.0]
    );
}

#[test]
fn a_fields_states_are_the_designs() {
    for invalid in [false, true] {
        assert_eq!(input(InputState::Hover, invalid), input(InputState::Idle, invalid), "{invalid}");
    }
    assert_eq!(input(InputState::Disabled, false), input(InputState::Idle, false));
    assert_eq!(CONTROL_DIM, 0.5);
    assert_eq!(input(InputState::Focused, false).border, Role::Border(Border::Focus));
    assert_eq!(input(InputState::Idle, true).border, Role::Status(Status::Danger, StatusRole::Fill));
}

#[test]
fn a_selects_sizes_are_the_designs() {
    assert_eq!(SELECT_COMPACT_HEIGHT, 34.0);
    assert_eq!(design::MENU_RADIUS.px(), 8.0);
    assert_eq!((MENU_ITEM_HEIGHT, MENU_ITEM_PAD, Radius::M.px()), (32.0, 8.0, 6.0));
}

#[test]
fn a_menus_items_and_marks_are_the_designs() {
    assert_eq!(row(false, Interaction::Hover).fill, Some(Role::Surface(Surface::Hover)));
    assert_eq!((MENU_RADIO, MENU_RADIO_DOT, MENU_RULE_DIM, BORDER_WIDTH), (16.0, 6.0, 0.55, 1.0));
    assert_eq!((MENU_SHEET_SLIDER_PAD, MENU_SHEET_SLIDER_GAP), (16.0, 12.0));
    assert_eq!((MENU_SLIDER_HEIGHT, MENU_SLIDER_TRACK, MENU_SLIDER_HANDLE), (20.0, 4.0, 12.0));
}

#[test]
fn the_check_and_radio_marks_are_the_designs() {
    assert_eq!((CHECK_BOX, CHECK_BOX_RADIUS, CHECK_MARK, CHECK_DIM), (24.0, 3.0, 18.0, 0.6));
    assert_eq!((design::CHECK_BOX_SMALL, design::CHECK_MARK_SMALL), (18.0, 13.0));
    assert_eq!((RADIO_SIZE, RADIO_RING, RADIO_DOT, RADIO_DIM), (18.0, 0.9, 7.2, 0.55));
    assert_eq!((Space::S.px(), Space::XsPlus.px()), (8.0, 6.0));
}

#[test]
fn a_sliders_handle_and_dims_are_the_designs() {
    assert_eq!(slider(Interaction::Hover).edge, Role::Control(ControlRole::SliderHandleEdgeHover));
    assert_eq!(slider(Interaction::Idle).edge, Role::Control(ControlRole::SliderHandleEdge));
    assert_eq!((SLIDER_DRAG_SCALE, SLIDER_DIM), (1.06, 0.55));
}

#[test]
fn the_type_steps_are_the_designs() {
    let steps = [
        (TypeStyle::Caption, 12.0, 16.0, Weight::Regular),
        (TypeStyle::CaptionStrong, 12.0, 16.0, Weight::SemiBold),
        (TypeStyle::Toast, 16.0, 22.0, Weight::SemiBold),
        (TypeStyle::ToastMobile, 14.0, 19.0, Weight::SemiBold),
        (TypeStyle::Nag, 14.0, 20.0, Weight::SemiBold),
        (TypeStyle::Rule, 14.0, 17.5, Weight::Regular),
        (TypeStyle::Tab, 14.0, 18.0, Weight::SemiBold),
        (TypeStyle::OptionLabel, 15.0, 21.0, Weight::Medium),
        (TypeStyle::RowNote, 14.0, 20.0, Weight::Regular),
        (TypeStyle::Bio, 14.0, 21.0, Weight::Regular),
        // The topic, 13/18 400.
        (TypeStyle::HeaderTopic, 13.0, 18.0, Weight::Regular),
    ];
    for (style, size, line, weight) in steps {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
}

#[test]
fn the_space_steps_are_the_designs() {
    let steps =
        [Space::Xxs, Space::Xs, Space::XsPlus, Space::S, Space::M, Space::L, Space::LPlus, Space::Xl, Space::Xxl];
    assert_eq!(steps.map(Space::px), [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0]);
}

#[test]
fn the_radius_steps_are_the_designs() {
    let steps = [Radius::S, Radius::M, Radius::L, Radius::Xl, Radius::Xxl, Radius::Full];
    assert_eq!(steps.map(Radius::px), [4.0, 6.0, 8.0, 12.0, 16.0, 9999.0]);
    assert_eq!((SEGMENT_RADIUS, Radius::L.px()), (10.0, 8.0));
}

#[test]
fn a_tooltips_and_a_toasts_shadows_are_the_designs() {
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
    // The largest shadow, the same in both schemes.
    let xl = [(10.0, 20.0, 0.0, black, fx("000000@15%").alpha), (4.0, 8.0, 0.0, black, fx("000000@10%").alpha)];
    assert_eq!(layers(Lift::Switcher, Scheme::Dark), xl);
    assert_eq!(layers(Lift::Switcher, Scheme::Light), xl);
}

#[test]
fn a_disabled_control_is_dimmed_as_the_designs() {
    assert_eq!((CONTROL_DIM, SLIDER_DIM, RADIO_DIM, CHECK_DIM), (0.5, 0.55, 0.55, 0.6));
}

#[test]
fn the_transitions_are_the_designs() {
    assert_eq!(BUTTON_CHANGE, Duration::from_millis(120));
    assert_eq!(FIELD_CHANGE, Duration::from_millis(150));
    assert_eq!(DIALOG_OPEN, Duration::from_millis(120));
    assert_eq!(DIALOG_OPEN_SCALE, 0.98);
}

#[test]
fn the_roles_the_design_lacks_are_gone() {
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
fn the_tab_and_permission_type_is_the_designs() {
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
        (TypeStyle::SlateTitle, 18.0, 24.0, Weight::SemiBold),
        (TypeStyle::SlateHomeTitle, 20.0, 30.0, Weight::SemiBold),
    ];
    for (style, size, line, weight) in sets {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
    assert_eq!((design::REVEAL_BUTTON, design::SLATE_TEXT, design::OVERRIDE_MOBILE_ROW), (30.0, 512.0, 40.0));
}

#[test]
fn the_search_suggestions_are_the_rows_numbers() {
    assert_eq!(
        (TypeStyle::SuggestTitle.size(), TypeStyle::SuggestTitle.line_height(), TypeStyle::SuggestTitle.weight()),
        (15.0, 20.0, Weight::Medium)
    );
    assert_eq!(
        (TypeStyle::SuggestChip.size(), TypeStyle::SuggestChip.line_height(), TypeStyle::SuggestChip.weight()),
        (13.0, 15.6, Weight::Medium)
    );
    assert_eq!((design::SUGGEST_GAP, design::SUGGEST_LEAST, design::SUGGEST_MOST), (8.0, 380.0, 480.0));
    assert_eq!((design::SUGGEST_EDGE, design::SUGGEST_PAD_Y, design::SUGGEST_CHANNEL_ICON), (16.0, 3.0, 20.0));
    assert_eq!((design::SUGGEST_HEADING_PAD_Y, design::SUGGEST_HEADING_BELOW), (2.0, 2.0));
    assert_eq!((design::SUGGEST_HEADING_ICON, design::SUGGEST_KEYS_ICON), (14.0, 12.0));
    assert_eq!((design::SUGGEST_CLEAR_ICON, design::SUGGEST_CLEAR_RADIUS), (10.0, 3.0));
    assert_eq!(design::AvatarSize::Mark.px(), 16.0);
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
fn a_reaction_chip_is_thirty_high_round_eight() {
    assert_eq!((design::CHIP_HEIGHT, Radius::L.px()), (30.0, 8.0), "its height, and its corner as `Radius::L`");
    assert_eq!((design::CHIP_EMOJI, design::CHIP_GAP, design::CHIP_PAD), (20.0, 6.0, 6.0));
    assert_eq!((design::CHIP_COUNT_LEAST, design::CHIP_ADD_WIDTH), (12.0, 32.0));
    assert_eq!(
        (TypeStyle::ChipCount.size(), TypeStyle::ChipCount.line_height(), TypeStyle::ChipCount.weight()),
        (16.0, 16.0, Weight::SemiBold),
        "its count, 16 on a line of 16 at 600"
    );
    assert_eq!(design::THREAD_CHIP_HEIGHT, 26.0, "the thread's pill keeps what the chip used to be");
    assert_eq!(design::COUNT_SLIDE, Duration::from_millis(200), "the count's slide when it changes");
}

#[test]
fn the_invite_override_and_slate_sizes_are_the_designs() {
    assert_eq!((design::INVITE_INVITER_WIDTH, design::INVITE_INVITER_WIDE), (170.0, 190.0));
    assert_eq!((design::SLATE_FULL, design::OVERRIDE_OFFER_HEIGHT), (320.0, 30.0));
    assert_eq!((design::SLATE_ICON, design::SLATE_HOME_ICON), (44.0, 64.0));
    assert_eq!((design::SLATE_TEXT, design::SLATE_HOME_TEXT), (512.0, 448.0));
}

#[test]
fn ones_own_cards_actions_are_the_designs() {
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
fn the_section_tree_sits_where_the_designs_wrap_and_list_gap_put_it() {
    assert_eq!((design::SECTION_TREE_ABOVE, design::SECTION_TREE_BELOW), (6.0, 4.0));
}

#[test]
fn the_shells_colours_are_the_designs_in_both_schemes() {
    // The shell's colours through the theme's tokens.
    holds(&[
        (Role::Shell(ShellRole::RailItem), "29262F", "E5E6E9"),
        (Role::Shell(ShellRole::PanelControl), "201E24", "F2F3F4"),
        (Role::Shell(ShellRole::PanelRing), "C9C5D3@3%", "5C6370@4.4%"),
        (Role::Shell(ShellRole::ControlButtonText), "CECBD4", "737B8C"),
        (Role::Shell(ShellRole::DangerText), "E84D4A", "D92629"),
        (Role::Shell(ShellRole::TertiaryMuted), "9D97AA", "7E8696"),
        (Role::Shell(ShellRole::NewPill), "484B51", "484B51"),
        (Role::Shell(ShellRole::LiveBadge), "DC2626", "DC2626"),
        (Role::Shell(ShellRole::ModeratedMark), "EF4444", "EF4444"),
        (Role::Shell(ShellRole::HeadingRest), "9D97AA", "22252A"),
        (Role::Shell(ShellRole::BannerScrolledText), "FFFFFF", "22252A"),
        (Role::Shell(ShellRole::BannerScrolledShadow), "000000@90%", "000000@0%"),
        (Role::Shell(ShellRole::BannerShade), "000000@30%", "000000@30%"),
        (Role::Shell(ShellRole::CallCardEdge), "C9C5D3@6.8%", "5C6370@9.9%"),
        (Role::OwnerCrown, "D8B36F", "D8B36F"),
        // bg-secondary-alt is the well, which the person card's action group stands on.
        (Role::Surface(Surface::Well), "232028", "E6E7EA"),
    ]);
}

#[test]
fn the_rails_sizes_are_the_designs() {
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
fn the_panel_and_call_card_washes_are_the_designs_in_both_schemes() {
    // A person's wash, a button's hover, muted, muted under the pointer, disabled under the pointer, selected and under the
    // pointer, a media button (the hover surface at 70 %), on, its edge, and on under the pointer.
    holds(&[
        (Role::Shell(ShellRole::ControlButtonHoverText), "F4F4F6", "2E3138"),
        (Role::Shell(ShellRole::PanelPersonHover), "F4F4F6@3%", "22252A@3%"),
        (Role::Shell(ShellRole::ControlButtonHover), "CECBD4@10%", "737B8C@10%"),
        (Role::Shell(ShellRole::DangerWash), "E84D4A@10%", "D92629@10%"),
        (Role::Shell(ShellRole::DangerWashHover), "E84D4A@20%", "D92629@20%"),
        (Role::Shell(ShellRole::DangerWashDisabledHover), "E84D4A@15%", "D92629@15%"),
        (Role::Shell(ShellRole::SelectedHover), "F4F4F6@12%", "22252A@12%"),
        // The hover surface (white or ink at 5 %) at 70 %: 3.5 %.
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
fn the_panels_and_the_rails_type_is_the_designs() {
    // The panels' and the rail's type on the body's 1.5 leading, and the tooltip's 13/18 500.
    let sets = [
        (TypeStyle::UserName, 14.0, 18.0, Weight::Medium),
        (TypeStyle::UserStatus, 11.0, 14.0, Weight::Medium),
        (TypeStyle::CallState, 14.0, 18.0, Weight::SemiBold),
        (TypeStyle::MentionBadge, 11.0, 16.5, Weight::SemiBold),
        (TypeStyle::RailTipNote, 14.0, 18.0, Weight::Medium),
        // 16, 1.4, 600, and 13, 1.2, no weight: the tooltip's 500.
        (TypeStyle::RailTipName, 16.0, 22.4, Weight::SemiBold),
        (TypeStyle::RailTipStat, 13.0, 15.6, Weight::Medium),
        // 11, line-height 1, 600.
        (TypeStyle::KeyCap, 11.0, 11.0, Weight::SemiBold),
        // A row's title 13/16 600 (700 unread), its category 9/16 600, its username
        // 12/16 300, a heading 11 on 16 at 600.
        (TypeStyle::QuickTitle, 13.0, 16.0, Weight::SemiBold),
        (TypeStyle::QuickTitleUnread, 13.0, 16.0, Weight::Bold),
        (TypeStyle::QuickCategory, 9.0, 16.0, Weight::SemiBold),
        (TypeStyle::QuickSecond, 12.0, 16.0, Weight::Light),
        // The mobile sheet's name 15/18 500, its second line 13/16, its heading 12 at 600.
        (TypeStyle::QuickSheetTitle, 15.0, 18.0, Weight::Medium),
        (TypeStyle::QuickSheetSecond, 13.0, 16.0, Weight::Regular),
        (TypeStyle::QuickSheetHeading, 12.0, 16.0, Weight::SemiBold),
        // A channel's mobile sheet: its name 18/28 600, the line under it and the topic 14/20, a quick
        // action's words 11/16 500, a tab's 16/24 500.
        (TypeStyle::ChannelSheetName, 18.0, 28.0, Weight::SemiBold),
        (TypeStyle::ChannelSheetLine, 14.0, 20.0, Weight::Regular),
        (TypeStyle::QuickAction, 11.0, 16.0, Weight::Medium),
        (TypeStyle::SheetTab, 16.0, 24.0, Weight::Medium),
        // A conversation's people in that sheet: a group's heading 14/20 600, a person's name 16/24 500.
        (TypeStyle::SheetGroup, 14.0, 20.0, Weight::SemiBold),
        (TypeStyle::SheetPerson, 16.0, 24.0, Weight::Medium),
        (TypeStyle::QuickHeading, 11.0, 16.0, Weight::SemiBold),
        // 0.55rem, 600; and 15, 600.
        (TypeStyle::AltBadge, 8.8, 12.0, Weight::SemiBold),
        (TypeStyle::SpoilerPill, 15.0, 18.0, Weight::SemiBold),
        (TypeStyle::Badge, 10.0, 10.0, Weight::SemiBold),
        (TypeStyle::SeatName, 13.0, 20.0, Weight::Medium),
        // The header button's keys, 10/500.
        (TypeStyle::QuickKey, 10.0, 16.0, Weight::Medium),
    ];
    for (style, size, line, weight) in sets {
        assert_eq!((style.size(), style.line_height(), style.weight()), (size, line, weight), "{style:?}");
    }
}

#[test]
fn the_rail_tooltips_bars_gap_and_the_muted_tile_are_the_designs() {
    // 34, 40 and 11 px; a skeleton line is a pill; a gap of 0.25rem 0.625rem; a muted tile's opacity 0.5; the durations' popup,
    // 13.75rem.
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
        "a conversation muted is the design's; a server signed out is ours"
    );
    assert_eq!(design::STATUS_EXPIRY_WIDTH, 220.0);
}

#[test]
fn the_new_pills_shadow_is_the_designs_in_both_schemes() {
    // `0 0.625rem 1.25rem -0.75rem` at 0.75 and `0 0.25rem 0.375rem -0.125rem` at 0.45.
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
    // The slide a row makes as it arrives and leaves.
    assert_eq!(design::RAIL_DM_SLIDE, 88.0);
}

#[test]
fn the_new_pill_and_the_rail_tooltip_are_the_designs() {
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
fn a_folded_rows_faces_are_the_designs() {
    assert_eq!((design::FOLDED_FACE, design::FOLDED_FACE_OVERLAP_SHARE, design::FOLDED_FACE_RING), (28.0, 0.35, 1.4));
    assert_eq!(design::FOLDED_FACES, 5);
    assert_eq!(
        (design::FOLDED_ROW_MARGIN, design::FOLDED_ROW_PAD_X, design::FOLDED_ROW_PAD_Y, design::FOLDED_ROW_GAP),
        (8.0, 8.0, 4.0, 6.0)
    );
    assert_eq!((design::FOLDED_CHANNEL_MARGIN_START, design::FOLDED_CHANNEL_MARGIN_TOP), (24.0, 4.0));
}

#[test]
fn the_rails_motion_is_the_designs() {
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
            design::RAIL_FOLDER_OPEN,
        ],
        [ms(70), ms(200), ms(260), ms(200), ms(320), ms(180), ms(160), ms(70), ms(220), ms(200), ms(120), ms(200)]
    );
    assert_eq!(design::RAIL_SHAPE_CURVE.points(), [0.0, 0.0, 0.58, 1.0]);
    assert_eq!(design::RAIL_PILL_CURVE.points(), [0.25, 0.1, 0.25, 1.0]);
    assert_eq!(design::RAIL_DM_IN_CURVE.points(), [0.165, 0.84, 0.44, 1.0]);
    assert_eq!(design::RAIL_DM_OUT_CURVE.points(), [0.645, 0.045, 0.355, 1.0]);
    assert_eq!(design::RAIL_FOLDER_OPEN_CURVE.points(), [0.25, 0.1, 0.25, 1.0]);
    assert_eq!(design::CURVES.len(), 6);
}

#[test]
fn the_user_panel_and_the_call_card_are_the_designs() {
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
fn the_status_menu_the_custom_status_dialog_and_the_bottom_bar_are_the_designs() {
    // The status menu, the custom status dialog, the mobile bottom bar.
    assert_eq!(
        [design::STATUS_MENU_DOT, design::STATUS_MENU_CARET, design::STATUS_MENU_WIDTH, design::STATUS_MENU_AWAY],
        [14.0, 14.0, 280.0, 12.0]
    );
    assert_eq!((design::CUSTOM_STATUS_WIDTH, design::CUSTOM_STATUS_EMOJI), (457.0, 32.0));
    assert_eq!(
        [design::BOTTOM_BAR_HEIGHT, design::BOTTOM_TAB_ICON, design::BOTTOM_TAB_GAP, design::BOTTOM_TAB_PAD],
        [60.0, 24.0, 4.0, 8.0]
    );
    // The label: 0.625rem, 600, on the body's line-height 1.5.
    let label = TypeStyle::TabLabel;
    assert_eq!((label.size(), label.line_height(), label.weight()), (10.0, 15.0, Weight::SemiBold));
}

#[test]
fn homes_list_is_the_designs() {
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
fn the_favourites_list_is_the_designs() {
    // The canvas's nodes 7360 and 7394.
    assert_eq!(
        [design::FAVOURITE_ROW, design::FAVOURITE_HEADING, design::FAVOURITE_PAD_Y, design::FAVOURITE_BADGE],
        [36.0, 32.0, 6.0, 14.0]
    );
    assert_eq!(design::IconSize::Field.px(), 12.0, "the badge's glyph and the heading's caret");
}

#[test]
fn the_day_and_new_lines_are_the_designs() {
    // The canvas's nodes 7152 and 7153.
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
fn a_voice_channels_count_against_its_limit_is_the_designs() {
    assert_eq!(
        (
            design::VOICE_COUNT_HEIGHT,
            design::VOICE_COUNT_USERS,
            design::VOICE_COUNT_LIMIT,
            design::VOICE_COUNT_NOTCH,
            design::VOICE_COUNT_END,
        ),
        (16.0, 28.0, 20.0, 5.0, 4.0)
    );
    assert_eq!(
        (TypeStyle::VoiceCount.size(), TypeStyle::VoiceCount.line_height(), TypeStyle::VoiceCount.weight()),
        (12.0, 16.0, Weight::Medium)
    );
}

#[test]
fn the_edited_mark_is_set_on_the_messages_line_and_grows_with_it() {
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
fn the_composers_box_is_the_designs_58_and_48_on_mobile() {
    // The canvas's node 209 and composer wrapper.
    let line = TypeStyle::Message.line_height();
    assert_eq!(line + 2.0 * design::COMPOSER_TEXT_INSET, design::HIT_TARGET);
    assert_eq!(design::HIT_TARGET + 2.0 * design::COMPOSER_PAD_Y, 58.0);
    assert_eq!(design::HIT_TARGET + 2.0 * design::COMPOSER_PAD_Y_MOBILE, 48.0);
    assert_eq!((design::COMPOSER_PAD_X, design::COMPOSER_GAP, design::COMPOSER_FIELD_PAD_X), (8.0, 4.0, 4.0));
    assert_eq!(design::COMPOSER_ROOM, 58.0 + 2.0 * design::FOOTER_INSET);
}

#[test]
fn a_phones_header_is_64_high_with_40_round_buttons_that_rise_to_the_tertiary_with_a_tenth_of_the_text() {
    // The canvas's planned.header.mobile: the box, the buttons, and the pressed fill, 3E3C44 / CBCDD1.
    assert_eq!((design::PANE_HEADER_HEIGHT_MOBILE, design::ROUND_TOOL), (64.0, 40.0));
    assert_eq!(design::IconSize::M.px(), 20.0, "the glyph in a round button");
    assert_eq!((design::IconSize::L.px(), design::IconSize::S.px()), (24.0, 16.0), "the mark, the caret");
}

#[test]
fn the_status_popups_distances_the_key_cap_and_the_skeleton_are_the_designs() {
    // A menu margin of 1rem and an expiry popup of 0.375rem; the menu hangs 8 off the status row, which stands 0.75rem
    // inside the card.
    assert_eq!((design::STATUS_MENU_AWAY, design::STATUS_EXPIRY_AWAY), (12.0, 6.0));
    // A gap of 0.375rem over the tooltip, 0.125rem between keys; 1.25rem square at least, 0.3125rem each side, 0.25rem
    // corners.
    assert_eq!((design::KEY_HINT_TIP_GAP, design::KEY_HINT_GAP), (6.0, 2.0));
    assert_eq!(
        (design::KEY_CAP_LEAST, design::KEY_CAP_HEIGHT, design::KEY_CAP_PAD_X, design::KEY_CAP_RADIUS),
        (20.0, 20.0, 5.0, 4.0)
    );
    // Dark: the secondary ground and text; light: `hsl(0, 0%, 18%)` with the dark text.
    holds(&[
        (Role::Shell(ShellRole::KeyCapGround), "1A181E", "2E2E2E"),
        (Role::Shell(ShellRole::KeyCapText), "E5E4E9", "FAFAFA"),
        // The accent and hover modifiers; primary ground in dark, secondary in light.
        (Role::Shell(ShellRole::SwitcherSelected), "C9C5D3@15%", "17191C@5%"),
        (Role::Shell(ShellRole::SwitcherField), "0C0B0E", "EBECEF"),
        (Role::Shell(ShellRole::SwitcherBadge), "2A2730", "DEE0E4"),
        (Role::Shell(ShellRole::SwitcherOpener), "29262F", "DCDEE2"),
        (Role::Shell(ShellRole::RoundToolHover), "3E3C44", "CBCDD1"),
        // A channel sheet's chosen tab, brand-primary-light in dark and brand-primary-foreground in light; its
        // quick action on the secondary-alt ground in dark and the hover modifier in light.
        (Role::Shell(ShellRole::SheetTab), "B0ADFF", "413CDD"),
        (Role::Shell(ShellRole::QuickAction), "232028", "17191C@5%"),
        // The bar is the accent modifier.
        (Role::Border(Border::Subtle), "C9C5D3@15%", "5C6370@22%"),
    ]);
    // 0.45, a 105 degree band of the primary text at 7 % on a 200 % ground that moves from -50 % to 150 % over 3.2 s,
    // linear.
    assert_eq!(design::SKELETON_OPACITY, 0.45);
    assert_eq!((design::SKELETON_SHIMMER_DEGREES, design::SKELETON_SHIMMER_SHARE), (105.0, 0.07));
    assert_eq!(
        (design::SKELETON_SHIMMER_WIDTH_SHARE, design::SKELETON_SHIMMER_FROM_SHARE, design::SKELETON_SHIMMER_TO_SHARE),
        (2.0, -0.5, 1.5)
    );
    assert_eq!(design::SKELETON_SHIMMER, Duration::from_millis(3200));
}

#[test]
fn the_mobile_settings_fade_and_the_note_sheet_are_the_designs() {
    // The header fades in 0.08 s, the content in 0.15 s; the note sheet is 2.125rem below the top, a title row 0.75rem
    // and 2.75rem, six to twelve rows of 20.
    assert_eq!(
        (design::SETTINGS_HEADER_FADE, design::SETTINGS_CONTENT_FADE),
        (Duration::from_millis(80), Duration::from_millis(150))
    );
    assert_eq!((design::NOTE_SHEET_TOP_GAP, design::SHEET_HEADER_PAD, design::SHEET_HEADER_SLOT), (34.0, 12.0, 44.0));
    // A phone's search sheet: its field 2.75rem tall, its magnifier 0.875rem in.
    assert_eq!((design::SEARCH_SHEET_FIELD, design::SEARCH_SHEET_FIELD_PAD), (44.0, 14.0));
    assert_eq!(
        (design::NOTE_SHEET_LEAST_ROWS, design::NOTE_SHEET_MOST_ROWS, design::NOTE_SHEET_PAD, design::NOTE_SHEET_LINE),
        (6.0, 12.0, 12.0, 20.0)
    );
}

#[test]
fn a_toasts_place_and_a_connection_bar_are_the_designs() {
    // 1.5rem below the top (1rem on mobile), in from 30 above over 0.2 s, 90 % of the window at most; 3 s on success, 5 s
    // on an error.
    assert_eq!((design::TOAST_TOP, design::TOAST_TOP_MOBILE, design::TOAST_RISE), (24.0, 16.0, 30.0));
    assert_eq!((design::TOAST_MOST_SHARE, design::TOAST_IN), (0.9, Duration::from_millis(200)));
    assert_eq!(
        (design::TOAST_SUCCESS_FOR, design::TOAST_FAILURE_FOR),
        (Duration::from_secs(3), Duration::from_secs(5))
    );
    assert_eq!((design::TOAST_PAD_X_MOBILE, design::TOAST_PAD_Y_MOBILE), (16.0, 10.0));
    // A connection bar: 2.25rem high, `#4e5058` with white words, in both schemes.
    assert_eq!(design::NAG_HEIGHT, 36.0);
    holds(&[
        (Role::Shell(ShellRole::NagGround), "4E5058", "4E5058"),
        (Role::Shell(ShellRole::NagText), "FFFFFF", "FFFFFF"),
    ]);
    // A 0.25rem bar, 0.375rem above and below, 1rem before and 0.75rem after.
    assert_eq!(
        (design::CALLOUT_BAR, design::CALLOUT_PAD_Y, design::CALLOUT_PAD_START, design::CALLOUT_PAD_END),
        (4.0, 6.0, 16.0, 12.0)
    );
}

#[test]
fn the_viewers_step_arrows_are_the_designs() {
    holds(&[
        (Role::HudGround, "000000@58%", "000000@58%"),
        (Role::HudEdge, "FFFFFF@11%", "FFFFFF@11%"),
        (Role::HudHover, "FFFFFF@13%", "FFFFFF@13%"),
        (Role::OnHudMuted, "FFFFFF@72%", "FFFFFF@72%"),
        (Role::OnHud, "FFFFFF@92%", "FFFFFF@92%"),
    ]);
    let rest = button(ButtonVariant::Hud, Interaction::Idle);
    assert_eq!((rest.fill, rest.text, rest.border), (Some(Role::HudGround), Role::OnHudMuted, Some(Role::HudEdge)));
    let hover = button(ButtonVariant::Hud, Interaction::Hover);
    assert_eq!((hover.fill, hover.text, hover.border), (Some(Role::HudHover), Role::OnHud, Some(Role::HudEdge)));
    assert_eq!(button_glyph(ButtonVariant::Hud, Interaction::Hover), Role::OnHud, "its glyph lights");
    for variant in
        ButtonVariant::ALL.into_iter().filter(|variant| !matches!(variant, ButtonVariant::Hud | ButtonVariant::React))
    {
        let at_rest = button(variant, Interaction::Idle).text;
        for interaction in Interaction::ALL {
            assert_eq!(button_glyph(variant, interaction), at_rest, "{variant:?} {interaction:?}: never lit");
        }
    }
    assert_eq!((design::VIEWER_STEP, design::VIEWER_STEP_RADIUS, design::VIEWER_STEP_INSET), (48.0, 18.0, 6.0));
    let black = Rgb::hex(0);
    for scheme in Scheme::ALL {
        let layers: Vec<_> = Lift::Hud
            .layers(scheme)
            .iter()
            .map(|s| (s.offset_y, s.blur, s.spread, s.color.rgb, s.color.alpha))
            .collect();
        assert_eq!(layers, [(10.0, 28.0, 0.0, black, fx("000000@42%").alpha)], "{scheme:?}");
    }
}
