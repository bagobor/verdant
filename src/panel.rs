//! The look and the layout of the viewer's controls: a bar across the top with the
//! plant, its seed and its age, a rail of tabs, the settings of one tab, and what the
//! picture itself carries (the plant's figures, the level on show, the last message).
//!
//! The settings are still made where they were, by `Editor` in `main.rs`, one control
//! after another. This module decides which of them are drawn (one tab's sections, or
//! the rows a search finds) and how a row looks.

use std::cell::RefCell;

use bevy_egui::egui;
use egui::{Align, Align2, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, vec2};
use verdant_plants::plant::{Plant, PlantKind, PlantSpec};

use super::{Scene, Viewer};

/// Height of the bar across the top, width of the rail of tabs and of the settings.
pub const BAR: f32 = 40.0;
pub const RAIL: f32 = 64.0;
pub const SETTINGS: f32 = 348.0;

/// Width kept free for the scroll bar at the right of the settings.
pub const SCROLL: f32 = 8.0;

/// Width of the name in a row; the control takes the rest.
const NAME: f32 = 144.0;

/// Width of the number beside a slider.
const NUMBER: f32 = 68.0;

const GROUND: Color32 = Color32::from_rgb(0x1c, 0x1f, 0x1d);
const RAIL_GROUND: Color32 = Color32::from_rgb(0x16, 0x18, 0x17);
const WELL: Color32 = Color32::from_rgb(0x11, 0x13, 0x12);
const CONTROL: Color32 = Color32::from_rgb(0x2b, 0x30, 0x2d);
const CONTROL_HOVERED: Color32 = Color32::from_rgb(0x37, 0x3d, 0x39);
const CONTROL_HELD: Color32 = Color32::from_rgb(0x44, 0x4b, 0x46);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x32, 0x2f);
/// The outline of a control, so that an empty checkbox reads on the ground.
const EDGE: Color32 = Color32::from_rgb(0x48, 0x50, 0x4a);
const TEXT: Color32 = Color32::from_rgb(0xdd, 0xe2, 0xdc);
const QUIET: Color32 = Color32::from_rgb(0x98, 0xa0, 0x98);
const LEAF: Color32 = Color32::from_rgb(0x8c, 0xcf, 0x7e);
const AMBER: Color32 = Color32::from_rgb(0xe6, 0xb4, 0x5a);

/// Sets egui's style to the viewer's: dark, one green for what is chosen, rows on an
/// even rhythm.
pub fn theme(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Small, FontId::new(11.5, Proportional)),
            (TextStyle::Body, FontId::new(13.0, Proportional)),
            (TextStyle::Button, FontId::new(13.0, Proportional)),
            (TextStyle::Heading, FontId::new(15.0, Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(12.0, egui::FontFamily::Monospace),
            ),
        ]
        .into();
        let spacing = &mut style.spacing;
        spacing.item_spacing = vec2(8.0, 5.0);
        spacing.button_padding = vec2(8.0, 3.0);
        spacing.interact_size = vec2(52.0, 20.0);
        spacing.slider_rail_height = 4.0;
        spacing.indent = 12.0;
        spacing.scroll.bar_width = 6.0;
        spacing.scroll.floating = true;
        // The bar has a lane of its own beside the numbers, see `SCROLL`.
        spacing.scroll.floating_allocated_width = SCROLL;

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.panel_fill = GROUND;
        visuals.window_fill = Color32::from_rgb(0x24, 0x28, 0x26);
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.extreme_bg_color = WELL;
        visuals.faint_bg_color = Color32::from_rgb(0x21, 0x24, 0x22);
        visuals.override_text_color = None;
        visuals.weak_text_color = Some(QUIET);
        visuals.slider_trailing_fill = true;
        visuals.indent_has_left_vline = false;
        visuals.collapsing_header_frame = false;
        visuals.selection.bg_fill = Color32::from_rgb(0x4f, 0x8a, 0x45);
        visuals.selection.stroke = Stroke::new(1.0, TEXT);
        visuals.hyperlink_color = LEAF;
        visuals.warn_fg_color = AMBER;
        let radius = CornerRadius::same(4);
        visuals.window_corner_radius = CornerRadius::same(6);
        visuals.menu_corner_radius = CornerRadius::same(6);
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = GROUND;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.noninteractive.corner_radius = radius;
        for (state, fill, text) in [
            (&mut widgets.inactive, CONTROL, TEXT),
            (&mut widgets.hovered, CONTROL_HOVERED, Color32::WHITE),
            (&mut widgets.active, CONTROL_HELD, Color32::WHITE),
            (&mut widgets.open, CONTROL_HOVERED, Color32::WHITE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, EDGE);
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
    });
}

// ---------------------------------------------------------------------------------------
// What is drawn
// ---------------------------------------------------------------------------------------

/// The tabs of the settings. A section of the panel belongs to one by its title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Shape,
    Foliage,
    Bloom,
    Surface,
    Scene,
    Export,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Shape,
        Tab::Foliage,
        Tab::Bloom,
        Tab::Surface,
        Tab::Scene,
        Tab::Export,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Shape => "Shape",
            Tab::Foliage => "Foliage",
            Tab::Bloom => "Bloom",
            Tab::Surface => "Surface",
            Tab::Scene => "Scene",
            Tab::Export => "Export",
        }
    }

    /// The tab of this name, as `--tab` takes it.
    pub fn from_slug(slug: &str) -> Option<Tab> {
        Tab::ALL
            .into_iter()
            .find(|tab| tab.label().eq_ignore_ascii_case(slug))
    }

    fn about(self) -> &'static str {
        match self {
            Tab::Shape => "Stems, branches, wood and bark",
            Tab::Foliage => "Leaves, needles and fronds",
            Tab::Bloom => "Flowers, fruits, cones and what else a plant carries",
            Tab::Surface => "Colours, season, look and glow",
            Tab::Scene => "Wind and the view",
            Tab::Export => "Mesh detail, levels of detail and files",
        }
    }

    /// The tab of a section. One with a title this does not know is part of the shape,
    /// so a new section shows up without being listed here.
    pub fn of(section: &str) -> Tab {
        match section {
            "Leaves" | "Needles" | "Fronds" => Tab::Foliage,
            "Flowers" | "Fruits" | "Berries" | "Cones" | "Flower heads" | "Seed heads"
            | "Organs" => Tab::Bloom,
            "Colours" | "Season" | "Look" | "Glow" => Tab::Surface,
            "Wind" | "View" => Tab::Scene,
            "Detail" | "Export" | "Parameter file" => Tab::Export,
            _ => Tab::Shape,
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The section the bar across the top stands for: the viewer does not draw it.
const IN_BAR: &str = "Age";

/// Which sections and rows are drawn. By default all of them, which is what the tests
/// and `describe` go through; the viewer narrows it for the time it draws its settings.
#[derive(Default)]
struct Shown {
    /// The one tab drawn, when nothing is searched for. None: everything is drawn.
    tab: Option<Tab>,
    /// What is searched for, in lower case. Then every tab's rows are gone through and
    /// those that match are drawn.
    find: String,
    /// The sections being drawn, the innermost last.
    open: Vec<Level>,
    /// The tabs that had something, as bits.
    seen: u8,
    /// A search drew a row.
    found: bool,
}

#[derive(Default)]
struct Level {
    /// The search matched the section's title: all its rows are drawn.
    whole: bool,
    /// The title, not yet written above a row the search found.
    heading: Option<String>,
}

thread_local! {
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
}

/// Narrows what is drawn to one tab, or to what a search finds.
pub fn show_only(tab: Tab, find: &str) {
    SHOWN.set(Shown {
        tab: Some(tab),
        find: find.trim().to_lowercase(),
        ..Shown::default()
    });
}

/// Everything is drawn again. Gives the tabs that had something since `show_only`, as
/// bits, and whether a search drew a row.
pub fn show_all() -> (u8, bool) {
    let shown = SHOWN.replace(Shown::default());
    (shown.seen, shown.found)
}

pub fn searching() -> bool {
    SHOWN.with_borrow(|shown| !shown.find.is_empty())
}

/// How a section is to be drawn.
pub enum Section {
    /// Not at all: it is on another tab.
    Hidden,
    /// Under its header, which folds it.
    Open,
    /// The rows a search finds, under the section's title if there are any.
    Found,
}

/// Call before a section's controls, and [`leave`] after them unless it is hidden.
pub fn enter(title: &str) -> Section {
    SHOWN.with_borrow_mut(|shown| {
        let Some(only) = shown.tab else {
            shown.open.push(Level::default());
            return Section::Open;
        };
        if title == IN_BAR {
            return Section::Hidden;
        }
        // A section inside another is on that one's tab.
        let outer = !shown.open.is_empty();
        if !outer {
            shown.seen |= Tab::of(title).bit();
        }
        if !shown.find.is_empty() {
            shown.open.push(Level {
                whole: title.to_lowercase().contains(&shown.find),
                heading: Some(title.to_string()),
            });
            Section::Found
        } else if outer || only == Tab::of(title) {
            shown.open.push(Level::default());
            Section::Open
        } else {
            Section::Hidden
        }
    })
}

pub fn leave() {
    SHOWN.with_borrow_mut(|shown| {
        shown.open.pop();
    });
}

/// True if the control of this name is to be drawn. During a search the first row
/// found in a section gets the section's title above it.
pub fn row_shown(ui: &mut egui::Ui, label: &str) -> bool {
    let headings = SHOWN.with_borrow_mut(|shown| {
        let only = shown.tab?;
        if shown.find.is_empty() {
            // What stands in no section is part of the shape.
            if shown.open.is_empty() {
                shown.seen |= Tab::Shape.bit();
                return (only == Tab::Shape).then(Vec::new);
            }
            return Some(Vec::new());
        }
        let found = label.to_lowercase().contains(&shown.find)
            || shown.open.iter().any(|level| level.whole);
        if !found {
            return None;
        }
        shown.found = true;
        Some(
            shown
                .open
                .iter_mut()
                .filter_map(|level| level.heading.take())
                .collect(),
        )
    });
    let everything = SHOWN.with_borrow(|shown| shown.tab.is_none());
    match headings {
        None => everything,
        Some(headings) => {
            for title in headings {
                ui.add_space(6.0);
                ui.label(RichText::new(title).color(LEAF).size(12.0));
            }
            true
        }
    }
}

/// Controls under an id of their own. A group that drew nothing takes no room, where
/// egui would leave the gap between two rows for it.
pub fn group<R>(ui: &mut egui::Ui, id: &str, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let drawn = ui.push_id(id, body);
    if drawn.response.rect.height() <= 0.0 {
        ui.add_space(-ui.spacing().item_spacing.y);
    }
    drawn.inner
}

/// A section under a header that folds it. None while it is folded.
pub fn folding<R>(
    ui: &mut egui::Ui,
    title: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    use egui::collapsing_header::{CollapsingState, paint_default_icon};
    let id = ui.make_persistent_id(("section", title));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (rect, header) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    if header.clicked() {
        state.toggle(ui);
    }
    if header.hovered() {
        ui.painter()
            .rect_filled(rect.expand2(vec2(4.0, 0.0)), CornerRadius::same(4), CONTROL);
    }
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        vec2(10.0, 10.0),
    );
    let openness = state.openness(ui.ctx());
    paint_default_icon(ui, openness, &header.clone().with_new_rect(icon));
    ui.painter().text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.5),
        Color32::WHITE,
    );
    let shown = state.show_body_unindented(ui, |ui| {
        let inner = body(ui);
        ui.add_space(8.0);
        inner
    });
    shown.map(|shown| shown.inner)
}

/// A line that names the controls below it, inside a section.
pub fn heading(ui: &mut egui::Ui, text: &str) {
    if searching() {
        return;
    }
    ui.add_space(7.0);
    ui.label(RichText::new(text).color(LEAF).size(12.0));
}

// ---------------------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------------------

/// A label as its words and its unit: "height (m)" is a height in m.
pub fn unit(label: &str) -> (&str, &str) {
    const UNITS: [&str; 10] = [
        "m", "cm", "°", "kg/m³", "MPa", "per m", "nm", "s", "m/s", "rad",
    ];
    label
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(_, unit)| UNITS.contains(unit))
        .unwrap_or((label, ""))
}

/// The name of a row, in a cell of one width, cut short if it is longer. Hovering gives
/// it in full.
fn name(ui: &mut egui::Ui, label: &str) {
    let height = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        vec2(NAME, height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(NAME);
            ui.set_max_width(NAME);
            ui.add(egui::Label::new(RichText::new(label).color(QUIET)).truncate())
                .on_hover_text(label);
        },
    );
}

/// A row: the name on the left, the control in what is left of the width.
pub fn row<R>(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        name(ui, label);
        control(ui)
    })
    .inner
}

/// How many decimals a value in this range is shown with: about a thousand steps from
/// one end to the other, and none for whole numbers.
fn decimals(span: f64, whole: bool) -> usize {
    if whole || span <= 0.0 {
        return 0;
    }
    (-(span / 1000.0).log10()).floor().clamp(0.0, 4.0) as usize
}

/// A row with a slider and the number it sets, the unit beside the number. The numbers
/// stand in one column down the panel. True when the value was changed.
///
/// A value beyond the range is left alone until it is moved: a preset or a parameter
/// file must not be another plant for having been looked at.
pub fn slider_row<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
) -> bool {
    let (words, unit) = unit(label);
    let span = range.end().to_f64() - range.start().to_f64();
    let decimals = decimals(span, N::INTEGRAL);
    row(ui, words, |ui| {
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width = (ui.available_width() - NUMBER - gap).max(40.0);
        let slider = egui::Slider::new(value, range.clone())
            .clamping(egui::SliderClamping::Edits)
            .show_value(false);
        let mut changed = ui.add(slider).changed();
        let number = egui::DragValue::new(value)
            .range(range)
            .clamp_existing_to_range(false)
            .speed(span / 300.0)
            .fixed_decimals(decimals);
        let number = match unit {
            "" => number,
            "°" => number.suffix("°"),
            unit => number.suffix(format!(" {unit}")),
        };
        ui.spacing_mut().button_padding.x = 4.0;
        let height = ui.spacing().interact_size.y;
        changed |= ui.add_sized([NUMBER, height], number).changed();
        changed
    })
}

/// A row with a list to pick from. True when another option was picked.
pub fn pick_row<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[T],
    name: impl Fn(T) -> &'static str,
) -> bool {
    let mut changed = false;
    row(ui, label, |ui| {
        // A name longer than the box is cut short: a box that grew with it would push the
        // rows below it out of the panel. The list itself shows the names in full.
        egui::ComboBox::from_id_salt(label)
            .width(ui.available_width())
            .truncate()
            .selected_text(name(*value))
            .show_ui(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for option in options {
                    changed |= ui.selectable_value(value, *option, name(*option)).changed();
                }
            });
    });
    changed
}

// ---------------------------------------------------------------------------------------
// Undo
// ---------------------------------------------------------------------------------------

/// The plants the viewer showed, to go back to. A plant is noted once it is let go of:
/// a slider dragged from one end to the other is one step.
#[derive(Default)]
pub struct History {
    settled: Option<(usize, PlantSpec)>,
    past: Vec<(usize, PlantSpec)>,
    future: Vec<(usize, PlantSpec)>,
}

impl History {
    const STEPS: usize = 200;

    /// Call every frame with the plant on show; `held` while a control is being moved.
    pub fn note(&mut self, held: bool, preset: usize, spec: &PlantSpec) {
        match &self.settled {
            None => self.settled = Some((preset, spec.clone())),
            Some((was, settled)) if !held && (*was != preset || settled != spec) => {
                let now = (preset, spec.clone());
                self.past.extend(self.settled.replace(now));
                self.future.clear();
                if self.past.len() > Self::STEPS {
                    self.past.remove(0);
                }
            }
            Some(_) => {}
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The plant before the last change, if there is one.
    pub fn undo(&mut self) -> Option<(usize, PlantSpec)> {
        let back = self.past.pop()?;
        self.future.extend(self.settled.replace(back.clone()));
        Some(back)
    }

    pub fn redo(&mut self) -> Option<(usize, PlantSpec)> {
        let again = self.future.pop()?;
        self.past.extend(self.settled.replace(again.clone()));
        Some(again)
    }
}

// ---------------------------------------------------------------------------------------
// The plant's figures
// ---------------------------------------------------------------------------------------

/// What the picture says of the plant on show: one short piece each, with the rest of
/// it for whoever hovers.
pub struct Figures(Vec<Figure>);

struct Figure {
    text: String,
    more: String,
    /// Something the user did not ask for and should see.
    warns: bool,
}

/// A whole number with its thousands apart: 261,721.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

impl Figures {
    pub fn of(plant: &Plant) -> Figures {
        let mut figures = vec![
            Figure {
                text: format!("{} triangles", thousands(plant.triangle_count())),
                more: format!(
                    "{} vertices, {} materials",
                    thousands(plant.vertex_count()),
                    plant.parts.len()
                ),
                warns: false,
            },
            Figure {
                text: format!(
                    "{:.2} m tall, {:.2} m across",
                    plant.height,
                    plant.radius * 2.0
                ),
                more: String::new(),
                warns: false,
            },
            Figure {
                text: super::weight(plant.mass.total()),
                more: super::weight_summary(&plant.mass, "\n")
                    .split_once('\n')
                    .map_or("estimated weight", |(_, parts)| parts)
                    .to_string(),
                warns: false,
            },
        ];
        if let Some(stems) = super::stem_summary(plant) {
            let (stem, limits) = stems.split_once(", ").unwrap_or((&stems, ""));
            let (limits, thickened) = limits.split_once('\n').unwrap_or((limits, ""));
            figures.push(Figure {
                text: stem.to_string(),
                more: limits.to_string(),
                warns: false,
            });
            if !thickened.is_empty() {
                figures.push(Figure {
                    text: thickened.to_string(),
                    more: "The trunk the settings ask for would buckle or break.".to_string(),
                    warns: true,
                });
            }
        }
        Figures(figures)
    }
}

// ---------------------------------------------------------------------------------------
// The bar, the rail and the picture
// ---------------------------------------------------------------------------------------

/// The frame of the bar across the top and of the settings.
pub fn ground(inner: Margin) -> egui::Frame {
    egui::Frame::new().fill(GROUND).inner_margin(inner)
}

pub fn rail_ground() -> egui::Frame {
    egui::Frame::new().fill(RAIL_GROUND)
}

/// One of several options in a row of them: the chosen one is green.
fn option(ui: &mut egui::Ui, chosen: bool, text: &str) -> egui::Response {
    let colour = if chosen { LEAF } else { QUIET };
    let fill = if chosen {
        CONTROL
    } else {
        Color32::TRANSPARENT
    };
    ui.add(egui::Button::new(RichText::new(text).color(colour)).fill(fill))
}

/// The bar across the top: which plant, its seed, its age, undo, and the light.
pub fn bar(ui: &mut egui::Ui, viewer: &mut Viewer, scene: &mut Scene) {
    ui.horizontal_centered(|ui| {
        ui.label(RichText::new("Verdant").strong().size(15.0).color(LEAF))
            .on_hover_text("Drag to orbit, right-drag to pan, scroll to zoom.");
        ui.add_space(4.0);
        plant_picker(ui, viewer);
        if ui
            .add(
                egui::DragValue::new(&mut viewer.spec.seed)
                    .prefix("seed ")
                    .speed(0.2),
            )
            .on_hover_text("Another seed is another plant of the same kind.")
            .changed()
        {
            viewer.dirty = true;
        }
        if ui
            .button("Random")
            .on_hover_text("A seed drawn at random")
            .clicked()
        {
            viewer.spec.seed = viewer
                .spec
                .seed
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223)
                % 100_000;
            viewer.dirty = true;
        }
        if ui
            .button("Reset")
            .on_hover_text("The preset as it comes")
            .clicked()
        {
            viewer.set(viewer.spec.kind(), viewer.preset);
        }
        if let Some(growth) = viewer
            .spec
            .params
            .growth_mut()
            .filter(|growth| !growth.ranges.is_empty())
        {
            ui.separator();
            ui.label(RichText::new("age").color(QUIET));
            ui.spacing_mut().slider_width = 150.0;
            if ui
                .add(super::slider(&mut growth.age, 0.0..=1.0).fixed_decimals(2))
                .changed()
            {
                viewer.dirty = true;
            }
            ui.label(verdant_plants::plant::age::stage(growth.age))
                .on_hover_text(format!(
                    "The settings describe the plant at {:.2}; the slider shows it younger or older.",
                    growth.mature
                ));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for light in Scene::ALL.into_iter().rev() {
                if option(ui, *scene == light, light.label()).clicked() {
                    *scene = light;
                }
            }
            ui.separator();
            // Cmd on a Mac, Ctrl elsewhere.
            let ctx = ui.ctx().clone();
            let keys = |modifiers| {
                let shortcut = egui::KeyboardShortcut::new(modifiers, egui::Key::Z);
                ctx.format_shortcut(&shortcut)
            };
            let redo = ui
                .add_enabled(viewer.history.can_redo(), egui::Button::new("Redo"))
                .on_hover_text(keys(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT));
            let undo = ui
                .add_enabled(viewer.history.can_undo(), egui::Button::new("Undo"))
                .on_hover_text(keys(egui::Modifiers::COMMAND));
            // Not while a number or a name is typed: there the keys undo the typing.
            let typing = ui.ctx().text_edit_focused();
            let (z, shift) = ui.input(|input| {
                let z = input.modifiers.command && input.key_pressed(egui::Key::Z);
                (z && !typing, input.modifiers.shift)
            });
            let step = if undo.clicked() || (z && !shift) {
                viewer.history.undo()
            } else if redo.clicked() || (z && shift) {
                viewer.history.redo()
            } else {
                None
            };
            if let Some((preset, spec)) = step {
                viewer.reframe |= spec.kind() != viewer.spec.kind() || preset != viewer.preset;
                (viewer.preset, viewer.spec) = (preset, spec);
                viewer.dirty = true;
            }
        });
    });
}

/// The button that names the plant on show and opens the list of all of them, which a
/// few letters narrow down.
fn plant_picker(ui: &mut egui::Ui, viewer: &mut Viewer) {
    let kind = viewer.spec.kind();
    let presets = kind.presets();
    let chosen = viewer.preset % presets.len();
    let button = ui
        .button(format!("{}  ›  {}  ⏷", kind.label(), presets[chosen]))
        .on_hover_text("Pick another plant");
    if button.clicked() {
        viewer.picking.clear();
    }
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(260.0)
        .show(|ui| {
            let find = ui.add(
                egui::TextEdit::singleline(&mut viewer.picking)
                    .hint_text("Find a plant")
                    .desired_width(f32::INFINITY),
            );
            if button.clicked() {
                find.request_focus();
            }
            let wanted = viewer.picking.trim().to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(460.0)
                .show(ui, |ui| {
                    ui.set_min_width(240.0);
                    for kind in PlantKind::ALL {
                        let found: Vec<(usize, &str)> = kind
                            .presets()
                            .iter()
                            .copied()
                            .enumerate()
                            .filter(|(_, name)| {
                                name.to_lowercase().contains(&wanted)
                                    || kind.label().to_lowercase().contains(&wanted)
                            })
                            .collect();
                        if found.is_empty() {
                            continue;
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new(kind.label()).color(LEAF).size(12.0));
                        for (index, name) in found {
                            let on_show = kind == viewer.spec.kind() && index == chosen;
                            if ui.selectable_label(on_show, name).clicked() {
                                viewer.set(kind, index);
                                ui.close();
                            }
                        }
                    }
                });
        });
}

/// The rail of tabs. Only tabs that have something for this plant are offered.
pub fn rail(ui: &mut egui::Ui, viewer: &mut Viewer) {
    let offered = |tab: Tab| viewer.tabs & tab.bit() != 0;
    if !offered(viewer.tab) {
        viewer.tab = Tab::ALL
            .into_iter()
            .find(|tab| offered(*tab))
            .unwrap_or_default();
    }
    let searching = !viewer.find.trim().is_empty();
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(6.0);
    for tab in Tab::ALL.into_iter().filter(|tab| offered(*tab)) {
        let (rect, response) = ui.allocate_exact_size(vec2(RAIL, 34.0), Sense::click());
        let chosen = tab == viewer.tab && !searching;
        let painter = ui.painter();
        if chosen || response.hovered() {
            let fill = if chosen { GROUND } else { CONTROL };
            painter.rect_filled(rect, CornerRadius::ZERO, fill);
        }
        if chosen {
            let mark = egui::Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
            painter.rect_filled(mark, CornerRadius::ZERO, LEAF);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            tab.label(),
            egui::FontId::proportional(12.5),
            if chosen { LEAF } else { QUIET },
        );
        if response.on_hover_text(tab.about()).clicked() {
            viewer.tab = tab;
            viewer.find.clear();
        }
    }
}

/// The button of what the tab is for: one to a tab, in the green of what is chosen.
pub fn primary(ui: &mut egui::Ui, label: &str) -> bool {
    let text = RichText::new(label).color(Color32::from_rgb(0x10, 0x1a, 0x0e));
    let button = egui::Button::new(text).fill(LEAF).stroke(Stroke::NONE);
    ui.add_sized([ui.available_width(), 26.0], button).clicked()
}

/// The field that searches the settings of every tab.
pub fn search(ui: &mut egui::Ui, find: &mut String) {
    ui.horizontal(|ui| {
        let clear = !find.is_empty();
        let room = if clear { 30.0 } else { 0.0 };
        ui.add(
            egui::TextEdit::singleline(find)
                .hint_text("Find a setting")
                .desired_width(ui.available_width() - room),
        );
        if clear && ui.button("×").on_hover_text("Show the tab again").clicked() {
            find.clear();
        }
    });
}

/// A piece of text on the picture, on a ground of its own so it reads over any plant.
fn chip(ui: &mut egui::Ui, text: RichText) -> egui::Response {
    outlined_chip(ui, text, Stroke::NONE)
}

/// A chip with a line around it: the one of several that is chosen.
fn outlined_chip(ui: &mut egui::Ui, text: RichText, outline: Stroke) -> egui::Response {
    egui::Frame::new()
        .stroke(outline)
        .fill(Color32::from_rgba_unmultiplied(0x12, 0x14, 0x13, 0xd2))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| ui.add(egui::Label::new(text).selectable(false)))
        .response
}

/// What stands on the picture: the plant's figures at the bottom left, the level of
/// detail on show at the bottom right, and the last message between them.
pub fn picture(ctx: &egui::Context, viewer: &mut Viewer) {
    const EDGE: f32 = 12.0;
    if let Some(Figures(figures)) = &viewer.figures {
        egui::Area::new(egui::Id::new("figures"))
            .anchor(Align2::LEFT_BOTTOM, vec2(viewer.panel_width + EDGE, -EDGE))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for figure in figures {
                        let colour = if figure.warns { AMBER } else { TEXT };
                        let response = chip(ui, RichText::new(&figure.text).color(colour));
                        if !figure.more.is_empty() {
                            response.on_hover_text(&figure.more);
                        }
                    }
                });
            });
    }
    if viewer.lods > 1 {
        egui::Area::new(egui::Id::new("levels"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-EDGE, -EDGE))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    chip(ui, RichText::new("level").color(QUIET))
                        .on_hover_text("The level of detail on show");
                    for level in 0..viewer.lods {
                        let chosen = level == viewer.lod;
                        let colour = if chosen { LEAF } else { TEXT };
                        let text = RichText::new(level.to_string()).color(colour);
                        let outline = if chosen {
                            Stroke::new(1.0, LEAF)
                        } else {
                            Stroke::NONE
                        };
                        let response = outlined_chip(ui, text, outline)
                            .interact(Sense::click())
                            .on_hover_text(match level {
                                0 => "The whole plant",
                                _ => "The plant with less, for farther away",
                            });
                        if response.clicked() && !chosen {
                            viewer.lod = level;
                            viewer.dirty = true;
                        }
                    }
                });
            });
    }
    if !viewer.message.is_empty() {
        let dismissed = egui::Area::new(egui::Id::new("message"))
            .anchor(
                Align2::CENTER_TOP,
                vec2(viewer.panel_width * 0.5, BAR + EDGE),
            )
            .show(ctx, |ui| {
                chip(ui, RichText::new(&viewer.message))
                    .interact(Sense::click())
                    .on_hover_text("Click to put away")
                    .clicked()
            })
            .inner;
        if dismissed {
            viewer.message.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_told_from_the_words() {
        assert_eq!(unit("height (m)"), ("height", "m"));
        assert_eq!(unit("branch angle (°)"), ("branch angle", "°"));
        assert_eq!(unit("density (kg/m³)"), ("density", "kg/m³"));
        // Words in brackets that are no unit stay part of the name.
        assert_eq!(unit("show wind weights (bend, sway, flutter as RGB)").1, "");
        assert_eq!(unit("gnarl"), ("gnarl", ""));
    }

    #[test]
    fn thousands_stand_apart() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(261_721), "261,721");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_section_is_drawn_on_its_tab_or_when_found() {
        // Nothing narrowed: the tests and `describe` see every section.
        assert!(matches!(enter("Leaves"), Section::Open));
        leave();
        assert!(matches!(enter("Age"), Section::Open));
        leave();
        show_only(Tab::Shape, "");
        assert!(matches!(enter("Leaves"), Section::Hidden));
        assert!(matches!(enter("Wood"), Section::Open));
        // A section inside another is drawn with it, whatever its title.
        assert!(matches!(enter("Leaves"), Section::Open));
        leave();
        leave();
        // A section nobody listed is part of the shape.
        assert!(matches!(enter("Roots"), Section::Open));
        leave();
        // The bar has the age.
        assert!(matches!(enter("Age"), Section::Hidden));
        let (seen, _) = show_all();
        assert_eq!(seen, Tab::Shape.bit() | Tab::Foliage.bit());
        show_only(Tab::Shape, " Leaf ");
        assert!(matches!(enter("Leaves"), Section::Found));
        leave();
        show_all();
    }

    #[test]
    fn a_change_is_one_step_once_it_is_let_go() {
        let plant = |seed| PlantSpec {
            seed,
            detail: 1.0,
            params: PlantKind::Grass.preset(0),
        };
        let mut history = History::default();
        history.note(false, 0, &plant(1));
        assert!(!history.can_undo());
        // A drag passes through many values and is one step.
        history.note(true, 0, &plant(2));
        history.note(true, 0, &plant(3));
        assert!(!history.can_undo());
        history.note(false, 0, &plant(3));
        history.note(false, 0, &plant(3));
        assert!(history.can_undo() && !history.can_redo());
        assert_eq!(history.undo().map(|(_, spec)| spec.seed), Some(1));
        assert!(history.undo().is_none());
        assert_eq!(history.redo().map(|(_, spec)| spec.seed), Some(3));
        // What undo put back is not a new step.
        history.note(false, 0, &plant(3));
        assert!(!history.can_redo() && history.can_undo());
    }
}
