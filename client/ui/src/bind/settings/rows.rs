//! The person's pages as rows: each catalogue row drawn from what the window says of its control, and a person's act on
//! one sent back by the row's place.

use super::{phrase, said};
use crate::bind::{Held, person_card};
use crate::{FiguredView, MenuChoice, RowAct, RowPart, RowView, SectionView, Send, SettingKind, StepView, SubView};
use screens::frame::{Frame, PreviewStand};
use screens::settings_catalogue::{
    Choice, Control, Kind, Note, RowDid, RowEntry, RowId, Said, SectionId, SectionLook, SelectWidth, Step,
};
use screens::{SettingsTarget, Window, WindowMessage};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Words};

/// Models of one kind, one for each place a row or list has, made as they are first wanted and kept, so what a model
/// holds keeps its place in Slint however often it is set again.
pub(super) struct Pool<T: 'static>(RefCell<Vec<Rc<VecModel<T>>>>);

impl<T: Clone + 'static> Pool<T> {
    pub(super) fn new() -> Pool<T> {
        Pool(RefCell::new(Vec::new()))
    }

    /// The model at `place`.
    pub(super) fn at(&self, place: usize) -> Rc<VecModel<T>> {
        let mut all = self.0.borrow_mut();
        while all.len() <= place {
            all.push(Rc::new(VecModel::default()));
        }
        all[place].clone()
    }
}

/// What the rows keep between shows: which row each place is, and the models their lists are in.
pub(super) struct Models {
    ids: RefCell<Vec<RowId>>,
    /// The body's sections in the order drawn: the id of each headed one, which the scroll-spy follows; none for the rest.
    order: RefCell<Vec<Option<SectionId>>>,
    sections: Rc<VecModel<SectionView>>,
    subs: Pool<SubView>,
    lists: Pool<RowView>,
    choices: Pool<MenuChoice>,
    steps: Pool<StepView>,
    /// The roles the preview card lists.
    card: person_card::Models,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            ids: RefCell::new(Vec::new()),
            order: RefCell::new(Vec::new()),
            sections: Rc::new(VecModel::default()),
            subs: Pool::new(),
            lists: Pool::new(),
            choices: Pool::new(),
            steps: Pool::new(),
            card: person_card::Models::new(),
        }
    }

    /// Forgets every place: what is shown next is numbered from the first.
    pub(super) fn restart(&self) {
        self.ids.borrow_mut().clear();
    }
}

/// `said` in `words`' language; a percentage as the language writes one.
pub(super) fn spoken(said: &Said, words: &Words) -> SharedString {
    match said {
        Said::Percent(percent) => super::said(words.percent(*percent)),
        Said::Phrase(_) | Said::Text(_) | Said::Sentence(_) | Said::Plain(_) => super::said(said.say(words)),
    }
}

/// The words under a row or heading: what its state says, else the catalogue's own.
fn noted(own: Option<Note>, state: Option<&Said>, words: &Words) -> SharedString {
    if let Some(state) = state {
        return spoken(state, words);
    }
    match own {
        Some(Note::Phrase(note)) => phrase(words, note),
        Some(Note::Text(note)) => said(words.text(note)),
        Some(Note::Said) | None => SharedString::default(),
    }
}

/// A dB figure as the single precision a slider is drawn in.
fn small(value: i32) -> f32 {
    f32::from(i16::try_from(value).unwrap_or_default())
}

fn part(id: RowId) -> RowPart {
    match id {
        RowId::DisplayName => RowPart::DisplayName,
        RowId::Avatar => RowPart::Avatar,
        RowId::AccentColor => RowPart::AccentColor,
        RowId::Pronouns => RowPart::Pronouns,
        RowId::Banner => RowPart::Banner,
        RowId::AboutMe => RowPart::AboutMe,
        RowId::MessagesPreview => RowPart::MessagesPreview,
        RowId::ThemeLink => RowPart::ThemeLink,
        RowId::BaseTheme => RowPart::BaseTheme,
        RowId::MicTest => RowPart::MicTest,
        RowId::CameraTest => RowPart::CameraTest,
        RowId::ClientFacts => RowPart::ClientFacts,
        RowId::BuiltWith => RowPart::BuiltWith,
        _ => RowPart::None,
    }
}

fn width(kind: Kind) -> crate::SelectWidth {
    match kind {
        Kind::Select(SelectWidth::Small) => crate::SelectWidth::Small,
        Kind::Select(SelectWidth::Wide) => crate::SelectWidth::Wide,
        Kind::Select(SelectWidth::Full) => crate::SelectWidth::Full,
        Kind::Select(SelectWidth::Medium)
        | Kind::Switch
        | Kind::Steps
        | Kind::Slider
        | Kind::Button
        | Kind::Value
        | Kind::Part => crate::SelectWidth::Medium,
    }
}

/// `steps` set into the model of the row at `index`.
fn marks(steps: &[Step], index: usize, models: &Models, words: &Words) -> ModelRc<StepView> {
    let model = models.steps.at(index);
    crate::bind::rows(
        &model,
        steps.iter().map(|Step { figure, spoken: heard, labelled, default }| StepView {
            figure: spoken(figure, words),
            spoken: spoken(heard, words),
            labelled: *labelled,
            default: *default,
        }),
    );
    ModelRc::from(model)
}

/// `row` as the page draws it, numbered as the next place; what its `control` shows is set into the models of its place.
pub(super) fn row_view(window: &Window, row: &RowEntry, control: &Control, models: &Models) -> RowView {
    let words = window.words();
    let index = {
        let mut ids = models.ids.borrow_mut();
        ids.push(row.id);
        ids.len() - 1
    };
    let mut view = RowView {
        index: i32::try_from(index).unwrap_or(i32::MAX),
        label: phrase(words, row.label),
        titled: row.titled,
        note: noted(row.note, None, words),
        enabled: true,
        ..RowView::default()
    };
    match control {
        Control::Switch { on, enabled, note } => {
            view.kind = SettingKind::Switch;
            view.on = *on;
            view.enabled = *enabled;
            view.note = noted(row.note, note.as_ref(), words);
        }
        Control::Select { choices, open, enabled, note } => {
            let model = models.choices.at(index);
            crate::bind::rows(
                &model,
                choices.iter().map(|Choice { label, note, chosen }| MenuChoice {
                    label: spoken(label, words),
                    note: note.as_ref().map(|note| spoken(note, words)).unwrap_or_default(),
                    chosen: *chosen,
                    ..MenuChoice::default()
                }),
            );
            view.kind = SettingKind::Select;
            view.choices = ModelRc::from(model);
            view.shown = choices
                .iter()
                .find(|choice| choice.chosen)
                .map(|choice| spoken(&choice.label, words))
                .unwrap_or_default();
            view.open = *open;
            view.enabled = *enabled;
            view.width = width(row.kind);
            view.note = noted(row.note, note.as_ref(), words);
        }
        Control::Steps { steps, at, reset } => {
            view.kind = SettingKind::Steps;
            view.steps = marks(steps, index, models, words);
            view.at = i32::try_from(*at).unwrap_or_default();
            view.reset = reset.map(|reset| phrase(words, reset)).unwrap_or_default();
        }
        Control::Slider { value, least, most, figure, enabled, note, marks: stops, reset } => {
            view.kind = SettingKind::Slider;
            view.slider = FiguredView {
                value: small(*value),
                least: small(*least),
                most: small(*most),
                figure: spoken(figure, words),
                enabled: *enabled,
                marks: marks(stops, index, models, words),
            };
            view.reset = reset.map(|reset| phrase(words, reset)).unwrap_or_default();
            view.note = noted(row.note, note.as_ref(), words);
        }
        Control::Button { label, enabled, danger, note } => {
            view.kind = SettingKind::Button;
            view.button = phrase(words, *label);
            view.enabled = *enabled;
            view.danger = *danger;
            view.note = noted(row.note, note.as_ref(), words);
        }
        Control::Value(value) => {
            view.kind = SettingKind::Value;
            view.value = spoken(value, words);
        }
        Control::Part => {
            view.kind = SettingKind::Part;
            view.part = part(row.id);
        }
    }
    view
}

/// The sections of the page `target` as the person's settings say them, each with its sub-headings and the rows the
/// window offers now.
pub(super) fn body(
    window: &Window,
    target: SettingsTarget,
    models: &Models,
    held: &Held,
    frame: &Frame,
) -> ModelRc<SectionView> {
    let words = window.words();
    let mut sections = Vec::new();
    let mut lists = 0;
    let mut order = Vec::new();
    for section in window.sections_shown(target) {
        let mut subs = Vec::new();
        for sub in section.subs {
            let rows: Vec<RowView> = sub
                .rows
                .iter()
                .filter_map(|row| window.row(row.id).map(|control| row_view(window, row, &control, models)))
                .collect();
            if rows.is_empty() {
                continue;
            }
            let list = models.lists.at(lists);
            lists += 1;
            crate::bind::rows(&list, rows);
            subs.push(SubView {
                heading: sub.heading.map(|heading| phrase(words, heading)).unwrap_or_default(),
                rows: ModelRc::from(list),
            });
        }
        if subs.is_empty() {
            continue;
        }
        let model = models.subs.at(sections.len());
        crate::bind::rows(&model, subs);
        order.push(section.heading.and(Some(section.id)));
        sections.push(SectionView {
            key: section.id as i32,
            heading: section.heading.map(|heading| phrase(words, heading)).unwrap_or_default(),
            description: noted(section.description, window.section_note(section.id).as_ref(), words),
            subs: ModelRc::from(model),
            carded: section.look == SectionLook::Card,
            ..previewed(window, section.look, models, held, frame)
        });
    }
    *models.order.borrow_mut() = order;
    crate::bind::rows(&models.sections, sections);
    ModelRc::from(models.sections.clone())
}

/// The person's own card beside or under a section whose look is `Previewed`, as the form would save it; nothing for
/// another look.
fn previewed(window: &Window, look: SectionLook, models: &Models, held: &Held, frame: &Frame) -> SectionView {
    let nothing = SectionView::default();
    if look != SectionLook::Previewed {
        return nothing;
    }
    let (Some(place), Some(card)) = (window.account(), window.profile_preview()) else { return nothing };
    let shown = person_card::view(window, place, held, &card, "preview", &models.card);
    let stand = frame.profile_stand();
    let (gap, zoom) = (stand.gap(frame.view.room.width), held.zoom.get());
    let laid = window.settings_shown(frame);
    SectionView {
        previewed: true,
        preview_beside: stand == PreviewStand::Beside,
        preview_gap: gap * zoom,
        preview_width: frame.profile_preview_width(frame.settings_column(laid)) * zoom,
        preview_label: phrase(window.words(), Phrase::ProfilePreview),
        card: shown,
        ..nothing
    }
}

/// The section the body's `index`th is, when it is a headed one.
pub(super) fn section_at(held: &Held, index: i32) -> Option<SectionId> {
    usize::try_from(index).ok().and_then(|at| held.settings.rows.order.borrow().get(at).copied().flatten())
}

/// What a person's `act` on the row at `index` asks, once the window can say what it means.
pub(super) fn did(held: &Held, send: &Send, index: i32, act: RowAct, value: i32) {
    let Some(id) = usize::try_from(index).ok().and_then(|at| held.settings.rows.ids.borrow().get(at).copied()) else {
        return;
    };
    let at = usize::try_from(value).ok();
    let did = match act {
        RowAct::Toggled => Some(RowDid::Toggled),
        RowAct::Opened => Some(RowDid::Opened),
        RowAct::Dismissed => Some(RowDid::Dismissed),
        RowAct::Chose => at.map(RowDid::Chose),
        RowAct::Stepped => at.map(RowDid::Stepped),
        RowAct::Reset => Some(RowDid::Reset),
        RowAct::Slid => Some(RowDid::Slid { value, settled: false }),
        RowAct::Settled => Some(RowDid::Slid { value, settled: true }),
        RowAct::Pressed => Some(RowDid::Pressed),
    };
    let Some(did) = did else { return };
    send(WindowMessage::SettingsRow(id, did));
}
