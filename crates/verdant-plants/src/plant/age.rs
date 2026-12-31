//! Age: one plant from a sapling to an old tree.
//!
//! A plant's parameters describe it at one age, `mature`. Its [`Growth`] holds, for
//! every parameter that changes with age, its value for a sapling and for an old plant;
//! [`PlantParams::aged`] moves each one along that range to the plant's `age` before it
//! is grown. The grower does the rest: a sapling's slender trunk bends further under
//! its load and in the wind, its few branches shade one another less, and an old tree
//! sheds the branches its own crown shades. So a young tree comes out with a shape of
//! its own, not as a scaled-down old one.
//!
//! The ranges are data, stored with each preset and written into parameter files, so
//! every species can grow its own way and a file can be edited to change it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::woody::{HANDED_OVER, SHORTEST_SHOOT};
use super::{ConiferHabit, ConiferParams, PalmParams, PlantKind, PlantParams, WoodyParams};

/// How a plant changes with age.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    /// How old the plant is: 0 a sapling, 1 a very old plant. At `mature` it is the plant
    /// its other parameters describe.
    pub age: f32,
    /// The age the plant's other parameters describe, between 0 and 1.
    pub mature: f32,
    /// The parameters that change with age, each with its value for a sapling and for
    /// an old plant. Between those and the plant's own value at `mature` it changes
    /// evenly with age.
    pub ranges: Vec<AgeRange>,
}

impl Default for Growth {
    fn default() -> Self {
        Self {
            age: MATURE,
            mature: MATURE,
            ranges: Vec::new(),
        }
    }
}

/// One parameter that changes with age.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgeRange {
    /// Where the number is in the plant's parameters, as `describe` writes it after
    /// the kind: `height`, `wood.bark_base`, `leaf_color[1]`. A whole number (a
    /// count) is rounded; a tree's or bush's `levels` keeps its fraction as `shoots`.
    pub path: String,
    /// Its value for a sapling (age 0).
    pub sapling: f32,
    /// Its value for an old plant (age 1).
    pub old: f32,
    /// How it moves from the sapling's value to the plant's own: 1 evenly with age,
    /// more stays near the sapling's value longer (a trunk thickens mostly after it
    /// has grown tall).
    pub curve: f32,
    /// How it moves from the plant's own value to the old one: 1 evenly with age;
    /// more (as a power) stays near its own value longer and changes most at the very
    /// end (dead limbs come with great age); less goes on at about the pace it had and
    /// slows down until it hardly changes (a tree grows taller ever more slowly).
    pub late: f32,
    /// Its value for a young plant (age `YOUNG` of a plant mature at `MATURE`), for a
    /// number that does not lie between the sapling's and the plant's own on the way:
    /// a beech bears its largest leaves as a young tree. Without it the value moves
    /// straight from the one to the other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub young: Option<f32>,
}

impl Default for AgeRange {
    fn default() -> Self {
        Self {
            path: String::new(),
            sapling: 0.0,
            old: 0.0,
            curve: 1.0,
            late: 1.0,
            young: None,
        }
    }
}

/// The age the presets describe: a tree is mature at about seven tenths of its life,
/// and grows on, ever more slowly, until it dies.
pub const MATURE: f32 = 0.7;

/// The age an [`AgeRange`]'s `young` value is reached at, for a plant mature at
/// `MATURE`: a tree with a crown of its own, well short of its full size.
pub const YOUNG: f32 = 0.3;

/// How a tree's height and crown grow on past maturity: at first at about the pace
/// they grew up at, then more and more slowly (see [`AgeRange::late`]).
const SLOWING: f32 = 0.5;
/// The crown's shape slows down more evenly than the height: its new order of
/// branches lengthens through the tree's old age.
const CROWN_SLOWING: f32 = 0.7;

/// The share of their full length that a new order of branches has when it comes
/// out: the shortest shoot the grower draws.
const FIRST_SHOOT: f32 = 0.1;

/// How far back a tree looks for a limb it has lost, and how far ahead for the order of
/// branches that will make up for it: about as long as an order takes to come out (see
/// [`Growth::fuller`]).
const LIMB_LOST: f32 = 0.05;

/// How much earlier or later than `mature` one seed's plant matures, at most.
const MATURITY_SPREAD: f32 = 0.04;
/// How far from `mature` the age must be before that spread has its full effect. At
/// `mature` itself the plant is the one its parameters describe, whatever the seed.
const SPREAD_FADE: f32 = 0.1;
/// Seeds the spread, so that it draws nothing from the plant's own generators.
const MATURITY_SEED: u64 = 0x4d41_5455_5245;

/// The curve of what a plant bears: a young one bears nothing for years, then
/// starts slowly.
const JUVENILE: f32 = 3.0;

/// Names for stretches of the age slider, for the panel.
pub fn stage(age: f32) -> &'static str {
    match age {
        a if a < 0.1 => "sapling",
        a if a < 0.45 => "young",
        a if a < 0.8 => "mature",
        a if a < 0.92 => "old",
        _ => "very old",
    }
}

impl Growth {
    /// Whether the plant is the one its parameters describe: no range, or at the age
    /// they describe.
    pub fn is_as_described(&self) -> bool {
        self.ranges.is_empty() || self.age == self.mature
    }

    /// The age at which the plant grown from `seed` is the plant its parameters
    /// describe: `mature`, a little earlier or later for each seed. The difference
    /// grows in over the first `SPREAD_FADE` away from `mature`, so the slider runs
    /// on without a step and the plant at `mature` is the one described.
    pub fn mature_for(&self, seed: u32) -> f32 {
        let away = ((self.age - self.mature).abs() / SPREAD_FADE).min(1.0);
        let spread = crate::rng::Rng::new(u64::from(seed) ^ MATURITY_SEED).signed();
        (self.mature + spread * MATURITY_SPREAD * away).clamp(0.05, 0.95)
    }

    /// The value of a parameter whose own value (at `mature`) is `own`, at this age.
    pub fn value(&self, range: &AgeRange, own: f32) -> f32 {
        self.value_for(range, own, self.mature)
    }

    /// [`Growth::value`] for a plant that is the one described at `mature`.
    fn value_for(&self, range: &AgeRange, own: f32, mature: f32) -> f32 {
        let age = self.age.clamp(0.0, 1.0);
        let mature = mature.clamp(0.01, 0.99);
        if age <= mature {
            let curve = range.curve.max(0.1);
            match range.young {
                None => lerp(range.sapling, own, (age / mature).powf(curve)),
                Some(young) => {
                    let turn = mature * YOUNG / MATURE;
                    if age <= turn {
                        lerp(range.sapling, young, (age / turn).powf(curve))
                    } else {
                        lerp(young, own, (age - turn) / (mature - turn))
                    }
                }
            }
        } else {
            let t = ((age - mature) / (1.0 - mature)).clamp(0.0, 1.0);
            let late = range.late.max(0.1);
            let t = if late >= 1.0 {
                t.powf(late)
            } else {
                // Slowing down: as fast as `1 / late` times the even pace at first,
                // not at all at the end.
                1.0 - (1.0 - t).powf(1.0 / late)
            };
            lerp(own, range.old, t)
        }
    }

    /// An error naming the first range that does not point at a number of `params`
    /// (the kind's own object, as a parameter file holds it).
    pub fn check(&self, params: &Value) -> Result<(), String> {
        for range in &self.ranges {
            let name = &range.path;
            if name.starts_with("growth") {
                return Err(format!("growth range '{name}': age cannot change growth"));
            }
            match path(params, name) {
                Some(Value::Number(_)) => {}
                Some(_) => return Err(format!("growth range '{name}' is not a number")),
                None => {
                    return Err(format!(
                        "growth range '{name}': the plant has no such parameter"
                    ));
                }
            }
            if !range.sapling.is_finite()
                || !range.old.is_finite()
                || !range.curve.is_finite()
                || !range.late.is_finite()
                || range.young.is_some_and(|young| !young.is_finite())
            {
                return Err(format!("growth range '{name}' is not a finite number"));
            }
        }
        Ok(())
    }

    /// The same growth, this much older.
    fn at(&self, later: f32) -> Self {
        Self {
            age: self.age + later,
            ..self.clone()
        }
    }

    /// How much more a tree of `now` limbs branches until its new order is out, when it
    /// had `then` limbs a little earlier and the shoots of the order are at `shoots` of
    /// their length. The branches of every order are counted from the limbs, so a tree
    /// with one limb fewer has a third to a half fewer twigs, and the new order has yet
    /// to make up for them.
    fn fuller(then: f32, now: f32, shoots: f32) -> f32 {
        let to_come = (HANDED_OVER - shoots) / (HANDED_OVER - SHORTEST_SHOOT);
        1.0 + ((then / now.max(1.0)).max(1.0) - 1.0) * to_come.clamp(0.0, 1.0).powi(2)
    }

    /// Moves every number of `params` that has a range to its value at this age, for
    /// the plant grown from `seed`.
    fn apply(&self, params: &mut Value, seed: u32) {
        let mature = self.mature_for(seed);
        let mut levels = None;
        let mut limbs = None;
        for range in &self.ranges {
            let Some(here) = path_mut(params, &range.path) else {
                continue;
            };
            let Some(own) = here.as_f64() else {
                continue;
            };
            let value = self.value_for(range, own as f32, mature);
            if range.path == "branches" {
                let before = self.at(-LIMB_LOST).value_for(range, own as f32, mature);
                limbs = Some((before.round(), value.round()));
            }
            if range.path == "levels" && params.get("shoots").is_some() {
                let soon = self.at(LIMB_LOST).value_for(range, own as f32, mature);
                levels = Some((value, soon));
                continue;
            }
            let here = path_mut(params, &range.path).expect("found above");
            *here = if here.is_u64() {
                Value::from(value.round().max(0.0) as u64)
            } else if here.is_i64() {
                Value::from(value.round() as i64)
            } else {
                Value::from(value)
            };
        }
        // A tree between two orders of branches: the last order is there, its shoots
        // still short. An order comes out once its shoots are as long as the shortest
        // the grower draws, not as a crowd of stubs the moment it begins.
        if let Some((levels, soon)) = levels {
            let orders = |levels: f32| (levels.max(1.0) - FIRST_SHOOT).ceil().max(1.0);
            let whole = orders(levels);
            let grown = (levels.max(1.0) - (whole - 1.0)).clamp(0.0, 1.0);
            params["levels"] = Value::from(whole as u64);
            let shoots = params["shoots"].as_f64().unwrap_or(1.0) as f32 * grown;
            params["shoots"] = Value::from(shoots);
            if let (Some((then, now)), Some(ramify)) = (limbs, params["ramify"].as_f64()) {
                let out = if orders(soon) > whole { 0.0 } else { shoots };
                params["ramify"] = Value::from(ramify as f32 * Self::fuller(then, now, out));
            }
        }
        params["growth"]["mature"] = Value::from(self.age);
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// The value at a path as `describe` writes it, `wood.density` or `rules[0].length`.
pub fn path<'a>(file: &'a Value, path: &str) -> Option<&'a Value> {
    let mut here = file;
    for step in path.split('.') {
        let mut parts = step.split('[');
        here = here.get(parts.next()?)?;
        for index in parts {
            here = here.get(index.strip_suffix(']')?.parse::<usize>().ok()?)?;
        }
    }
    Some(here)
}

/// [`path`], to change the value.
pub fn path_mut<'a>(file: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut here = file;
    for step in path.split('.') {
        let mut parts = step.split('[');
        here = here.get_mut(parts.next()?)?;
        for index in parts {
            here = here.get_mut(index.strip_suffix(']')?.parse::<usize>().ok()?)?;
        }
    }
    Some(here)
}

impl PlantParams {
    /// How the plant changes with age; trees, bushes, conifers and palms only.
    pub fn growth(&self) -> Option<&Growth> {
        match self {
            PlantParams::Bush(p) | PlantParams::Tree(p) => Some(&p.growth),
            PlantParams::Conifer(p) => Some(&p.growth),
            PlantParams::Palm(p) => Some(&p.growth),
            _ => None,
        }
    }

    pub fn growth_mut(&mut self) -> Option<&mut Growth> {
        match self {
            PlantParams::Bush(p) | PlantParams::Tree(p) => Some(&mut p.growth),
            PlantParams::Conifer(p) => Some(&mut p.growth),
            PlantParams::Palm(p) => Some(&mut p.growth),
            _ => None,
        }
    }

    /// The plant grown from `seed` at the age its [`Growth`] gives, which is then the
    /// age its parameters describe (so aging it again changes nothing). A plant at the
    /// age its parameters describe is returned as it is.
    pub fn aged(&self, seed: u32) -> std::borrow::Cow<'_, PlantParams> {
        let growth = match self.growth() {
            Some(growth) if !growth.is_as_described() => growth,
            _ => return std::borrow::Cow::Borrowed(self),
        };
        let mut file = serde_json::to_value(self).expect("parameters are plain data");
        let Some(own) = file.as_object_mut().and_then(|o| o.values_mut().next()) else {
            return std::borrow::Cow::Borrowed(self);
        };
        growth.apply(own, seed);
        match serde_json::from_value(file) {
            Ok(aged) => std::borrow::Cow::Owned(aged),
            // A range that gives a value its field cannot hold (a negative count): the
            // plant as described.
            Err(_) => std::borrow::Cow::Borrowed(self),
        }
    }

    /// An error naming the first growth range that points at nothing.
    pub fn check_growth(&self) -> Result<(), String> {
        let Some(growth) = self.growth() else {
            return Ok(());
        };
        let file = serde_json::to_value(self).expect("parameters are plain data");
        match file.as_object().and_then(|o| o.values().next()) {
            Some(own) => growth.check(own),
            None => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------------------
// The presets' ranges
// ---------------------------------------------------------------------------------------

/// Gives preset `index` of `kind` its ranges. Each kind has a way of growing up, worked
/// out from the preset's own values; some species then differ from it.
pub(super) fn give_presets_growth(kind: PlantKind, index: usize, params: &mut PlantParams) {
    let name = kind.presets()[index % kind.presets().len()];
    let ranges = match params {
        PlantParams::Tree(p) => tree(p, name),
        PlantParams::Bush(p) => bush(p, name),
        PlantParams::Conifer(p) => conifer(p, name),
        PlantParams::Palm(p) => palm(p, name),
        _ => return,
    };
    if let Some(growth) = params.growth_mut() {
        growth.ranges = ranges;
    }
}

fn range(path: &str, sapling: f32, old: f32) -> AgeRange {
    AgeRange {
        path: path.into(),
        sapling,
        old,
        curve: 1.0,
        late: 1.0,
        young: None,
    }
}

/// [`range`] that passes through `young` on its way from the sapling's value to the
/// plant's own.
fn through(range: AgeRange, young: f32) -> AgeRange {
    AgeRange {
        young: Some(young),
        ..range
    }
}

/// [`range`] that stays near the sapling's value for longer.
fn curved(path: &str, sapling: f32, old: f32, curve: f32) -> AgeRange {
    AgeRange {
        curve,
        ..range(path, sapling, old)
    }
}

/// [`range`] that keeps near the plant's own value for longer (`late` above 1) or
/// changes early and then little (below 1).
fn late(range: AgeRange, late: f32) -> AgeRange {
    AgeRange { late, ..range }
}

/// Puts `with` in place of the range of the same path, or adds it.
fn set(ranges: &mut Vec<AgeRange>, with: AgeRange) {
    match ranges.iter_mut().find(|r| r.path == with.path) {
        Some(r) => *r = with,
        None => ranges.push(with),
    }
}

/// The largest leaf card a sapling tree grows, in metres. The terminal card of a twig
/// hangs from the twig's pointed end by the middle of its foot, and the wind moves that
/// middle off the point by about the square of the card's width: the horse chestnut's
/// 0.24 m sapling card left its twig at age 0, wind 2.5. The older presets' sapling
/// cards are at most 0.156 m (the Lantern tree), so this changes none of them.
const SAPLING_CARD: f32 = 0.16;

/// The organs a tree or bush carries, scaled to a young plant: what a sapling grows
/// is `young` of their size, a twig end no longer than a fifth of the sapling (a lantern a third of a metre long on a sapling half a
/// metre tall read as a lamp with a twig on it). Twig ends that are the twig itself
/// (clubs, curls) are there from the first year; what is borne (orbs, bulbs, pods,
/// caps, bells, blossoms) and strings of beads come with age, as fruits do. An organ
/// that is off gets no ranges.
fn organs(p: &WoodyParams, young: f32, sapling_height: f32) -> Vec<AgeRange> {
    use super::organs::OrganKind;
    let o = &p.organs;
    let mut ranges = Vec::new();
    if o.tip.kind != OrganKind::None {
        // Like a leaf, no longer than a fifth of the sapling.
        let size = (o.tip.size * young).min(sapling_height * 0.2);
        ranges.push(range("organs.tip.size", size, o.tip.size));
        ranges.push(range("organs.tip.hang", o.tip.hang * young, o.tip.hang));
        if !matches!(o.tip.kind, OrganKind::Club | OrganKind::Curl) {
            ranges.push(curved("organs.tip.share", 0.0, o.tip.share, JUVENILE));
        }
    }
    if o.beard.density > 0.0 {
        ranges.push(curved("organs.beard.density", 0.0, o.beard.density, 2.0));
        ranges.push(range(
            "organs.beard.length",
            o.beard.length * young,
            o.beard.length,
        ));
        ranges.push(range(
            "organs.beard.bead_size",
            o.beard.bead_size * 0.5,
            o.beard.bead_size,
        ));
    }
    if o.thorns.density > 0.0 {
        let small = young.max(0.4);
        ranges.push(range(
            "organs.thorns.length",
            o.thorns.length * small,
            o.thorns.length,
        ));
        ranges.push(range(
            "organs.thorns.width",
            o.thorns.width * small,
            o.thorns.width,
        ));
    }
    if o.fringe.density > 0.0 {
        // Bristles: on the Finger tree's sapling half-length ones stood out like a
        // bottle brush.
        ranges.push(range(
            "organs.fringe.length",
            o.fringe.length * young,
            o.fringe.length,
        ));
        ranges.push(range(
            "organs.fringe.width",
            o.fringe.width * young.max(0.5),
            o.fringe.width,
        ));
    }
    ranges
}

/// A tree. A sapling is a slender whip, about sixty times as tall as it is thick,
/// leafy almost to the ground, with one order of short side shoots steeply up and a
/// conical outline; it bears nothing. An old tree is taller and much thicker, has
/// shed its lower limbs and lost some to storms, spreads wider and more crookedly,
/// and is covered in thick bark. A very old one (age 1) has stopped growing taller
/// but not thicker: its trunk and limbs are massive for their length, some limbs
/// have died and stand grey and bare, and some leaves wither on the twig.
fn tree(p: &WoodyParams, name: &str) -> Vec<AgeRange> {
    let h = p.height;
    let mut ranges = vec![
        // A tree never stops growing, but past maturity ever more slowly: it goes on
        // at about the pace it grew up at, and adds little in its last years.
        late(range("height", h * 0.12, h * 1.15), SLOWING),
        // Elastic similarity: a trunk's radius goes as its height to the power 3/2,
        // which with height growing evenly with age is about a square. Past that it
        // keeps thickening, a ring a year, long after it has stopped growing up.
        curved("trunk_radius", h * 0.12 / 120.0, p.trunk_radius * 2.4, 2.0),
        // An old tree has one more order of branches and more side branches on
        // every limb: its crown is many more twigs, not the same twigs with bigger
        // leaves. The limbs off the trunk stay where they are.
        // The crown fills out as the height does: on at its pace, then slowly.
        late(range("levels", 1.35, p.levels as f32 + 1.0), CROWN_SLOWING),
        late(range("ramify", p.ramify, p.ramify * 1.35), CROWN_SLOWING),
        late(
            range(
                "branch_length",
                p.branch_length * 0.9,
                (p.branch_length * 1.15).min(0.9),
            ),
            CROWN_SLOWING,
        ),
        late(
            range(
                "branch_start",
                (p.branch_start * 0.3).max(0.05),
                (p.branch_start + 0.12).min(0.7),
            ),
            CROWN_SLOWING,
        ),
        late(
            range(
                "branch_angle",
                p.branch_angle * 0.75,
                (p.branch_angle * 1.12).min(85.0),
            ),
            CROWN_SLOWING,
        ),
        late(
            range("crown_taper", p.crown_taper.max(0.85), p.crown_taper * 0.5),
            CROWN_SLOWING,
        ),
        late(
            range(
                "upward",
                (p.upward + 0.25).min(1.0),
                (p.upward - 0.15).max(-1.0),
            ),
            CROWN_SLOWING,
        ),
        range("gnarl", p.gnarl * 0.4, (p.gnarl * 1.8).min(1.5)),
        range("shed", p.shed * 0.5, (p.shed * 1.6).min(0.5)),
        late(range("broken", 0.0, p.broken.max(0.1)), 1.5),
        // Death comes with great age: hardly any before it, and then fast.
        late(range("dead", 0.0, p.dead.max(0.25)), 2.5),
        late(range("withered", 0.0, p.withered.max(0.25)), 3.0),
        // A sapling's leaves are smaller, and never longer than a fifth of it: the
        // Glassleaf's metre-long leaves hid a sapling under a heap of three. Nor is a
        // card larger than `SAPLING_CARD`.
        range(
            "leaf_size",
            (p.leaf_size * 0.3).min(h * 0.12 * 0.2).min(SAPLING_CARD),
            p.leaf_size,
        ),
        range("leaf_density", p.leaf_density * 0.8, p.leaf_density * 1.1),
        range(
            "wood.bark_base",
            p.wood.bark_base * 0.12,
            p.wood.bark_base * 2.2,
        ),
        range(
            "wood.flexibility",
            p.wood.flexibility * 1.4,
            p.wood.flexibility * 0.9,
        ),
    ];
    if p.flowers {
        ranges.push(curved("flower_density", 0.0, p.flower_density, JUVENILE));
    }
    if p.fruits {
        ranges.push(curved(
            "fruit_density",
            0.0,
            p.fruit_density * 1.1,
            JUVENILE,
        ));
    }
    ranges.extend(organs(p, 0.3, h * 0.12));
    match name {
        // A young oak is a leafy cone nearly as broad as it is tall, with a straight
        // leader and slender side shoots from near the ground. The limbs catch the
        // leader up and make the dome. An old tree grows wider than it is tall on a
        // massive, short trunk, and dead wood stands in its head.
        "Oak" => {
            for r in [
                through(late(range("height", h * 0.19, h * 1.32), 0.55), h * 0.52),
                // In the open 59 cm through at 75 years, 118 at 180 and 158 at 290.
                curved("trunk_radius", h * 0.19 / 105.0, p.trunk_radius * 2.4, 2.2),
                through(
                    late(range("limbs", 1.0, p.limbs * 1.1), CROWN_SLOWING),
                    1.15,
                ),
                // One less on every branch of three orders is a third of the crown, so the
                // number stays.
                range("branches", p.branches as f32, p.branches as f32),
                late(range("branch_start", 0.05, 0.27), CROWN_SLOWING),
                late(range("branch_angle", 66.0, 72.0), CROWN_SLOWING),
                late(range("upward", 0.35, 0.15), CROWN_SLOWING),
                late(range("branch_length", 0.66, 0.74), CROWN_SLOWING),
                late(range("crown_taper", 1.0, 0.0), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.5, 1.15),
                // Four orders already: an old crown has more twigs, not a fifth.
                late(range("levels", 1.8, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 0.9), CROWN_SLOWING),
                // A crown whose fourth order is still short casts little shade, and would
                // keep every twig.
                through(range("shed", p.shed * 0.4, p.shed), p.shed * 1.5),
                range("leaf_size", p.leaf_size * 0.85, p.leaf_size * 1.15),
                range("leaf_density", p.leaf_density * 2.0, p.leaf_density * 0.8),
                // Dead wood stood in 53 of 55 crowns of 150 to 330 years.
                late(range("dead", 0.0, p.dead.max(0.08)), 2.0),
                late(range("broken", 0.0, p.broken.max(0.05)), 2.0),
                late(range("withered", 0.0, p.withered.max(0.14)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // Birch: a pioneer that grows fast and dies young. A tree of ten years is a narrow
        // cone nine metres tall with all its orders of branches, one of three years a rod
        // with twigs on it. The crown broadens and its shoots hang longer with age.
        "Birch" => {
            for r in [
                through(late(range("height", h * 0.13, h * 1.45), SLOWING), h * 0.62),
                // Under 0.4 m through as a rule, half a metre at 40 to 60 years.
                curved("trunk_radius", h * 0.13 / 170.0, p.trunk_radius * 1.4, 1.4),
                through(
                    late(
                        range("branches", 12.0, p.branches as f32 + 4.0),
                        CROWN_SLOWING,
                    ),
                    20.0,
                ),
                late(range("branch_start", 0.08, 0.24), CROWN_SLOWING),
                late(range("branch_angle", 44.0, 56.0), CROWN_SLOWING),
                late(range("branch_length", 0.36, 0.52), CROWN_SLOWING),
                late(range("crown_taper", 0.8, 0.2), CROWN_SLOWING),
                // The shoots of a young tree stand up.
                through(late(range("hang", 0.0, 1.2), CROWN_SLOWING), 0.4),
                late(range("levels", 1.6, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", 0.4, p.ramify), CROWN_SLOWING),
                range("shed", 0.0, p.shed * 0.6),
                // The leaves are as large at every age: a young shoot is shorter and has fewer.
                late(
                    range("leaf_density", p.leaf_density * 1.7, p.leaf_density * 0.72),
                    CROWN_SLOWING,
                ),
                range("leaf_size", p.leaf_size * 0.38, p.leaf_size * 1.25),
                range("leaf_spray", 5.0, p.leaf_spray as f32 + 2.0),
                late(range("dead", 0.0, 0.04), 3.0),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, 0.05), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // Weeping willow: it grows fast and is broad and hung with its curtain within twenty
        // years. A young one is a leader with a few limbs that arch over, hung with short
        // shoots; the curtain reaches the ground once the limbs are as wide as it is tall.
        "Willow" | "Moon willow" => {
            for r in [
                through(late(range("height", h * 0.1, h * 1.22), SLOWING), h * 0.6),
                curved("trunk_radius", h * 0.1 / 110.0, p.trunk_radius * 1.25, 1.3),
                late(range("branches", 9.0, 8.0), CROWN_SLOWING),
                // The leader rules a young tree. The trunk of a grown one ends in its limbs.
                range("parted", 0.0, 1.0),
                through(range("branch_start", 0.12, 0.6), 0.5),
                late(range("branch_angle", 46.0, 52.0), CROWN_SLOWING),
                late(range("branch_length", 0.75, 1.0), CROWN_SLOWING),
                late(range("crown_taper", 0.6, 0.0), CROWN_SLOWING),
                through(late(range("hang", 0.7, 1.25), CROWN_SLOWING), 1.1),
                through(range("curtain", 0.35, p.curtain * 1.1), p.curtain * 0.55),
                late(range("levels", 2.0, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", 0.85, p.ramify * 1.06), CROWN_SLOWING),
                range("shed", 0.0, p.shed * 0.6),
                // The leaves are as large at every age: a short shoot has fewer.
                range("leaf_density", p.leaf_density * 3.8, p.leaf_density),
                range("leaf_size", 0.3, p.leaf_size * 1.1),
                range("leaf_spray", 9.0, p.leaf_spray as f32),
                late(range("dead", 0.0, 0.02), 3.0),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, 0.05), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A Lombardy poplar is a column all its life: its limbs leave the trunk
        // near the ground, bend up and run beside it. It grows fast and has most
        // of its height early. An old one is broader, most of all low down, with
        // dead wood in its top.
        "Lombardy poplar" => {
            for r in [
                through(late(range("height", h * 0.12, h * 1.2), SLOWING), h * 0.52),
                // The largest are little over a metre through. A young one is a
                // pole, slimmer for its height than the grown tree.
                through(
                    curved("trunk_radius", h * 0.12 / 70.0, p.trunk_radius * 1.8, 1.15),
                    p.trunk_radius * 0.3,
                ),
                range("branches", 12.0, p.branches as f32),
                range("branch_start", p.branch_start, p.branch_start),
                late(range("branch_angle", 30.0, 36.0), CROWN_SLOWING),
                range("upward", p.upward, p.upward),
                late(
                    range("branch_length", p.branch_length * 0.95, 0.6),
                    CROWN_SLOWING,
                ),
                late(range("crown_taper", p.crown_taper, 0.7), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.4, 0.8),
                // Two orders of branches at every age, as on the alder: limbs, and
                // the leafy shoots that stand along them. A young tree has few
                // shoots on each limb and gains them with age.
                through(
                    late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                    p.levels as f32,
                ),
                late(range("ramify", 0.4, p.ramify), CROWN_SLOWING),
                // Leaves are largest on the young tree and smallest on the old one.
                // An old shoot card is a sixth longer and carries twenty leaves for
                // its eleven, each 0.7 of the size: more leaf on a card, so the old
                // crown fills out on the cards and twig joints it had.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.12 * 0.13),
                        p.leaf_size * 1.18,
                    ),
                    p.leaf_size * 1.2,
                ),
                range("leaf_spray", p.leaf_spray as f32, p.leaf_spray as f32 + 9.0),
                range("leaf_density", p.leaf_density * 0.5, p.leaf_density * 0.9),
                // Canker kills an old poplar from the top down: slowly, or the tree
                // would lose more leaf in its last years than it grows.
                late(range("dead", 0.0, p.dead.max(0.12)), 2.0),
                // Its dead top stands: a limb that broke out of the top would
                // leave the tree shorter than it was.
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.08)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young beech is a narrow oval of steep limbs. They lean out as the tree
        // ages, and an old one in the open is a dome wider than it is tall that keeps
        // its low limbs.
        "Beech" => {
            for r in [
                late(range("height", h * 0.12, h * 1.3), SLOWING),
                // Its trunk stays a column: stout in old age, never a cone. A young one
                // is no whip either: it carries a full crown of leaves from the start,
                // and a stem a third the width of a leaf looked like a wire under it.
                // By the pipe model (stem cross-section per leaf area) the whip fed
                // its leaves through a third of the wood the mature tree has for them;
                // this keeps it above half.
                curved("trunk_radius", h * 0.12 / 80.0, p.trunk_radius * 1.7, 1.35),
                late(range("branch_angle", 26.0, 80.0), CROWN_SLOWING),
                late(range("upward", 0.45, -0.05), CROWN_SLOWING),
                late(
                    range("branch_length", p.branch_length * 0.8, 0.7),
                    CROWN_SLOWING,
                ),
                late(range("branch_start", 0.08, p.branch_start), CROWN_SLOWING),
                late(range("crown_taper", 0.3, 0.3), CROWN_SLOWING),
                // Its crown is already four orders of fine twigs: an old one has more
                // of them on every limb, not a fifth order.
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 1.1), CROWN_SLOWING),
                // A young beech bears the largest leaves it ever will, a fifth longer
                // than a mature tree's; those of an old crown are three tenths shorter,
                // and there are more of them on a twig. A sapling's shoots are short, an
                // eighth of its height, so that a leaf is about as wide as its stem.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.12 * 0.13),
                        p.leaf_size * 0.7,
                    ),
                    p.leaf_size * 1.2,
                ),
                range("leaf_density", p.leaf_density, p.leaf_density * 2.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young hornbeam is a narrow cone of steep limbs on a straight leader. They
        // lean out as it ages, the lowest furthest, and an old one in the open is a
        // dome wider than it is tall that hangs to the ground.
        "Hornbeam" => {
            for r in [
                late(range("height", h * 0.12, h * 1.25), SLOWING),
                // A fluted column, stout in old age. A sapling carries a full crown
                // from the start and is no whip, see the beech.
                curved("trunk_radius", h * 0.12 / 80.0, p.trunk_radius * 1.8, 1.35),
                late(range("branch_angle", 28.0, 66.0), CROWN_SLOWING),
                late(range("upward", 0.4, -0.05), CROWN_SLOWING),
                late(
                    range("branch_length", p.branch_length * 0.7, p.branch_length),
                    CROWN_SLOWING,
                ),
                late(range("branch_start", 0.1, p.branch_start), CROWN_SLOWING),
                late(range("crown_taper", 0.8, 0.6), CROWN_SLOWING),
                // Four orders of fine twigs already: an old crown has more of them,
                // not a fifth order.
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 1.05), CROWN_SLOWING),
                // Leaves are largest on the young tree and smallest on the old one,
                // which has more of them to a twig, as on the beech. An old shoot
                // carries two more leaves, so a leaf is 0.7 of its mature size on a
                // shoot 0.8 as long, and the old crown holds more leaf, not less.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.12 * 0.13),
                        p.leaf_size * 0.8,
                    ),
                    p.leaf_size * 1.2,
                ),
                range("leaf_spray", p.leaf_spray as f32, p.leaf_spray as f32 + 2.0),
                range("leaf_density", p.leaf_density, p.leaf_density * 2.0),
                // A veteran keeps a full crown: little of it dies back.
                late(range("dead", 0.0, p.dead.max(0.1)), 2.5),
                late(range("withered", 0.0, p.withered.max(0.1)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young linden is a narrow egg of steep limbs. The crown stays taller than
        // wide to maturity, then spreads: a very old one in the open is a billowing
        // dome as wide as it is tall, its lowest limbs arching down to the ground.
        "Linden" => {
            for r in [
                late(range("height", h * 0.12, h * 1.35), SLOWING),
                // An old linden's trunk is massive. A sapling carries a full crown
                // and is no whip, see the beech.
                curved("trunk_radius", h * 0.12 / 80.0, p.trunk_radius * 2.0, 1.15),
                late(range("branch_angle", 30.0, 74.0), CROWN_SLOWING),
                late(range("upward", 0.4, -0.1), CROWN_SLOWING),
                late(
                    range("branch_length", p.branch_length * 0.8, 0.57),
                    CROWN_SLOWING,
                ),
                late(range("branch_start", 0.12, 0.05), CROWN_SLOWING),
                late(range("crown_taper", 0.8, 0.4), CROWN_SLOWING),
                // Four orders already: an old crown has more twigs, not a fifth.
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify), CROWN_SLOWING),
                // Leaves are largest on the young tree and smallest on the old one.
                // An old shoot is as long as a mature one and carries twelve
                // leaves for its eight, each 0.7 of the size: the card keeps its
                // area, so the old crown stays as full twig for twig.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.12 * 0.13),
                        p.leaf_size,
                    ),
                    p.leaf_size * 1.2,
                ),
                range("leaf_spray", p.leaf_spray as f32, p.leaf_spray as f32 + 4.0),
                range("leaf_density", p.leaf_density, p.leaf_density * 1.8),
                // Blossom is sparser on the wide old crown than leaf.
                curved("flower_density", 0.0, p.flower_density * 0.6, JUVENILE),
                // A veteran keeps a full crown: little of it dies back.
                late(range("dead", 0.0, p.dead.max(0.1)), 2.5),
                late(range("withered", 0.0, p.withered.max(0.1)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // An alder is a pioneer: it shoots up as an open, broadly conical pole on a
        // straight leader and has most of its height early. The crown fills and
        // the limbs settle level by maturity. An old one is broader and blunt, an
        // arched crown of crooked limbs that turn up at their ends, on a trunk
        // that is still no giant's.
        "Alder" => {
            for r in [
                through(late(range("height", h * 0.12, h * 1.2), SLOWING), h * 0.5),
                // A slender trunk all its life, and a pole in youth: a planted alder
                // of nine years is 11 m tall and 14 cm thick, 80 times as tall as
                // thick, and a mature one 55 times. A sapling carries leaves on its
                // whole stem and is no whip, see the beech.
                through(
                    curved("trunk_radius", h * 0.12 / 70.0, p.trunk_radius * 1.7, 1.15),
                    p.trunk_radius * 0.36,
                ),
                // A young alder is broadly conical and open: a dozen thin limbs
                // stand well out from the pole with air between them, and more come
                // as it gains height.
                range("branches", 11.0, p.branches as f32),
                late(range("branch_angle", 58.0, p.branch_angle), CROWN_SLOWING),
                late(range("upward", 0.14, 0.1), CROWN_SLOWING),
                late(
                    range("branch_length", p.branch_length * 0.97, 0.46),
                    CROWN_SLOWING,
                ),
                late(range("branch_start", 0.1, p.branch_start), CROWN_SLOWING),
                late(range("crown_taper", 1.0, 0.35), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.4, 1.5),
                // Two orders of branches, both out by the young tree: the leafy
                // shoots stand along the side branches, which is how an alder
                // carries them. A third order was thousands of stub twigs with two
                // shoot cards each, half the tree's triangles. A young tree has few
                // side branches on each limb and gains them with age, so its leaf
                // mass rises with no jump where an order comes out.
                through(
                    late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                    p.levels as f32,
                ),
                late(range("ramify", 0.4, p.ramify), CROWN_SLOWING),
                // Leaves are largest on the young tree and smallest on the old one.
                // An old shoot card is a fifth longer and carries thirteen leaves
                // for its seven, each 0.7 of the size, and a twig carries three
                // cards where it carried four. The old crown has the leaf area of
                // ten-leaf cards at 1.2 of the density on three fifths of the
                // triangles: a card is four triangles whatever it draws, and a
                // twig has a joint for every two cards.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.12 * 0.13),
                        p.leaf_size * 1.2,
                    ),
                    p.leaf_size * 1.2,
                ),
                range("leaf_spray", p.leaf_spray as f32, p.leaf_spray as f32 + 6.0),
                range("leaf_density", p.leaf_density * 0.5, p.leaf_density * 0.75),
                // An alder's leaves fall green, and few wither on the tree.
                late(range("dead", 0.0, p.dead.max(0.2)), 2.5),
                late(range("withered", 0.0, p.withered.max(0.08)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young wych elm is one slender stem with long thin branches that arch
        // out from it. The stem parts low into its limbs as the tree grows up:
        // they outgrow it and carry the crown, a broad dense dome that is as wide
        // as it is tall on an old tree, on a short trunk of great thickness.
        "Elm" => {
            for r in [
                through(late(range("height", h * 0.19, h * 1.36), SLOWING), h * 0.62),
                // A planted wych elm was 20 m tall and 60 cm through at forty
                // years, one in the open 15 m and 44 cm at fifty. The largest
                // are 160 to 230 cm through at 25 m.
                curved("trunk_radius", h * 0.19 / 70.0, p.trunk_radius * 1.9, 2.6),
                // The limbs are no longer than a leader's side branches at first
                // and outgrow the stem with the years.
                through(
                    late(range("limbs", 1.0, p.limbs * 0.96), CROWN_SLOWING),
                    1.8,
                ),
                late(range("branch_start", 0.15, 0.3), CROWN_SLOWING),
                late(range("branch_angle", 45.0, 25.0), CROWN_SLOWING),
                late(range("upward", 0.3, 0.2), CROWN_SLOWING),
                late(
                    range("branch_length", p.branch_length * 0.95, 0.66),
                    CROWN_SLOWING,
                ),
                late(range("crown_taper", 0.8, 0.2), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.4, 0.85),
                // Four orders already: an old crown has more twigs, not a fifth.
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", 1.2, p.ramify * 1.08), CROWN_SLOWING),
                range("shed", 0.15, 0.35),
                // Leaves are largest on the young tree and smallest on the old one.
                // A sapling's shoot has seven leaves and an old tree's twenty-six,
                // each 0.7 of the grown tree's, on a card an eighth longer.
                through(
                    range(
                        "leaf_size",
                        (p.leaf_size * 1.2).min(h * 0.19 * 0.13),
                        p.leaf_size * 1.13,
                    ),
                    p.leaf_size * 0.8,
                ),
                range("leaf_spray", 7.0, p.leaf_spray as f32 + 10.0),
                range("leaf_density", p.leaf_density * 1.3, p.leaf_density * 0.9),
                // Dead wood comes late and stays small, and no limb breaks off:
                // more of either and an old tree has fewer leaves than a younger one.
                late(range("dead", 0.0, p.dead.max(0.06)), 2.5),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.08)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young ash is a straight pole with a few pairs of steep branches and large
        // leaves. With the years the limbs outgrow the leader, lean out and fork, the
        // crown opens into a broad dome, and a very old tree is as broad as it is tall.
        // `ramify` stays what it is: ranged, the tree of age 0.55 was heavier than the
        // grown one.
        "Ash" => {
            for r in [
                through(late(range("height", h * 0.19, h * 1.15), SLOWING), h * 0.5),
                // Old trees are over a metre through; a young one is a pole.
                curved("trunk_radius", h * 0.19 / 60.0, p.trunk_radius * 1.9, 2.4),
                // The limbs are a leader's side branches at first and outgrow it.
                through(
                    late(range("limbs", 1.0, p.limbs * 1.05), CROWN_SLOWING),
                    1.25,
                ),
                range("leader", 1.0, p.leader * 0.6),
                range("branches", 10.0, p.branches as f32),
                late(range("branch_start", 0.36, 0.3), CROWN_SLOWING),
                late(range("branch_angle", 36.0, 60.0), CROWN_SLOWING),
                late(range("upward", 0.6, 0.42), CROWN_SLOWING),
                late(range("branch_length", 0.5, 0.74), CROWN_SLOWING),
                late(range("crown_taper", 1.0, 0.4), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.3, p.gnarl * 1.2),
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                range("ramify", p.ramify, p.ramify),
                range("shed", p.shed * 0.5, p.shed),
                // Leaves are largest on the young tree and smallest on the old one.
                through(
                    range("leaf_size", p.leaf_size * 1.2, p.leaf_size * 0.9),
                    p.leaf_size * 1.1,
                ),
                late(range("dead", 0.0, p.dead.max(0.06)), 2.5),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.03)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young rowan is narrow and upright, a leader with steep side branches. The
        // limbs outgrow the leader, the fruit bends them out year after year, and an old
        // tree is nearly round, on a short crooked trunk. It grows fast for twenty
        // years and is old at eighty.
        "Rowan" => {
            for r in [
                through(late(range("height", h * 0.2, h * 1.18), SLOWING), h * 0.58),
                // 40 cm through at eighty years; a young one is a pole.
                curved("trunk_radius", h * 0.2 / 60.0, p.trunk_radius * 1.7, 2.2),
                through(late(range("limbs", 1.0, p.limbs), CROWN_SLOWING), 1.1),
                range("leader", 1.0, p.leader * 0.5),
                range("branches", 8.0, p.branches as f32),
                range("branch_start", p.branch_start, p.branch_start),
                late(
                    range("branch_angle", 24.0, p.branch_angle + 4.0),
                    CROWN_SLOWING,
                ),
                late(range("upward", 0.65, 0.3), CROWN_SLOWING),
                late(range("branch_length", 0.45, p.branch_length), CROWN_SLOWING),
                late(
                    range("crown_taper", 1.0, p.crown_taper * 0.7),
                    CROWN_SLOWING,
                ),
                range("gnarl", p.gnarl * 0.4, p.gnarl * 1.4),
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                // An old crown opens: fewer twigs to a branch, and none kept in its shade.
                // It opens as fast as it widens, or the tree of 0.85 outweighs the old one.
                late(range("ramify", p.ramify, p.ramify * 0.95), SLOWING),
                late(range("shed", p.shed, p.shed + 0.02), SLOWING),
                // Leaves are largest on the young tree and smallest on the old one.
                through(
                    range("leaf_size", p.leaf_size * 1.2, p.leaf_size * 0.95),
                    p.leaf_size * 1.1,
                ),
                late(range("dead", 0.0, p.dead.max(0.05)), 2.5),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.03)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A black locust shoots up: two metres in its first year, twelve in ten, done at
        // thirty to forty. A young one is narrow and upright, a pole with steep
        // branches; then the limbs outgrow the leader and the crown turns loose and
        // irregular. Old trees are scraggly, and their dead branches stay on.
        "Black locust" => {
            for r in [
                through(late(range("height", h * 0.175, h * 1.29), SLOWING), h * 0.6),
                // Over a metre through in old age; a young one is a pole.
                curved("trunk_radius", h * 0.2 / 60.0, p.trunk_radius * 1.8, 2.3),
                through(
                    late(range("limbs", 1.0, p.limbs * 0.92), CROWN_SLOWING),
                    1.25,
                ),
                range("leader", 1.0, p.leader * 0.5),
                range("branches", 6.0, p.branches as f32),
                late(range("branch_start", 0.3, p.branch_start), CROWN_SLOWING),
                late(
                    range("branch_angle", 35.0, p.branch_angle + 2.0),
                    CROWN_SLOWING,
                ),
                late(range("upward", 0.7, p.upward), CROWN_SLOWING),
                late(range("branch_length", 0.45, p.branch_length), CROWN_SLOWING),
                late(range("crown_taper", 1.0, 0.2), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.5, p.gnarl * 1.15),
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                // An old crown stays as open as the grown one: other trees branch more.
                late(range("ramify", p.ramify, p.ramify), SLOWING),
                range("shed", p.shed * 0.5, p.shed),
                // Leaves are largest on the young tree and smallest on the old one.
                through(
                    range("leaf_size", p.leaf_size * 1.2, p.leaf_size * 0.95),
                    p.leaf_size * 1.1,
                ),
                // Spines arm the young tree and its strong shoots. An old crown has few.
                through(
                    range(
                        "organs.thorns.at_leaves",
                        1.0,
                        p.organs.thorns.at_leaves * 0.4,
                    ),
                    0.8,
                ),
                late(range("dead", 0.0, p.dead.max(0.01)), 2.5),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.03)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // A young horse chestnut is a straight stem with a few pairs of stout branches
        // and the largest leaves it will ever have, taller than it is wide. It grows
        // 60 to 90 cm a year at first. The stem then parts low into great limbs
        // that outgrow it, sweep out and down and turn up at the ends, and an old park
        // tree is as wide as it is tall, on a trunk a metre and a half through.
        "Horse chestnut" => {
            for r in [
                through(late(range("height", h * 0.2, h * 1.45), SLOWING), h * 0.55),
                curved("trunk_radius", h * 0.2 / 50.0, p.trunk_radius * 1.7, 2.3),
                through(
                    late(range("limbs", 1.0, p.limbs * 0.96), CROWN_SLOWING),
                    p.limbs * 1.15,
                ),
                range("leader", 1.0, p.leader * 0.5),
                range("branches", 8.0, p.branches as f32),
                late(range("branch_start", 0.3, p.branch_start), CROWN_SLOWING),
                late(
                    range("branch_angle", 50.0, p.branch_angle + 6.0),
                    CROWN_SLOWING,
                ),
                late(range("upward", 0.5, p.upward), CROWN_SLOWING),
                late(range("branch_length", 0.5, p.branch_length), CROWN_SLOWING),
                late(range("crown_taper", 0.7, p.crown_taper), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.4, p.gnarl * 1.2),
                late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
                // An old tree has fewer twigs to a branch, and its crown is bare inside.
                range("ramify", p.ramify * 1.1, p.ramify * 0.9),
                range("shed", p.shed * 0.5, p.shed * 1.6),
                // Leaves are largest on the young tree and smallest on the old one.
                through(
                    range("leaf_size", p.leaf_size * 1.3, p.leaf_size * 0.97),
                    p.leaf_size * 1.15,
                ),
                late(range("dead", 0.0, p.dead.max(0.04)), 2.5),
                range("broken", 0.0, 0.0),
                late(range("withered", 0.0, p.withered.max(0.03)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // An old apple is low and broad, its limbs heavy and crooked. A planted whip has its
        // first limbs in a year or two and fills its place in twenty to thirty.
        "Apple tree" => {
            for r in [
                through(late(range("height", h * 0.32, h * 1.2), SLOWING), h * 0.7),
                // 72 cm through at breast height on an old standard in Kent.
                curved("trunk_radius", 0.012, p.trunk_radius * 1.75, 1.9),
                through(
                    late(range("limbs", 0.95, p.limbs * 1.08), CROWN_SLOWING),
                    1.1,
                ),
                range("branches", p.branches as f32, p.branches as f32),
                late(range("branch_start", 0.42, p.branch_start), CROWN_SLOWING),
                late(
                    range("branch_angle", 48.0, p.branch_angle * 1.06),
                    CROWN_SLOWING,
                ),
                late(range("upward", 0.35, p.upward * 0.5), CROWN_SLOWING),
                late(
                    range("branch_length", 0.62, p.branch_length * 1.06),
                    CROWN_SLOWING,
                ),
                late(range("crown_taper", 0.7, 0.1), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.45, p.gnarl * 1.15),
                late(range("levels", 1.8, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 0.92), CROWN_SLOWING),
                through(range("shed", p.shed * 0.4, p.shed), p.shed * 1.4),
                range("leaf_size", p.leaf_size * 1.08, p.leaf_size * 0.95),
                range("leaf_density", p.leaf_density * 0.6, p.leaf_density),
                late(range("dead", 0.0, p.dead.max(0.05)), 2.0),
                late(range("broken", 0.0, p.broken.max(0.03)), 2.0),
                late(range("withered", 0.0, p.withered.max(0.08)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // Yoshino cherry, after 157 street trees measured in Japan: 9 m tall, 11 m wide and 53 cm
        // through at 40 years, 11, 15 and 77 at 60. A young one is a vase of straight rising
        // limbs. From twenty years on it grows wider than high.
        "Cherry blossom" => {
            for r in [
                through(late(range("height", h * 0.3, h * 1.2), SLOWING), h * 0.72),
                curved("trunk_radius", 0.012, p.trunk_radius * 1.6, 1.7),
                through(
                    late(range("limbs", 0.95, p.limbs * 1.1), CROWN_SLOWING),
                    1.3,
                ),
                range("branches", p.branches as f32, p.branches as f32),
                late(range("branch_start", 0.42, p.branch_start), CROWN_SLOWING),
                late(
                    range("branch_angle", 42.0, p.branch_angle * 1.08),
                    CROWN_SLOWING,
                ),
                late(range("upward", 0.45, p.upward * 0.4), CROWN_SLOWING),
                late(range("upturn", 0.0, p.upturn * 1.15), CROWN_SLOWING),
                late(
                    range("branch_length", 0.68, p.branch_length * 1.04),
                    CROWN_SLOWING,
                ),
                late(
                    range("crown_taper", 0.8, p.crown_taper * 0.8),
                    CROWN_SLOWING,
                ),
                range("gnarl", p.gnarl * 0.45, p.gnarl * 1.25),
                late(range("levels", 1.8, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 0.95), CROWN_SLOWING),
                through(range("shed", p.shed * 0.4, p.shed), p.shed * 1.4),
                range("leaf_size", p.leaf_size * 1.08, p.leaf_size * 0.95),
                range("leaf_density", p.leaf_density * 0.6, p.leaf_density),
                // A young tree flowers here and there; the cloud comes with the years.
                late(
                    range("flower_density", p.flower_density * 0.35, p.flower_density),
                    CROWN_SLOWING,
                ),
                late(range("dead", 0.0, p.dead.max(0.05)), 2.0),
                late(range("broken", 0.0, p.broken.max(0.03)), 2.0),
                late(range("withered", 0.0, p.withered.max(0.05)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        // Sugar maple: about five metres tall at ten years, and a foot more each year for the
        // next thirty or forty. A young one is a dense egg on a short smooth trunk, under a
        // leader that stays the highest shoot. An old one keeps that shape on a few heavy limbs.
        "Maple (autumn)" => {
            for r in [
                through(late(range("height", h * 0.2, h * 1.4), SLOWING), h * 0.62),
                // 25 cm through at 56 years, 50 at 92, 76 to 91 on the oldest.
                curved("trunk_radius", h * 0.2 / 110.0, p.trunk_radius * 1.65, 1.9),
                through(
                    late(range("limbs", 1.0, p.limbs * 1.12), CROWN_SLOWING),
                    1.12,
                ),
                range("branches", p.branches as f32, p.branches as f32),
                late(range("branch_start", 0.1, 0.17), CROWN_SLOWING),
                late(range("branch_angle", 62.0, p.branch_angle), CROWN_SLOWING),
                late(range("upward", 0.35, p.upward * 0.7), CROWN_SLOWING),
                late(
                    range("branch_length", 0.76, p.branch_length * 0.86),
                    CROWN_SLOWING,
                ),
                late(range("crown_taper", 0.85, 0.35), CROWN_SLOWING),
                range("gnarl", p.gnarl * 0.5, p.gnarl * 1.4),
                late(range("levels", 1.8, p.levels as f32), CROWN_SLOWING),
                late(range("ramify", p.ramify, p.ramify * 0.98), 0.3),
                through(late(range("shed", p.shed * 0.4, p.shed), 0.3), p.shed * 1.5),
                late(
                    range("leaf_size", p.leaf_size * 0.8, p.leaf_size * 1.15),
                    0.3,
                ),
                late(
                    range("leaf_density", p.leaf_density * 1.2, p.leaf_density),
                    0.3,
                ),
                late(range("dead", 0.0, p.dead.max(0.06)), 2.0),
                late(range("broken", 0.0, p.broken.max(0.04)), 2.0),
                late(range("withered", 0.0, p.withered.max(0.08)), 3.0),
            ] {
                set(&mut ranges, r);
            }
        }
        _ => {}
    }
    ranges
}

/// A bush. A young one is a few thin stems, close together; an old one has more of
/// them, thicker and spread wider, and bears more. A very old one has dead stems
/// among the live ones and withered leaves.
fn bush(p: &WoodyParams, name: &str) -> Vec<AgeRange> {
    let mut ranges = vec![
        late(range("height", p.height * 0.25, p.height * 1.15), SLOWING),
        range("ramify", p.ramify, p.ramify * 1.25),
        curved(
            "trunk_radius",
            p.trunk_radius * 0.3,
            p.trunk_radius * 1.6,
            1.5,
        ),
        range(
            "stems",
            (p.stems as f32 * 0.4).max(1.0),
            p.stems as f32 * 1.35,
        ),
        range("stem_spread", p.stem_spread * 0.6, p.stem_spread * 1.2),
        range("levels", 1.35, p.levels as f32),
        range("gnarl", p.gnarl * 0.5, (p.gnarl * 1.3).min(1.5)),
        range("shed", p.shed * 0.5, (p.shed * 1.5).min(0.5)),
        late(range("dead", 0.0, p.dead.max(0.25)), 2.0),
        late(range("withered", 0.0, p.withered.max(0.2)), 2.5),
        range("leaf_size", p.leaf_size * 0.5, p.leaf_size),
        range(
            "wood.bark_base",
            p.wood.bark_base * 0.2,
            p.wood.bark_base * 1.4,
        ),
    ];
    if p.flowers {
        ranges.push(curved("flower_density", 0.0, p.flower_density, JUVENILE));
    }
    if p.fruits {
        ranges.push(curved(
            "fruit_density",
            0.0,
            p.fruit_density * 1.1,
            JUVENILE,
        ));
    }
    ranges.extend(organs(p, 0.5, p.height * 0.25));
    // A young hawthorn is a thorny shrub, branched from near the ground and about as
    // wide as it is tall. Its limbs then outgrow the short trunk and spread, and a
    // grown one in the open is a dense dome wider than it is tall that keeps its low
    // limbs. An old one is broader still, on a stout gnarled trunk, with a little dead
    // wood in its crown.
    if name == "Hawthorn" {
        for r in [
            // About 0.6 m at three years, 3 m at twelve, 5 m at fifty and 6 to 7 m at a
            // century, counting the limbs that rise over the trunk.
            through(
                curved("height", 0.45, p.height * 1.08, 0.8),
                p.height * 0.75,
            ),
            range("stems", 1.0, 1.0),
            // A trunk of about 24 cm at fifty years, 2 mm of wood a year, and near 40 cm
            // on an old tree.
            curved("trunk_radius", 0.004, p.trunk_radius * 1.6, 1.3),
            range("limbs", 1.7, p.limbs * 1.25),
            range("leader", 0.35, p.leader),
            range("branch_angle", 46.0, p.branch_angle - 4.0),
            late(range("upward", 0.15, p.upward - 0.04), CROWN_SLOWING),
            late(range("branch_start", 0.02, p.branch_start), CROWN_SLOWING),
            late(range("levels", 1.35, p.levels as f32), CROWN_SLOWING),
            range("ramify", p.ramify, p.ramify),
            // Blossom comes with age whether or not the plant carries it now, so that
            // switching it on does not make a sapling bloom.
            curved("flower_density", 0.0, p.flower_density, JUVENILE),
            range("gnarl", p.gnarl * 0.6, (p.gnarl * 1.2).min(1.5)),
            // A sapling's shoots are shorter, their leaves a little smaller.
            range("leaf_size", p.leaf_size * 0.57, p.leaf_size),
            // The crown keeps its count of twigs as it spreads: one twig more to a
            // branch is a fifth more wood to draw, and a whole number of limbs or twigs
            // can only step, so an old tree drew a quarter more triangles at one age
            // and a quarter fewer at the next. Its limbs are a quarter longer and so
            // are its twigs: fewer shoots and thorns to a metre hold their count to
            // within a tenth of the grown tree's. An old shoot carries more spurs, a
            // fifth more leaves, which fills the wider crown.
            range("leaf_spray", p.leaf_spray as f32, p.leaf_spray as f32 + 4.0),
            range("leaf_density", p.leaf_density, p.leaf_density * 0.65),
            range(
                "organs.thorns.density",
                p.organs.thorns.density,
                p.organs.thorns.density * 0.8,
            ),
            curved("fruit_density", 0.0, p.fruit_density * 0.55, JUVENILE),
            // It keeps its low limbs, and little of an open-grown crown dies back.
            range("shed", p.shed * 0.5, p.shed),
            late(range("dead", 0.0, p.dead.max(0.06)), 2.0),
            late(range("withered", 0.0, p.withered.max(0.1)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A young dog rose is a few upright canes. It is as tall as it gets within ten years;
    // after that new canes rise from the stool every year, longer ones that arch over the
    // old, and the bush spreads into a mound wider than it is tall.
    if name == "Dog rose" {
        for r in [
            through(range("height", 0.6, p.height * 1.12), p.height * 0.8),
            curved("trunk_radius", 0.004, p.trunk_radius * 1.05, 1.2),
            range("stems", 3.0, p.stems as f32 * 1.2),
            range("stem_spread", p.stem_spread * 0.55, p.stem_spread * 1.1),
            range("arch", p.arch * 0.25, p.arch),
            range("levels", p.levels as f32, p.levels as f32),
            range("branches", 7.0, p.branches as f32),
            range("leaf_size", p.leaf_size * 0.6, p.leaf_size),
            // The older the bush, the more canes shade each other.
            range("leaf_density", p.leaf_density, p.leaf_density * 0.8),
            // It flowers from its third to fifth year, and fruits as freely.
            curved("flower_density", 0.0, p.flower_density, 1.5),
            curved("fruit_density", 0.0, p.fruit_density, 1.5),
            late(range("withered", 0.0, p.withered.max(0.06)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A holly starts as a narrow spire of a few spiny shoots, a hand or two high. Grown in
    // the open it is a dense cone, in leaf to the ground, some 5 m high at 30 years. Past
    // that it thickens more than it climbs: 7 to 9 m high between 40 and 80 years, with
    // a rounder top, on a stem 15 to 35 cm thick.
    if name == "Holly" {
        for r in [
            through(range("height", 0.3, p.height * 1.75), p.height * 0.5),
            curved("trunk_radius", 0.005, p.trunk_radius * 1.9, 1.2),
            range("stems", 1.0, 1.0),
            range("levels", 1.35, p.levels as f32),
            range("branches", 11.0, p.branches as f32),
            through(
                range("branch_length", 0.6, p.branch_length * 0.9),
                p.branch_length,
            ),
            range("ramify", p.ramify, p.ramify),
            through(range("crown_taper", 0.6, 1.0), p.crown_taper),
            late(
                range("branch_start", 0.02, p.branch_start * 1.5),
                CROWN_SLOWING,
            ),
            range("gnarl", p.gnarl * 0.6, p.gnarl * 1.5),
            // A leaf is 6 cm long at any age: a young plant's card is one shoot of the year.
            range("leaf_size", 0.11, p.leaf_size * 1.35),
            range("leaf_spray", 7.0, p.leaf_spray as f32 + 30.0),
            range("leaf_density", p.leaf_density * 1.8, p.leaf_density * 0.75),
            curved("flower_density", 0.0, p.flower_density, JUVENILE),
            range("shed", 0.0, p.shed),
            late(range("dead", 0.0, p.dead.max(0.05)), 2.0),
            late(range("withered", 0.0, p.withered.max(0.02)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A redcurrant is planted as a rooted cutting of one to three shoots, a foot high. It
    // sends up three to five new stems a year, is as wide as it is tall by its third or
    // fourth year, 1.3 m, and then crops in full. Left unpruned it keeps some twenty stems
    // of mixed age, 1.7 m high, that lean further out, with a few dead ones among them.
    if name == "Redcurrant" {
        for r in [
            through(range("height", 0.2, p.height * 1.3), p.height * 0.6),
            curved("trunk_radius", 0.003, p.trunk_radius * 1.45, 1.2),
            range("stems", 2.0, p.stems as f32 + 6.0),
            range("stem_spread", p.stem_spread * 0.5, p.stem_spread * 0.95),
            range("levels", 1.35, p.levels as f32),
            range("branches", 3.0, p.branches as f32 + 1.0),
            // A cutting's side shoots are a few centimetres; shorter ones would be left out.
            through(
                range("branch_length", 0.75, p.branch_length),
                p.branch_length * 1.2,
            ),
            range("ramify", p.ramify, p.ramify),
            // A leaf and its stalk are as long at any age.
            range("leaf_size", p.leaf_size * 0.9, p.leaf_size),
            range("leaf_stalk", p.leaf_stalk * 0.9, p.leaf_stalk),
            range("leaf_density", p.leaf_density, p.leaf_density),
            // It bears a little in its second year and in full from its third or fourth.
            curved("flower_density", 0.0, p.flower_density, 1.5),
            curved("fruit_density", 0.0, p.fruit_density, 1.5),
            late(range("dead", 0.0, p.dead.max(0.08)), 2.0),
            late(range("withered", 0.0, p.withered.max(0.04)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A bramble starts as a rooted cane tip or a seedling. Its first canes stand upright and
    // short and only carry leaves; from its third year on it bears. Every year longer canes
    // arch over the old ones and root where they touch the ground, until the mound is about
    // 2 m high and twice as wide.
    if name == "Bramble" {
        for r in [
            through(range("height", 0.45, p.height * 1.25), p.height * 0.7),
            curved("trunk_radius", 0.003, p.trunk_radius * 1.25, 1.2),
            range("stems", 2.0, p.stems as f32 * 1.2),
            range("stem_spread", p.stem_spread * 0.5, p.stem_spread * 1.1),
            range("arch", p.arch * 0.3, p.arch),
            range("levels", p.levels as f32, p.levels as f32),
            range("branches", 4.0, p.branches as f32 + 1.0),
            range("leaf_size", p.leaf_size * 0.75, p.leaf_size),
            range("leaf_stalk", p.leaf_stalk * 0.75, p.leaf_stalk),
            range("leaf_density", p.leaf_density, p.leaf_density),
            curved("flower_density", 0.0, p.flower_density, 1.5),
            curved("fruit_density", 0.0, p.fruit_density, 1.5),
            late(range("withered", 0.0, p.withered.max(0.06)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A spindle is 2.5 m high at ten years and 4 m at twenty. A seedling is a few green
    // shoots; it flowers from its third or fourth year on, and the old bush, up to 6 m high,
    // leans out over a thicker foot.
    if name == "Spindle" {
        for r in [
            through(range("height", 0.3, p.height * 1.55), p.height * 0.6),
            curved("trunk_radius", 0.003, p.trunk_radius * 1.9, 1.3),
            range("stems", 2.0, p.stems as f32),
            range("stem_spread", p.stem_spread * 0.5, p.stem_spread * 1.1),
            range("levels", 1.35, p.levels as f32),
            range("branches", 4.0, p.branches as f32),
            range("branch_length", p.branch_length, p.branch_length),
            range("ramify", p.ramify, p.ramify),
            range("leaf_size", p.leaf_size * 0.8, p.leaf_size),
            range("leaf_stalk", p.leaf_stalk * 0.8, p.leaf_stalk),
            range("leaf_density", p.leaf_density, p.leaf_density),
            curved("flower_density", 0.0, p.flower_density, 1.5),
            curved("fruit_density", 0.0, p.fruit_density, 1.5),
            late(range("dead", 0.0, p.dead.max(0.06)), 2.0),
            late(range("withered", 0.0, p.withered.max(0.05)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    // A wild box grows 9 cm a year for thirty years, then slower: 0.9 m at ten years, 2.2 m
    // at 25, 3.7 m at fifty. Its stems are 6 mm thick at ten years and 37 mm at fifty. It
    // keeps its leaves down to the ground, and loses little wood.
    if name == "Box" {
        for r in [
            through(range("height", 0.2, p.height * 1.7), p.height * 0.5),
            curved("trunk_radius", 0.002, p.trunk_radius * 1.15, 1.2),
            range("stems", 3.0, p.stems as f32 + 5.0),
            range("stem_spread", p.stem_spread * 0.6, p.stem_spread * 0.75),
            range("levels", 1.35, p.levels as f32),
            range("branches", 6.0, p.branches as f32),
            range("branch_length", p.branch_length, p.branch_length * 0.7),
            range("ramify", p.ramify, p.ramify),
            range("gnarl", p.gnarl * 0.6, p.gnarl * 1.5),
            // A leaf is 2 to 3 cm long at any age, so a small plant's card is a shorter piece of
            // branch, with fewer leaves.
            range("leaf_size", p.leaf_size * 0.4, p.leaf_size * 1.08),
            range("leaf_spray", 10.0, p.leaf_spray as f32 + 40.0),
            range("leaf_density", p.leaf_density * 2.0, p.leaf_density * 0.65),
            curved("flower_density", 0.0, p.flower_density, JUVENILE),
            range("shed", 0.0, p.shed),
            late(range("dead", 0.0, p.dead.max(0.06)), 2.0),
            late(range("withered", 0.0, p.withered.max(0.04)), 2.5),
        ] {
            set(&mut ranges, r);
        }
    }
    if p.clip.on() {
        // A hedge is planted as a row of young plants all at once, kept low and narrow
        // while it thickens, then cut a little further out every year.
        for path in ["stems", "stem_spread"] {
            ranges.retain(|r| r.path != path);
        }
        set(
            &mut ranges,
            late(range("height", p.height * 0.35, p.height * 1.1), SLOWING),
        );
        ranges.push(range("clip.width", p.clip.width * 0.5, p.clip.width * 1.2));
    }
    ranges
}

/// A conifer. A young one is a dense cone of level branches down to the ground with
/// few rings; an old one has lost its lower branches, its crown has gaps and the
/// trunk below it is studded with dead stubs, and it carries cones.
fn conifer(p: &ConiferParams, name: &str) -> Vec<AgeRange> {
    let h = p.height;
    let mut ranges = vec![
        late(range("height", h * 0.1, h * 1.2), SLOWING),
        curved("trunk_radius", h * 0.1 / 90.0, p.trunk_radius * 2.2, 2.0),
        range(
            "whorls",
            (p.whorls as f32 * 0.35).max(4.0),
            p.whorls as f32 * 1.15,
        ),
        range("crown_start", 0.02, (p.crown_start + 0.25).min(0.75)),
        range(
            "branch_length",
            p.branch_length * 1.1,
            p.branch_length * 0.9,
        ),
        range("droop", p.droop * 0.4, p.droop * 1.3),
        range("sprig_size", p.sprig_size * 0.35, p.sprig_size),
        range("gaps", 0.0, (p.gaps + 0.3).min(0.8)),
        range("stubs", 0.0, p.stubs as f32 + 7.0),
        // As a broad-leaved tree does, a very old conifer dies back from the top:
        // grey branches, and sprigs gone rusty brown. Hardly any before great age.
        late(range("dead", 0.0, p.dead.max(0.15)), 2.5),
        late(range("withered", 0.0, p.withered.max(0.2)), 3.0),
        range(
            "wood.bark_base",
            p.wood.bark_base * 0.12,
            p.wood.bark_base * 2.2,
        ),
        range(
            "wood.flexibility",
            p.wood.flexibility * 1.4,
            p.wood.flexibility * 0.9,
        ),
    ];
    if p.cones {
        ranges.push(curved("cone_density", 0.0, p.cone_density * 1.2, JUVENILE));
    }
    match name {
        // An old pine stands on a tall bare trunk under a broad, flat-topped crown:
        // the top third or so of the tree, a few long limbs that rise and then spread
        // level, the upper ones as long as the lower, the needles in clumps at their
        // ends. A young one is a low, dense cone of short limbs reaching up.
        // Only a pine built as one (`ConiferHabit::Pine`): the ringed Pine preset
        // spread into a wheel of long bare spokes.
        "Scots pine" | "Pine" if p.habit == ConiferHabit::Pine => {
            set(
                &mut ranges,
                range("crown_start", 0.02, (p.crown_start + 0.12).min(0.7)),
            );
            set(
                &mut ranges,
                late(
                    range(
                        "branch_length",
                        p.branch_length * 1.1,
                        p.branch_length * 1.7,
                    ),
                    CROWN_SLOWING,
                ),
            );
            set(
                &mut ranges,
                range(
                    "whorls",
                    (p.whorls as f32 * 0.35).max(4.0),
                    p.whorls as f32 * 0.9,
                ),
            );
            set(&mut ranges, range("droop", p.droop * 1.2, p.droop * 0.85));
            set(
                &mut ranges,
                range("crown_shape", p.crown_shape * 1.4, p.crown_shape * 0.3),
            );
            set(
                &mut ranges,
                range(
                    "sprig_density",
                    p.sprig_density * 0.8,
                    p.sprig_density * 1.3,
                ),
            );
            set(&mut ranges, range("gaps", 0.0, (p.gaps + 0.15).min(0.8)));
        }
        // A young fir is a narrow cone of rising branches. The crown rounds as the
        // leader slows, and on an old tree the branches under it overtop it: the
        // "stork's nest". The lowest branches hang further with age.
        "Silver fir" => {
            set(
                &mut ranges,
                late(range("height", h * 0.1, h * 1.3), SLOWING),
            );
            set(
                &mut ranges,
                curved("trunk_radius", h * 0.1 / 70.0, p.trunk_radius * 1.7, 1.4),
            );
            // Grown in the open it keeps two thirds of its height in crown, and its
            // lowest branches go on growing.
            set(
                &mut ranges,
                range("crown_start", 0.02, (p.crown_start + 0.18).min(0.75)),
            );
            set(
                &mut ranges,
                range("branch_length", p.branch_length * 1.4, p.branch_length),
            );
            set(&mut ranges, range("gaps", 0.0, (p.gaps + 0.15).min(0.8)));
            // An old fir's top goes flat; it does not brown as an old spruce's does,
            // and it loses its low branches whole and keeps few dead ones.
            set(&mut ranges, late(range("dead", 0.0, p.dead.max(0.06)), 2.5));
            set(
                &mut ranges,
                late(range("withered", 0.0, p.withered.max(0.06)), 3.0),
            );
            set(&mut ranges, range("crown_shape", 0.78, 0.5));
            set(&mut ranges, curved("nest", 0.0, 0.9, 3.0));
            set(&mut ranges, range("lift", p.lift * 1.3, p.lift * 0.8));
            set(&mut ranges, range("droop", p.droop * 0.9, p.droop * 1.6));
            set(
                &mut ranges,
                range("sprig_size", p.sprig_size * 0.75, p.sprig_size),
            );
            // A young fir's branches are needled to the trunk and close set with
            // side branches; an old one's are long, and bare for most of their length.
            set(
                &mut ranges,
                range(
                    "sprig_density",
                    p.sprig_density * 1.8,
                    p.sprig_density * 0.9,
                ),
            );
        }
        // A Christmas tree is cut young and stays as it was cut: the slider goes from
        // a table tree of under a metre to a hall tree of nearly three, a whorl and
        // its branches between for every 30 cm or so. None is bare-footed, gappy or
        // dying, and a bigger tree wears bigger baubles, more garland and a bigger star.
        "Christmas tree" => {
            for path in ["gaps", "stubs", "dead", "withered"] {
                set(&mut ranges, range(path, 0.0, 0.0));
            }
            set(&mut ranges, range("height", 0.8, 2.8));
            set(&mut ranges, range("trunk_radius", 0.018, 0.07));
            set(&mut ranges, range("whorls", 8.0, 16.0));
            set(&mut ranges, range("crown_start", 0.14, 0.08));
            set(&mut ranges, range("branch_length", 0.36, 0.31));
            set(&mut ranges, range("droop", p.droop, p.droop));
            set(&mut ranges, range("lift", p.lift, p.lift));
            set(&mut ranges, range("sprig_size", 0.24, 0.33));
            set(
                &mut ranges,
                range(
                    "wood.bark_base",
                    p.wood.bark_base * 0.5,
                    p.wood.bark_base * 1.3,
                ),
            );
            set(
                &mut ranges,
                range("wood.flexibility", p.wood.flexibility, p.wood.flexibility),
            );
            set(&mut ranges, range("festive.bauble_size", 0.05, 0.09));
            set(&mut ranges, range("festive.garland", 2.5, 5.5));
            set(&mut ranges, range("festive.star", 0.12, 0.24));
        }
        // A young larch is a narrow spire of whips that reach up, a metre and more of
        // leader a year or two after planting. As its branches lengthen they level
        // off, sweep down and hang their branchlets in curtains, and the crown
        // broadens. An old one stands on a clear trunk under long, heavy limbs and a
        // top gone blunt.
        "European larch" => {
            set(
                &mut ranges,
                late(range("height", h * 0.08, h * 1.3), SLOWING),
            );
            set(
                &mut ranges,
                curved("trunk_radius", h * 0.08 / 150.0, p.trunk_radius * 1.6, 1.35),
            );
            // A ring of branches a year: a sapling has a handful.
            set(&mut ranges, range("whorls", 5.0, p.whorls as f32 * 1.25));
            set(
                &mut ranges,
                range("crown_start", 0.03, (p.crown_start + 0.12).min(0.75)),
            );
            set(
                &mut ranges,
                range(
                    "branch_length",
                    p.branch_length * 1.15,
                    p.branch_length * 1.2,
                ),
            );
            set(&mut ranges, range("crown_shape", 1.0, 0.45));
            set(&mut ranges, curved("nest", 0.0, 0.7, 3.0));
            set(&mut ranges, range("weep", 0.35, 1.0));
            set(&mut ranges, range("lift", p.lift * 1.4, p.lift * 0.6));
            set(&mut ranges, range("droop", p.droop * 0.5, p.droop * 1.4));
            set(&mut ranges, range("gaps", 0.0, (p.gaps + 0.04).min(0.8)));
            // Its needles are nearly full size from the first year. On an old tree
            // the branchlets have grown on: its curtains hang longer, and fewer to
            // the metre of branch.
            set(
                &mut ranges,
                range("sprig_size", p.sprig_size * 0.85, p.sprig_size * 1.25),
            );
            set(
                &mut ranges,
                range(
                    "sprig_density",
                    p.sprig_density * 1.2,
                    p.sprig_density * 0.75,
                ),
            );
            // It sheds its shaded branches whole, and its needles every autumn:
            // little dead wood, and nothing brown in summer.
            set(&mut ranges, late(range("dead", 0.0, p.dead.max(0.05)), 2.5));
            set(&mut ranges, range("withered", 0.0, p.withered));
        }
        // A young Douglas fir is a broad, dense cone with branches to the ground, a
        // metre of leader a year by its tenth. It outgrows spruce and fir, cleans its
        // trunk slowly and keeps a pointed top for a century and more; an old one
        // is a tall column of long limbs that sweep down, over a thick bole.
        "Douglas fir" => {
            set(
                &mut ranges,
                late(range("height", h * 0.06, h * 1.22), SLOWING),
            );
            set(
                &mut ranges,
                curved("trunk_radius", h * 0.06 / 80.0, p.trunk_radius * 1.3, 1.1),
            );
            // A ring of branches a year: a sapling has a handful. A young tree's rings
            // are crowded with branches, and the weak ones go first in the shade.
            set(&mut ranges, range("whorls", 6.0, p.whorls as f32));
            set(
                &mut ranges,
                range(
                    "branches_per_whorl",
                    p.branches_per_whorl as f32 + 2.0,
                    p.branches_per_whorl as f32,
                ),
            );
            set(
                &mut ranges,
                range("crown_start", 0.02, (p.crown_start + 0.12).min(0.75)),
            );
            set(
                &mut ranges,
                range(
                    "branch_length",
                    p.branch_length * 1.5,
                    p.branch_length * 1.08,
                ),
            );
            set(&mut ranges, range("crown_shape", 0.85, 0.5));
            set(&mut ranges, curved("nest", 0.0, 0.3, 3.0));
            // A young tree's sprays lie level along branches that sweep up at their
            // ends; they hang from the long limbs of an old one.
            set(
                &mut ranges,
                range("hang", p.hang * 0.2, (p.hang * 1.15).min(1.0)),
            );
            set(&mut ranges, range("lift", p.lift, p.lift * 0.8));
            set(&mut ranges, range("droop", p.droop * 0.5, p.droop * 1.2));
            set(&mut ranges, range("gaps", 0.0, (p.gaps + 0.05).min(0.8)));
            // Its needles are full size from the first year, and a young tree's
            // branches are needled to the trunk and close set with side branches.
            set(
                &mut ranges,
                range("sprig_size", p.sprig_size * 0.83, p.sprig_size),
            );
            set(
                &mut ranges,
                curved(
                    "sprig_density",
                    p.sprig_density * 3.3,
                    p.sprig_density * 0.85,
                    0.6,
                ),
            );
            // It holds dead branches under its crown for decades, and its needles
            // do not brown.
            set(&mut ranges, late(range("dead", 0.0, p.dead.max(0.08)), 2.5));
            set(&mut ranges, range("withered", 0.0, p.withered));
            set(
                &mut ranges,
                range(
                    "wood.bark_base",
                    p.wood.bark_base * 0.12,
                    p.wood.bark_base * 1.7,
                ),
            );
        }
        // A cypress keeps its branches to the ground all its life.
        "Cypress" => set(&mut ranges, range("crown_start", 0.0, p.crown_start)),
        // So does a juniper. It grows a few centimetres a year: a seedling of five
        // years is a shoot the height of a hand, a plant of twenty stands to the
        // chest, and the column is full grown after half a century. Its stem
        // thickens for as long as it lives. An old plant is a little taller and
        // wider, and more open, with dead limbs and a gap here and there.
        "Common juniper" => {
            set(&mut ranges, range("crown_start", 0.0, p.crown_start));
            set(
                &mut ranges,
                late(range("height", h * 0.04, h * 1.25), SLOWING),
            );
            set(
                &mut ranges,
                range("trunk_radius", h * 0.04 / 90.0, p.trunk_radius * 1.9),
            );
            // A seedling is one shoot with a few side shoots.
            set(&mut ranges, range("whorls", 2.0, p.whorls as f32 * 1.1));
            set(
                &mut ranges,
                range("branches_per_whorl", 3.0, p.branches_per_whorl as f32),
            );
            set(
                &mut ranges,
                range(
                    "branch_length",
                    p.branch_length * 1.3,
                    p.branch_length * 1.25,
                ),
            );
            // An old column opens: its limbs lean out under their own weight.
            set(&mut ranges, range("droop", p.droop * 0.9, p.droop * 0.75));
            // Its needles are full size from the first year.
            set(
                &mut ranges,
                range("sprig_size", p.sprig_size * 0.75, p.sprig_size),
            );
            set(
                &mut ranges,
                late(
                    range("sprig_density", p.sprig_density, p.sprig_density * 0.6),
                    SLOWING,
                ),
            );
            set(&mut ranges, range("gaps", 0.0, (p.gaps + 0.15).min(0.8)));
        }
        _ => {}
    }
    ranges
}

/// A palm. A young one is a rosette of short fronds on the ground: a palm grows its
/// full trunk width first and only then grows up. An old one is tall, its trunk
/// curves further, and it bears.
fn palm(p: &PalmParams, _name: &str) -> Vec<AgeRange> {
    let mut ranges = vec![
        // A rosette on the ground, its trunk not yet out of it.
        range("height", p.height * 0.06, p.height * 1.35),
        range("trunk_radius", p.trunk_radius * 0.8, p.trunk_radius),
        range("trunk_curve", p.trunk_curve * 0.3, p.trunk_curve * 1.3),
        range(
            "fronds",
            (p.fronds as f32 * 0.45).max(4.0),
            p.fronds as f32 * 0.9,
        ),
        range("frond_length", p.frond_length * 0.45, p.frond_length),
        range("frond_droop", p.frond_droop * 0.6, p.frond_droop * 1.1),
        curved("coconuts", 0.0, p.coconuts as f32, JUVENILE),
        range("dead_fronds", 0.0, p.dead_fronds as f32 * 1.3),
        // A failing old palm yellows: more of its fronds turn before they die.
        late(range("withered", 0.0, p.withered.max(0.25)), 3.0),
    ];
    if p.coconuts == 0 {
        ranges.retain(|r| r.path != "coconuts");
    }
    if p.dead_fronds == 0 {
        ranges.retain(|r| r.path != "dead_fronds");
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_at_its_own_age_is_left_as_it_is() {
        for kind in PlantKind::ALL {
            for i in 0..kind.presets().len() {
                let params = kind.preset(i);
                assert!(matches!(params.aged(1), std::borrow::Cow::Borrowed(_)));
                params.check_growth().unwrap();
            }
        }
    }

    #[test]
    fn values_run_from_sapling_through_the_plant_to_old() {
        let mut growth = Growth {
            mature: 0.5,
            ranges: vec![range("height", 1.0, 30.0)],
            ..Growth::default()
        };
        let r = growth.ranges[0].clone();
        for (age, want) in [
            (0.0, 1.0),
            (0.25, 5.5),
            (0.5, 10.0),
            (0.75, 20.0),
            (1.0, 30.0),
        ] {
            growth.age = age;
            assert!((growth.value(&r, 10.0) - want).abs() < 1e-5, "{age}");
        }
    }

    #[test]
    fn a_range_can_pass_through_a_young_value() {
        let mut growth = Growth {
            mature: MATURE,
            ranges: vec![through(range("leaf_size", 0.2, 0.7), 1.2)],
            ..Growth::default()
        };
        let r = growth.ranges[0].clone();
        for (age, want) in [
            (0.0, 0.2),
            (0.15, 0.7),
            (YOUNG, 1.2),
            (0.5, 1.1),
            (MATURE, 1.0),
            (1.0, 0.7),
        ] {
            growth.age = age;
            assert!((growth.value(&r, 1.0) - want).abs() < 1e-5, "{age}");
        }
        // A file written before `young` reads as a straight sapling half, and one
        // without it is written without it.
        let plain: AgeRange = serde_json::from_str(r#"{"path":"height","sapling":1.0}"#).unwrap();
        assert_eq!(plain.young, None);
        assert!(!serde_json::to_string(&plain).unwrap().contains("young"));
        assert!(serde_json::to_string(&r).unwrap().contains("\"young\":1.2"));
    }

    #[test]
    fn aging_twice_is_aging_once() {
        let mut params = PlantKind::Tree.preset(0);
        params.growth_mut().unwrap().age = 0.44;
        for seed in 1..20 {
            let once = params.aged(seed).into_owned();
            let twice = once.aged(seed).into_owned();
            assert_eq!(once, twice);
            let PlantParams::Tree(p) = &once else {
                panic!()
            };
            // 1.8 + (4 - 1.8) * 0.44 / 0.74 = 3.11, or 3.27 for a tree mature at 0.66:
            // the fourth order has only just come out.
            assert_eq!(p.levels, 4);
            assert!((0.1..0.3).contains(&p.shoots), "{}", p.shoots);
            assert!(p.height < 5.0, "{}", p.height);
        }
    }

    #[test]
    fn height_grows_on_past_maturity_ever_more_slowly() {
        let mut growth = PlantKind::Tree.preset(0).growth().unwrap().clone();
        let r = growth
            .ranges
            .iter()
            .find(|r| r.path == "height")
            .unwrap()
            .clone();
        let mut at = |age: f32| {
            growth.age = age;
            growth.value(&r, 6.6)
        };
        let before = (at(0.7) - at(0.6)) / 0.1;
        let steps: Vec<f32> = [0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0]
            .windows(2)
            .map(|w| (at(w[1]) - at(w[0])) / 0.05)
            .collect();
        assert!(steps.iter().all(|&s| s > 0.0), "{steps:?}");
        assert!(steps.windows(2).all(|w| w[1] < w[0]), "{steps:?}");
        // On at about the pace it grew up at, and a fraction of it at the end.
        assert!(
            steps[0] < before * 1.2 && steps[0] > before * 0.6,
            "{before} {steps:?}"
        );
        assert!(steps[5] < steps[0] * 0.25, "{steps:?}");
    }

    #[test]
    fn seeds_mature_at_ages_of_their_own_but_not_at_the_preset() {
        let mut growth = PlantKind::Tree.preset(0).growth().unwrap().clone();
        assert_eq!(growth.age, MATURE);
        let at = |growth: &Growth| (1..200).map(|s| growth.mature_for(s)).collect::<Vec<_>>();
        assert!(at(&growth).iter().all(|&m| m == MATURE));
        growth.age = 0.95;
        let spread = at(&growth);
        let (lo, hi) = spread
            .iter()
            .fold((1.0f32, 0.0f32), |(a, b), &m| (a.min(m), b.max(m)));
        assert!(
            lo < 0.67 && hi > 0.73 && lo >= 0.66 && hi <= 0.74,
            "{lo} {hi}"
        );
    }

    #[test]
    fn a_range_that_points_at_nothing_is_named() {
        let mut params = PlantKind::Tree.preset(0);
        params
            .growth_mut()
            .unwrap()
            .ranges
            .push(range("heigth", 1.0, 2.0));
        let error = params.check_growth().unwrap_err();
        assert!(error.contains("heigth"), "{error}");
        params.growth_mut().unwrap().ranges = vec![range("leaf_shape", 1.0, 2.0)];
        assert!(params.check_growth().unwrap_err().contains("not a number"));
    }
}
