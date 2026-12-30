//! Trees and bushes: stems that branch recursively. The last level of twigs carries
//! the leaves and, if enabled, blossoms and fruits or berries.

use std::f32::consts::TAU;
use std::rc::Rc;

use glam::{Quat, Vec2, Vec3};

use super::{
    Builder, FLOWER_KG_PER_M2, FRUIT_KG_PER_M3, GRAVITY, GREEN_KG_PER_M3, Glow, LEAF_KG_PER_M2,
    Look, MaterialSpec, Phyllotaxis, Taper, WindResponse, WoodyParams, add_bark, bark_material,
    detailed,
    hedge::{OVERSHOOT, SHORTEST_CUT, Shears},
    leaf_material,
    light::{Canopy, Foliage},
    mosaic::{self, Bearer, Blade, Habit, Mosaic, Near, Site},
    organs, season, skin_material,
    tuft::{self, Kite, Stem, Tufts},
};
use crate::{
    meshdata::{Leaf, Limb, ReliefLeaf, TubePoint, Wind, perpendicular},
    relief::{Cut, Pose, Relief},
    rng::Rng,
    texture::{
        BIRCH_SHOOT, BarkStyle, CANDLE_WIDE, CAPSULES, PODS_LONG, PODS_WIDE, POME_STALK,
        RACEME_WIDE, RIPENESS, Rgb, SHOOT_BROWN, TextureSpec, WILLOW_SHOOT, leaf_card_aspect, mix3,
    },
};

const GOLDEN_ANGLE: f32 = 2.399_963;
/// The thickest wood that bears bunches of blossom, its radius in metres: older wood has
/// lost its short shoots.
const BUNCH_WOOD: f32 = 0.018;
/// How far the middle of a bunch stands off its wood, in widths of its card: the length of
/// the short shoot that bears it.
const BUNCH_SEAT: f32 = 0.2;
/// How far each half of the card of a bunch bends back, radians.
const BUNCH_FOLD: f32 = 0.5;
/// How far the shading of a bunch leans away from the middle of the crown: blossom scatters
/// light, so the crown is one bright cloud and no bunch stands out against its neighbours.
const BUNCH_PUFF: f32 = 0.85;
/// How long the stem of a tree is against its height: what it bears rises above it.
const STEM: f32 = 0.92;
/// The share of a branch's cross-section that is left at its very tip, past everything
/// that grows from it.
const TIP_SHARE: f32 = 0.03;

#[derive(Clone, Default)]
pub(super) struct Load {
    /// Weight, kg.
    pub(super) mass: f32,
    /// Distance from the foot of the branch to the centre of that weight, metres.
    pub(super) arm: f32,
    /// The horizontal part of `arm`: the lever the weight pulls on.
    pub(super) reach: f32,
    /// The length of leafy twig the branch feeds, metres. The pipe model takes the
    /// cross-section of a branch to be in proportion to the foliage it supplies.
    pub(super) pipes: f32,
    /// Where along the branch (0 at the foot, 1 at the tip) its child branches leave it,
    /// and the `pipes` of each.
    pub(super) forks: Vec<(f32, f32)>,
    /// What the wind gets hold of: the area of everything carried, each part times its
    /// drag coefficient, m².
    pub(super) drag: f32,
    /// Distance from the foot of the branch to where the wind pushes on all that.
    pub(super) lever: f32,
}

/// The pull down on a last shoot, and on a limb at its end, of a tree whose shoots hang:
/// see [`hanging`].
const HANGS: f32 = 0.9;
const ARCH_OVER: f32 = 0.9;
/// How much longer than others a hanging shoot grows.
const STRINGS: f32 = 1.2;
/// How far the branches that carry a curtain arch over at their ends, as [`ARCH_OVER`].
const LADEN: f32 = 2.0;
/// How far a string of a curtain does.
const STRAIGHT_DOWN: f32 = 1.2;
/// The shortest and the longest string of a curtain with room to hang, in shares of
/// [`WoodyParams::curtain`], and what grows where a limb touches the ground, metres.
const STRING_LENGTH: (f32, f32) = (0.55, 1.1);
const STUB: f32 = 0.05;
/// The radius of such a string at its foot, metres.
const STRING_RADIUS: f32 = 0.0045;
/// How far above the ground a curtain ends, metres, and a bit more on a tall tree.
const CLEAR_OF_THE_GROUND: f32 = 0.2;
/// The share of the strings of a new order that hang there from the start.
const FIRST_STRINGS: f32 = 0.2;
const CURTAIN_SEED: u64 = 0x6B1D_52F3_08C7_A94E;
/// How far a hanging shoot starts out below the way a branch would.
const OVER_THE_SIDE: f32 = 0.6;
/// What the topmost shoots of a stem have to grow by, in lengths of the stem.
const TOP_SHOOT: f32 = 0.06;
/// How far a limb under a curtain climbs with the shoots on it, against a straight one.
const DOME_CLIMB: f32 = 1.35;
/// What the topmost limbs of a dome have to grow by, as [`TOP_SHOOT`]: they close it.
const DOME_TOP: f32 = 0.13;
/// How far the side shoots about the tip of the leader spread, though the dome leaves them
/// no room there, and how far out from it they do, in heights of the plant.
const DOME_SPREAD: f32 = 0.11;
const SPREAD_WITHIN: f32 = 0.16;
/// How steeply the side shoots of a dome's limbs may rise: the sine of the angle, at the tip
/// of the leader and well out from it.
const DOME_SIDE: (f32, f32) = (0.05, 0.5);
/// How the limbs of a dome crowd towards the tip of the stem: below 1 they do.
const CROWDED: f32 = 0.7;
/// How far above the tip of a stem that has `parted` its limbs may arch, in lengths of the
/// stem.
const DOME_RISE: f32 = 0.11;
/// How much of its height the stem of a tree that has `parted` gives up, how far the last of
/// its limbs straightens up over it, and how much of an oak limb's winding its wood has.
const BOLE: f32 = 0.66;
const TAKES_OVER: f32 = 0.75;
const WINDING: f32 = 0.5;
/// How many more joints its limbs have, and how much less they climb than they set out to.
const WINDS: f32 = 1.7;
const WINDS_UP: f32 = 0.25;
/// Half the width of the dome, and how far down its round top reaches, against the height.
const DOME: (f32, f32) = (0.52, 0.5);
/// Half that width over a tree that still has its leader: its limbs end well below the tip.
const YOUNG_DOME: f32 = 0.36;
/// The least and the most of its length that what winds under it grows, to end at it.
const GROWS_ON: (f32, f32) = (0.4, 1.5);
/// How strongly the limb in the middle of the dome turns to its top, joint by joint.
const TO_THE_TOP: f32 = 0.35;
/// How far the side branches of the other limbs crowd towards their ends, and the strings
/// on those branches: below 1 they do.
const OUTWARDS: (f32, f32) = (0.95, 0.88);
/// How much of the way to the top the middle limb grows, how many more branches than
/// another limb it has, and how far these crowd to its end, as [`OUTWARDS`].
const CLOSED: f32 = 0.9;
const CROWNED: f32 = 1.8;
const AT_THE_TOP: f32 = 0.6;
/// How far the cards of a curtain stand off their string, as a share of other cards.
const ALONG_THE_STRING: f32 = 0.08;
/// How far each card of a curtain is turned about its string from the one above, radians.
const TURNED_NEXT: f32 = 1.75;
/// How much closer to a hanging shoot its leaves lie.
const HANG_CLOSE: f32 = 0.55;
/// The radii of a birch's stem, m, from which its foot turns to cork and at which it is all
/// cork.
const CORK_FROM: (f32, f32) = (0.07, 0.155);

/// The part of a twig, from its foot, that carries no leaves.
const TWIG_BARE: f32 = 0.25;
/// A twig among single leaves that is no thicker than this at its end, metres across
/// half of it, is drawn to a point there.
const POINTED: f32 = 0.0015;
/// The share of `branch_angle` by which a sympodial axis turns at a node
/// (`WoodyParams::zigzag` 1).
const ZIGZAG: f32 = 0.35;
/// How many joints a sympodial limb has, against a straight one.
const ZIGZAG_JOINTS: f32 = 1.5;
/// How far round its axis, radians, the turn of a node may stand from straight across
/// the turn before it.
const ZIGZAG_SWING: f32 = 1.0;
/// The share of the cross-section that is left at the blunt tip of a sympodial twig: it
/// ends in a bud scar nearly as thick as its foot.
const STOUT_TIP: f32 = 0.45;
/// How far a raceme or a bunch of pods may hang out of the plumb to find its room: the
/// tangent of five degrees.
const PLUMB: f32 = 0.09;
/// How thick the wood of a sympodial limb may be, metres, where it still carries leaves
/// of its own.
const YOUNG_SHOOT: f32 = 0.008;
/// The radius of such a twig at its foot at least, metres.
const STOUT_TWIG: f32 = 0.002;
/// How far an oak's limb swings aside from the way it goes, for a `gnarl` of 1, how much of
/// that its stem does, how far through a swing (in radians) a joint takes it, at least and at
/// most, how far the side it swings to turns from joint to joint, and how many more joints
/// than another limb it needs for that.
const CROOK: f32 = 0.5;
const CROOKED_STEM: f32 = 0.25;
const CROOK_PACE: (f32, f32) = (0.8, 1.7);
const CROOK_TURN: f32 = 0.5;
const CROOK_JOINTS: f32 = 1.5;
/// How far the last branch of an oak's axis leans from the way the axis went, against the
/// branches before it.
const GOES_ON: f32 = 0.5;
/// How far a twig turns at a bud, against an older axis at a node.
const TWIG_KINK: f32 = 0.5;
/// The share of what the roots can still feed at a fork of an oak that a side branch gets,
/// see `tuft::Habit::sap`. The axis that goes on gets all of it.
const SIDE_SHARE: f32 = 0.9;
/// The part of its reach that one branch of an oak uses up by itself, at most. The branches
/// on it need the rest.
const OWN_WOOD: f32 = 0.7;
/// How many side shoots a limb of an oak bears against `branches`, then a branch of a limb,
/// then the orders after it: the limbs divide again and again, the twigs hardly.
const OAK_FORKS: [f32; 3] = [1.15, 1.0, 0.35];
/// How long the shoots on a limb of an oak are against `branch_length`, then those on a
/// branch of a limb, then those of the orders after it.
const OAK_SHOOTS: [f32; 3] = [0.8, 0.8, 0.9];
/// The length of the first side shoot of an oak's branch against the last. The buds round the
/// end bud make the strongest shoots.
const FIRST_SHOOT: f32 = 0.8;
/// How far the side shoots of an oak's branch lean out against its limbs.
const SIDE_ANGLE: f32 = 0.8;
/// How much of its dip a shoot of an oak keeps that would start downwards.
const DIP: f32 = 0.3;
/// How fast the shade that keeps the lowest limb short (`tuft::Habit::shaded`) wears off up
/// the stem.
const SHADED: f32 = 3.0;
/// How far an oak evens its crown out: 0 leaves every limb as long as it grew, 1 gives all
/// sides the mean reach. No limb gains or loses more than this share of its length.
const EVEN: f32 = 0.8;
const EVENED: f32 = 0.3;
/// The sides of the crown that are held against each other.
const SIDES: usize = 12;
/// How far a leader and the shoots at its end climb, in lengths of the leader, until a pass
/// has found it out.
const CLIMB: f32 = 1.4;
/// How far an oak's leader turns from its lean towards the upright, 0 to 1.
const UPRIGHT: f32 = 0.7;
/// The order from which the branches of a dead limb of an oak have dropped off it: what
/// stands is an antler.
const ANTLER: u32 = 3;
/// The share of its twigs a branch of an oak has to keep: with fewer it dies.
const PAYS: f32 = 0.3;
/// Share of a leaf card that is leaf: the rest of it is see-through.
pub(super) const LEAF_COVER: f32 = 0.6;
/// How far a branch in half shade turns towards the light with every joint.
const PHOTOTROPISM: f32 = 1.0;
/// The shortest and the longest a branch grows for the light it gets, next to one that
/// gets as much as its siblings.
const VIGOUR: (f32, f32) = (0.6, 1.2);
/// The largest share of its twigs a plant sheds for want of light.
const MOST_SHED: f32 = 0.4;
/// The fewest leaves a spur carries where leaves stand singly.
const TUFT: u32 = 4;
/// The leaves to a metre of a bramble's cane, against those to a metre of its side shoots.
const CANE_LEAVES: f32 = 0.5;
/// How high a bramble stands at least, as a share of the length of its longest canes.
const ARCHED: f32 = 0.6;
/// How long the stalk of a berry in a panicle is at the panicle's foot and at its end, in
/// lengths of the panicle.
const PEDICEL: (f32, f32) = (0.14, 0.07);
/// What a stem or limb grew this year, as a share of the plant's height.
const NEW_SHOOT: f32 = 0.24;
/// The ways a string of berries tries to hang clear of the leaves.
const WAYS: u32 = 36;
/// How high in the bush strings of berries and flowers start to thin out, and above what
/// height there are none: a currant bears on wood of two and three years.
const FRUITING: (f32, f32) = (0.55, 0.82);
/// Broken branches draw from a generator of their own, seeded by this and the seed,
/// so that a plant without them draws exactly what it did.
const BROKEN_SEED: u64 = 0x4252_4f4b_454e;
/// What is left of a broken branch: a share of its length, from and to.
const BROKEN_LEFT: (f32, f32) = (0.15, 0.45);
/// How far a broken branch hangs down, radians, at most.
const BROKEN_DROOP: f32 = 0.5;
/// Dead limbs and withered leaves draw from generators of their own, seeded by these
/// and the seed, so that a plant without them draws exactly what it did.
const DEAD_SEED: u64 = 0x4445_4144_4c49;
const WITHERED_SEED: u64 = 0x5749_5448_4552;
/// How much more often than on average a limb dies or a leaf withers at `top` of the
/// crown (0 its foot, 1 its top). An old tree's roots fail first, and what is furthest
/// from them dies back first: the top of the crown thins and the lower limbs stay
/// green. 2.5 t^1.5 averages 1 over the crown.
pub(super) fn dieback(top: f32) -> f32 {
    2.5 * top.clamp(0.0, 1.0).powf(1.5)
}

/// How often a main limb dies, against a smaller one.
const MAIN_LIMB_DEATHS: f32 = 0.4;
/// What dead wood weathers to once its bark has gone.
pub(super) const WEATHERED: Rgb = [0.66, 0.64, 0.6];
/// A dead leaf, brown, and darker at its curled edges; each species' own a little,
/// `DEAD_LEAF_OWN` of the way to its green.
const DEAD_LEAF: Rgb = [0.45, 0.31, 0.15];
const DEAD_LEAF_EDGE: Rgb = [0.3, 0.19, 0.09];
const DEAD_LEAF_OWN: f32 = 0.2;
/// What a withering leaf yellows towards before it browns, `YELLOWING_OWN` of the way
/// from its own green: a birch goes a clear yellow, an oak a duller one, a red maple
/// orange.
const YELLOWING_LEAF: Rgb = [0.8, 0.64, 0.14];
const YELLOWING_EDGE: Rgb = [0.62, 0.4, 0.1];
const YELLOWING_OWN: f32 = 0.75;
/// The share of withered leaves still yellow at the foot of the crown, and at its top:
/// higher up they have gone further.
const STILL_YELLOW: (f32, f32) = (0.6, 0.3);
/// How far a cane turns from its foot to its tip where `WoodyParams::arch` is 1.
const ARCH_TURN: f32 = 2.6;
/// The shortest a young shoot is drawn, as a share of its full length: shorter ones
/// would be leaves on a point.
pub(super) const SHORTEST_SHOOT: f32 = 0.1;
/// A new order of shoots has all the crown's leaves once the shoots are this far
/// out (see `WoodyParams::shoots`). Until then the order comes out: its shoots start
/// one after another and the branches they leave still hold leaves.
pub(super) const HANDED_OVER: f32 = 0.3;
/// The last shoot of a branch starts this far through the handing over.
const SHOOT_STAGGER: f32 = 0.7;
const SHOOT_SEED: u64 = 0x5348_4f4f_5453;

/// How far the trunk of `p` has parted into its limbs, see [`WoodyParams::parted`]: slowly
/// at first and at last.
fn parted(p: &WoodyParams) -> f32 {
    let x = p.parted.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// Whether the plant's last order of branches is coming out (see `HANDED_OVER`). A
/// thicket of canes has none to hand over: its side shoots grow in one summer, out of
/// canes that have lost their leaves. Nor has a curtain: its strings join one by one at their
/// full length, or the tree would stand bare until the new ones had come down.
fn handing_over(p: &WoodyParams) -> bool {
    p.shoots < HANDED_OVER && !(p.leaf_stalk > 0.0 && p.panicle > 0.0) && !hung_with_strings(p)
}

/// Whether the last order of branches is a curtain (see [`WoodyParams::curtain`]).
fn hung_with_strings(p: &WoodyParams) -> bool {
    p.hang > 0.0 && p.curtain > 0.0
}
const LENT_SEED: u64 = 0x4c45_4e54;
const TUFT_SEED: u64 = 0x5455_4654;
const LATE_SEED: u64 = 0x4c41_5445;

/// Which of its buds a branch bears single leaves from.
#[derive(Clone, Copy, PartialEq)]
enum Buds {
    /// A twig's, all along it.
    Twig,
    /// A stem's or a limb's, on what it grew this year. While its last order of shoots
    /// comes out it has this share of them.
    Year(f32),
    /// Those it had as a twig, of which it still holds this share for its shoots.
    Lent(f32),
}

/// The push of a fresh breeze (wind of strength 1, about 10 m/s) on what stands square
/// to it: ½ ρ v² with air at 1.2 kg/m³, N/m².
pub(crate) const WIND_PRESSURE: f32 = 60.0;
/// Drag coefficient of leaves and petals, on their area. A flat plate alone has more
/// than 1. Leaves turn, fold and stream out of the wind (Vogel), and stand behind one
/// another: a whole crown has about 0.3 on its outline at this speed (Mayhead), with
/// several layers of leaf behind every part of that outline.
pub(crate) const LEAF_DRAG: f32 = 0.1;
/// Drag coefficient of wood, on length × thickness: a cylinder, at all angles to the wind.
pub(crate) const WOOD_DRAG: f32 = 0.7;
/// Drag coefficient of a fruit, on its outline: a sphere.
pub(crate) const FRUIT_DRAG: f32 = 0.5;
/// The furthest the wind turns a branch out of its place, radians.
pub(crate) const FURTHEST: f32 = 0.25;
/// How far the tip of a leaf swings on its stalk, as a share of its length.
pub(super) const LEAF_SWING: f32 = 0.15;
/// How fast the wind itself rises and falls where plants stand, Hz. A plant whose own
/// frequency is higher follows the wind; one that is slower swings at its own pace.
pub(crate) const WIND_HZ: f32 = 0.3;

/// What is known about the plant from earlier passes over it.
struct Known<'a> {
    /// The loads of all branches, in the order they are grown. With them, branches sag
    /// and thicken under what they carry and give way to the wind.
    plan: Option<&'a [Load]>,
    /// The shade in the crown: branches turn towards the light.
    canopy: Option<&'a Canopy>,
    /// What becomes of each branch, in the order they are grown.
    fates: Option<&'a [Fate]>,
    /// The furthest any part of the plant swings in wind of strength 1, metres. The
    /// sway weights of the mesh are shares of it. Infinite while it is being found out.
    swing: f32,
    /// Where single leaves on stalks go, once that is known.
    mosaic: Option<&'a Mosaic>,
    /// The wood that leaves in tufts keep clear of, see [`tuft::Habit::wary`].
    wood: Option<&'a tuft::Wood>,
    /// The tops of the oak's stems as an earlier pass found them. In a tree that lost limbs
    /// to a storm they are those of the whole tree, which its leader grew above.
    crests: Option<&'a [Crest]>,
}

/// The top of an oak's stem.
#[derive(Clone, Copy)]
struct Crest {
    /// How high the limbs reach without the leader, metres.
    limbs: f32,
    /// How far the leader and its shoots climb, in lengths of the leader.
    climb: f32,
}

/// What the light a branch gets makes of it.
#[derive(Clone, Copy)]
struct Fate {
    /// Its length, next to what it would be without competition for light.
    vigour: f32,
    /// How much longer or shorter it is for the sake of an even crown, see [`even_out`].
    evened: f32,
    /// The branch died for want of light and fell off.
    shed: bool,
}

/// How often a cut shoot is halved and tried again before it is cut where it fits.
const CUTS: u32 = 10;
/// How far a hedge's leaves turn from pointing out of it to lying along its surface.
const FLATTEN: f32 = 0.8;

/// What one pass over the plant found out.
struct Grown {
    loads: Vec<Load>,
    /// The foliage of every twig, shed or not.
    foliage: Vec<Foliage>,
    /// The buds that can carry a single leaf, and the ends of every stretch of wood: what
    /// a [`Mosaic`] is laid from.
    sites: Vec<Site>,
    wood: Vec<mosaic::Stretch>,
    /// The side shoots that end in a panicle.
    bearers: Vec<Bearer>,
    /// For every branch, the branch it grows from; the stems have none.
    parents: Vec<Option<usize>>,
    /// The furthest any part swings in wind of strength 1, metres.
    swing: f32,
    /// How far the wind pushes the tops of the stems over, metres, on average.
    lean: f32,
    /// The lowest frequency at which a stem swings by itself, Hz.
    hz: f32,
    /// The top of each oak stem.
    crests: Vec<Crest>,
    /// What the length of each branch was multiplied by to even the crown out, on a tree
    /// that has [`even_out`] run on it.
    evened: Vec<f32>,
}

/// A weight and the sum of weight × position, from which the centre of mass follows.
#[derive(Clone, Copy, Default)]
pub(super) struct Weight(pub(super) f32, pub(super) Vec3);

impl Weight {
    pub(super) fn add(&mut self, mass: f32, pos: Vec3) {
        self.0 += mass;
        self.1 += pos * mass;
    }
    pub(super) fn merge(&mut self, other: Weight) {
        self.0 += other.0;
        self.1 += other.1;
    }
}

/// The part a leaf is drawn in and its colours: green, yellowing, or dead and brown.
fn leaf_look(p: &WoodyParams, withered: bool, yellow: bool) -> (&'static str, Rgb, Rgb) {
    match (withered, yellow) {
        (true, true) => (
            "yellowing leaves",
            mix3(p.leaf_color, YELLOWING_LEAF, YELLOWING_OWN),
            mix3(p.leaf_accent, YELLOWING_EDGE, YELLOWING_OWN),
        ),
        (true, false) => (
            "dead leaves",
            mix3(DEAD_LEAF, p.leaf_color, DEAD_LEAF_OWN),
            mix3(DEAD_LEAF_EDGE, p.leaf_accent, DEAD_LEAF_OWN),
        ),
        _ => ("leaves", p.leaf_color, p.leaf_accent),
    }
}

/// The yellow of a leaf that turns late, in the shade of the others, and how much of it.
const LATE_LEAF: Rgb = [0.78, 0.55, 0.07];
const LATE_LEAF_EDGE: Rgb = [0.6, 0.52, 0.1];
const LATE_OWN: f32 = 0.2;

/// How much of the sun a tuft gets for its colour, 0 to 1: more towards the outside of the
/// crown and towards its top.
fn sunned(light: f32, top: f32) -> f32 {
    light.clamp(0.0, 1.0) * 0.55 + top.clamp(0.0, 1.0) * 0.45
}

/// How much of its smooth young skin a stem of this radius still wears, see
/// [`WoodyParams::young_bark`]: 1 all of it, 0 none.
fn skin_youth(p: &WoodyParams, radius: f32) -> f32 {
    let skin = p.young_bark;
    if skin <= 0.0 {
        return 0.0;
    }
    let t = ((radius - skin) / (2.0 * skin)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// The bark of the trunk and of all that is drawn with it: as young as the trunk is
/// thin.
fn trunk_bark(p: &WoodyParams, seed: u32) -> MaterialSpec {
    skin_material(p.bark, p.bark_color, seed, skin_youth(p, p.trunk_radius))
}

/// Whether the fruits of `p` hang from its spurs, see [`WoodyParams::fruit_dimple`].
fn pomes(p: &WoodyParams) -> bool {
    p.fruits && p.fruit_dimple > 0.0 && p.leaf_shape.tufted()
}

fn fruit_material(p: &WoodyParams) -> MaterialSpec {
    let (color, blush) = (p.fruit_color, p.fruit_blush);
    MaterialSpec {
        texture: if pomes(p) {
            TextureSpec::Pome { color, blush }
        } else {
            TextureSpec::Fruit { color, blush }
        },
        roughness: 0.35,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// How hard a branch of `level` is pulled down at `t` along it, see [`WoodyParams::hang`]:
/// a last shoot at once and all along, a limb over its outer half.
fn hanging(p: &WoodyParams, level: u32, t: f32) -> f32 {
    let hang = p.hang.max(0.0);
    if level >= p.levels {
        hang * HANGS
    } else {
        let order = level as f32 / p.levels.max(1) as f32;
        let over = if p.curtain > 0.0 { LADEN } else { ARCH_OVER };
        hang * over * order * t * t
    }
}

/// How hard the end of a limb is pulled down, `t` of the way along it, see
/// [`WoodyParams::upturn`]: `top` is how high in the crown it leaves the stem.
fn arching(p: &WoodyParams, top: f32, t: f32) -> f32 {
    let low = 1.0 - top.clamp(0.0, 1.0);
    (-p.upturn).max(0.0) * low * t * t
}

/// A stretch of stem in one skin, see [`Grower::birch_bands`].
struct Band {
    /// The part it is drawn in, its bark and how young that is.
    skin: (&'static str, BarkStyle, f32),
    path: Vec<TubePoint>,
    rough: Vec<f32>,
}

impl Band {
    fn length(&self) -> f32 {
        let steps = self.path.windows(2);
        steps.map(|w| w[0].pos.distance(w[1].pos)).sum()
    }
}

/// Puts a joint `along` metres up a path that has none there, and returns its number. None
/// if the path is not twice as long as that.
fn split_at(path: &mut Vec<TubePoint>, rough: &mut Vec<f32>, along: f32) -> Option<usize> {
    let whole: f32 = path.windows(2).map(|w| w[0].pos.distance(w[1].pos)).sum();
    if whole < along * 2.0 {
        return None;
    }
    let mut left = along;
    for i in 1..path.len() {
        let (a, c) = (path[i - 1], path[i]);
        let step = a.pos.distance(c.pos);
        if left < step {
            let k = left / step.max(1e-6);
            let joint = TubePoint {
                pos: a.pos.lerp(c.pos, k),
                radius: a.radius + (c.radius - a.radius) * k,
                sway: a.sway + (c.sway - a.sway) * k,
                limb: a.limb.lerp(c.limb, k),
            };
            path.insert(i, joint);
            if rough.len() >= path.len() - 1 {
                rough.insert(i, rough[i - 1] + (rough[i] - rough[i - 1]) * k);
            }
            return Some(i);
        }
        left -= step;
    }
    None
}

struct Grower<'a> {
    p: &'a WoodyParams,
    detail: f32,
    seed: u32,
    out: &'a mut Builder,
    /// Leaves are shaded as if they faced away from here, which rounds the crown.
    crown_centre: Vec3,
    /// Bark texture repeats per metre along a branch.
    bark_v: f32,
    known: Known<'a>,
    /// The loads measured in this pass.
    loads: Vec<Load>,
    foliage: Vec<Foliage>,
    sites: Vec<Site>,
    wood: Vec<mosaic::Stretch>,
    bearers: Vec<Bearer>,
    /// How the blades of single leaves are cut at this level of detail, those of three
    /// leaflets, and those of a tuft in the shade.
    relief: Relief,
    three: Relief,
    shaded: Relief,
    /// The furthest any part swings, metres.
    swing: f32,
    /// How far the top of each stem is pushed over, metres, and how fast it swings, Hz.
    stems: Vec<(f32, f32)>,
    parents: Vec<Option<usize>>,
    /// How many of the branches being grown right now are left out of the plant.
    muted: u32,
    /// How many of those it was from the start: a pass that only measures builds nothing.
    unseen: u32,
    /// How many of them are left out because they grew from a broken branch: their
    /// leaves shade nothing.
    broken: u32,
    /// The body a hedge is clipped to, if it is clipped.
    shears: Option<Shears>,
    /// How many of the branches being grown right now the plant has shed. The rest of
    /// `muted` is there and left out of this level of detail.
    gone: u32,
    /// The top of each oak stem.
    crests: Vec<Crest>,
    /// What the dome over the stem being grown falls away from.
    summit: Vec3,
    /// Where the leaves of a plant that bears them in tufts lie.
    tufts: Tufts,
    near: Vec<Kite>,
}

struct Branch {
    start: Vec3,
    dir: Vec3,
    length: f32,
    /// Radius of the wood at the foot, without bark.
    radius: f32,
    /// The thickest the branch may grow to carry its load: a little thinner than what
    /// it grows from.
    max_radius: f32,
    level: u32,
    /// How far the place it grows from swings in wind of strength 1, metres.
    sway: f32,
    /// How far that place turns, radians.
    tilt: f32,
    /// The limbs between that place and the ground, see [`Limb`].
    limb: Limb,
    /// Wind phase, shared by everything that grows from the same limb.
    phase: f32,
    v_start: f32,
    /// The branch this one grows from.
    parent: Option<usize>,
    /// How thick that branch is where this one leaves it, bark included; a stem grows
    /// from nothing and has no such limit.
    collar: f32,
    /// The length it would have if no branch answered to light. Which branches there
    /// are is decided by it, so that every pass grows the same ones.
    nominal: f32,
    /// Broken off: a stub with nothing growing from it.
    broken: bool,
    /// Dead, or growing from a dead limb: grey wood with nothing green on it.
    dead: bool,
    /// How high in the crown it grows, 0 at the lowest limb and 1 at the top, by where
    /// its limb leaves the stem; the same in every pass, bent or not.
    top: f32,
    /// How far a young twig has grown, 0 to 1 (see `WoodyParams::shoots`).
    shoot: f32,
    /// The axis a stem arches over about, as long as the turn it makes from its foot to
    /// its tip, radians (see `WoodyParams::arch`). Zero for all but an arching bush's.
    arch: Vec3,
    /// A cane of this year: leaves all along it and no side shoots.
    cane: bool,
    /// The share of its leaves a shoot bears while its order comes out, 0 to 1: the
    /// branch it grows from holds the rest (see `HANDED_OVER`).
    leaves: f32,
    /// What decides whether a share of the leaves is rounded up or down, 0 to 1, the
    /// twig's own: the twigs of a crown then gain their leaves one after another.
    dither: f32,
    /// How far the roots can still feed wood from its foot on, metres; no end to it for a
    /// plant that is not an oak.
    reach: f32,
    /// The limb that takes over from a trunk that parts, see [`WoodyParams::parted`].
    crowns: bool,
}

/// What the passes that only measure found out about a plant: all its last pass, the one
/// that draws it, has to know.
struct Study {
    canopy: Option<Canopy>,
    fates: Option<Vec<Fate>>,
    loads: Vec<Load>,
    /// See [`Known::swing`].
    swing: f32,
    mosaic: Option<Mosaic>,
    wood: Option<tuft::Wood>,
    crests: Option<Vec<Crest>>,
    /// See [`Grown::evened`].
    evened: Vec<f32>,
}

/// What a [`Study`] was made of.
#[derive(PartialEq)]
struct Asked {
    params: WoodyParams,
    detail: f32,
    seed: u32,
    rng: Rng,
}

thread_local! {
    /// The study this thread made last, see [`studied`].
    static STUDIED: std::cell::RefCell<Option<(Asked, Rc<Study>)>> =
        const { std::cell::RefCell::new(None) };
}

/// [`study`], or the last one this thread made if it was of the same plant. Measuring
/// takes six to eight passes where drawing takes one, and every level of detail of a plant
/// is measured whole: they all ask for the same study.
fn studied(p: &WoodyParams, detail: f32, seed: u32, rng: &Rng) -> Rc<Study> {
    let asked = Asked {
        params: p.clone(),
        detail,
        seed,
        rng: rng.clone(),
    };
    let last = STUDIED.with_borrow(|last| {
        let (of, study) = last.as_ref()?;
        (*of == asked).then(|| study.clone())
    });
    last.unwrap_or_else(|| {
        let study = Rc::new(study(p, detail, seed, rng));
        STUDIED.set(Some((asked, study.clone())));
        study
    })
}

pub(crate) fn build(
    p: &WoodyParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let (grown, study) = raise(p, detail, seed, rng, out);
    // In metres here; `grow` turns both into shares of the plant's height.
    WindResponse {
        bend: grown.lean,
        sway: study.swing,
        flutter: if p.stems > 1 { 0.008 } else { 0.012 },
        rate: (grown.hz / WIND_HZ).clamp(0.3, 1.0),
        limbs: true,
    }
}

/// Grows the plant: measures it, then draws it. Returns what the last pass found out and
/// what it was told.
fn raise(
    p: &WoodyParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> (Grown, Rc<Study>) {
    let study = studied(p, detail, seed, rng);
    let known = Known {
        plan: Some(&study.loads),
        canopy: study.canopy.as_ref(),
        fates: study.fates.as_deref(),
        swing: study.swing,
        mosaic: study.mosaic.as_ref(),
        wood: study.wood.as_ref(),
        crests: study.crests.as_deref(),
    };
    let grown = pass(p, detail, seed, rng, out, known, 0);
    let evened = study.evened.clone();
    (Grown { evened, ..grown }, study)
}

/// Grows the plant pass by pass without drawing it. A level of detail has no say in what
/// comes out: every pass here grows the whole plant.
fn study(p: &WoodyParams, detail: f32, seed: u32, rng: &Rng) -> Study {
    // Light first. Grow the plant once to see where its foliage would be and how it
    // shades itself; branches then grow by the light they get and turn towards it.
    // Grow it again that way to see which twigs are still left in the dark: those are
    // shed. Every pass draws the same random numbers, so it is the same plant each time.
    let throwaway = |known: Known| {
        let mut scrap = Builder::default();
        scrap.mute(true);
        pass(p, detail, seed, &mut rng.clone(), &mut scrap, known, 1)
    };
    let whole = (p.leaf_shape.tufted() && p.broken > 0.0).then(|| {
        let whole = WoodyParams {
            broken: 0.0,
            ..p.clone()
        };
        let mut scrap = Builder::default();
        scrap.mute(true);
        raise(&whole, detail, seed, &mut rng.clone(), &mut scrap).0
    });
    let (mut crests, mut evened) = match whole {
        Some(whole) => (Some(whole.crests), whole.evened),
        None => (None, Vec::new()),
    };
    let mut canopy = None;
    let mut fates = None;
    if p.light > 0.0 || p.shed > 0.0 {
        let first = throwaway(Known {
            plan: None,
            canopy: None,
            fates: None,
            swing: f32::INFINITY,
            mosaic: None,
            wood: None,
            crests: crests.as_deref(),
        });
        let shade = Canopy::new(&first.foliage, |_| false);
        if p.broken <= 0.0 {
            crests = Some(first.crests.clone());
        }
        let mut decided = vigour(p, &first, &shade);
        let second = throwaway(Known {
            plan: None,
            canopy: Some(&shade),
            fates: Some(&decided),
            swing: f32::INFINITY,
            mosaic: None,
            wood: None,
            crests: crests.as_deref(),
        });
        shed(p, &second, &mut decided);
        if p.broken <= 0.0 {
            if p.leaf_shape.tufted() || p.apical > 0.0 {
                evened = even_out(&second);
            }
            crests = Some(second.crests);
        }
        for (fate, by) in decided.iter_mut().zip(&evened) {
            fate.evened = *by;
        }
        // The evened limbs end elsewhere, and the leader goes by where they end.
        if p.leaf_shape.tufted() && p.broken <= 0.0 {
            let third = throwaway(Known {
                plan: None,
                canopy: Some(&shade),
                fates: Some(&decided),
                swing: f32::INFINITY,
                mosaic: None,
                wood: None,
                crests: crests.as_deref(),
            });
            crests = Some(third.crests);
        }
        canopy = Some(shade);
        fates = Some(decided);
    }
    let known = |plan, swing| Known {
        plan,
        canopy: canopy.as_ref(),
        fates: fates.as_deref(),
        swing,
        mosaic: None,
        wood: None,
        crests: crests.as_deref(),
    };

    // Then weight. Grow the plant three more times: once to see how it forks, which
    // decides how thick every branch is; once more to weigh every branch with what it
    // carries, and to see how far the wind moves it; and a last time with the branches
    // answering to that weight.
    let forks = throwaway(known(None, f32::INFINITY));
    let weighed = throwaway(known(Some(&forks.loads[..]), f32::INFINITY));
    // Sway weights are shares of the widest swing; a little room is left, since the
    // branches of the last pass hang a little differently.
    let swing = (weighed.swing * 1.25).max(1e-4);
    // Slender young shoots sink under their leaves, and their leader ends lower than the
    // light passes saw, which grew it without weight.
    let limber = p.leaf_shape.tufted() && tuft::Habit::of(p.leaf_shape).limber;
    let sunk = (limber && p.broken <= 0.0).then(|| weighed.crests.clone());
    let heavy = || Known {
        crests: sunk.as_deref().or(crests.as_deref()),
        ..known(Some(&weighed.loads[..]), swing)
    };
    // Single leaves look for their light among all the others, so every bud has to be
    // where it will be first: the last pass is grown once before, for the buds alone.
    let panicles = p.panicle > 0.0;
    // A plant that sheds what is shaded has its leaves placed even when it is drawn
    // without them: its bare twigs are told by them, see `sheds_bare`. So has one with
    // heads or candles at its twig ends, which the twigs bear that keep a leaf.
    let placed = p.leaves || sheds_bare(p) || corymbs(p) || candles(p);
    let mosaic = (p.leaf_stalk > 0.0 && (placed || panicles)).then(|| {
        let grown = throwaway(heavy());
        let sites = if placed { &grown.sites[..] } else { &[] };
        let relief = relief_of(p, Cut::Full);
        let habit = Habit {
            leaf: p.leaf_size,
            stalk: p.leaf_stalk,
            three: Rc::new(relief.of_three()),
            relief: Rc::new(relief),
            amount: p.leaf_relief,
            aspect: leaf_card_aspect(p.leaf_shape, 1),
            droop: p.leaf_droop,
            outline: p.leaf_shape.outline(),
            outline_three: p.leaf_shape.outline_three(),
            area: leaf_card_aspect(p.leaf_shape, 1) * LEAF_COVER,
            stance: if p.panicle > 0.0 {
                mosaic::MOUND
            } else if p.stems <= 1 {
                mosaic::CROWN
            } else {
                mosaic::BUSH
            },
            // Where a twig would be shed for want of light, no leaf is grown either.
            darkest: mosaic::DARKEST.max(p.shed),
            fine: matches!(p.leaf_shape, crate::texture::LeafShape::PinnateRound),
            seed,
        };
        Mosaic::lay(&habit, sites, &grown.wood, &grown.bearers)
    });
    let wary = p.leaf_shape.tufted() && tuft::Habit::of(p.leaf_shape).wary;
    let wood = (wary && (p.leaves || pomes(p))).then(|| tuft::Wood::new(throwaway(heavy()).wood));
    Study {
        loads: weighed.loads,
        swing,
        mosaic,
        wood,
        crests: sunk.or(crests),
        evened,
        canopy,
        fates,
    }
}

fn pass(
    p: &WoodyParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
    known: Known,
    muted: u32,
) -> Grown {
    let stems = p.stems.max(1);
    let bushy = stems > 1;
    let crown_centre = Vec3::Y
        * p.height
        * if bushy {
            0.5
        } else {
            (p.branch_start + 1.0) * 0.5
        };
    // A whole blade is thirty pixels long where the first of the lower levels takes over,
    // and a few pixels where the next one does.
    let cut = if out.is_full() {
        Cut::Full
    } else if out.smallest() > 0.15 {
        Cut::Folded
    } else {
        Cut::Flat
    };
    let relief = relief_of(p, cut);
    let mut grower = Grower {
        p,
        three: relief.of_three(),
        shaded: relief_of(p, Cut::Flat),
        relief,
        detail,
        seed,
        out,
        crown_centre,
        // One tile of bark is about as tall as the trunk is around.
        bark_v: 1.0 / (TAU * p.trunk_radius).max(0.05),
        known,
        loads: Vec::new(),
        foliage: Vec::new(),
        sites: Vec::new(),
        wood: Vec::new(),
        bearers: Vec::new(),
        swing: 0.0,
        stems: Vec::new(),
        parents: Vec::new(),
        muted,
        unseen: muted,
        broken: 0,
        shears: Shears::new(&p.clip, p.height, p.leaf_size, p.leaves),
        gone: 0,
        crests: Vec::new(),
        summit: Vec3::ZERO,
        tufts: Tufts::new(p.leaf_size),
        near: Vec::new(),
    };
    let shears = grower.shears;
    for s in 0..stems {
        let mut r = rng.fork();
        let (start, dir, length) = if let Some(shears) = &shears {
            // A hedge is a row: its stems are planted along it, and lean every way.
            let a = s as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            let mut lean = p.stem_spread.to_radians() * r.range(0.45, 1.0);
            // The row ends a little inside the ends of the hedge: a stem planted on
            // its edge would be cut back at once, and its limbs would leave it at the
            // ground.
            let row = (shears.length() * 0.5 - shears.room()).max(0.0);
            let gap = row * 2.0 / stems as f32;
            let foot = shears.keep_in(Vec3::new(
                (-row + (s as f32 + 0.5 + 0.25 * a.sin()) * gap).clamp(-row, row),
                0.0,
                a.cos() * shears.width() * 0.1,
            ));
            // So would a stem leaning out of a side or an end: each leans only so far
            // that it stays inside up to where the top's own margin begins (tested
            // higher, the top itself rules every lean out).
            let reach = (p.height - shears.room() * 2.0).max(p.height * 0.5);
            let mut dir = Vec3::Y * lean.cos() + outward * lean.sin();
            for _ in 0..8 {
                if shears.holds_by(foot + dir * reach, shears.room() * 0.5) {
                    break;
                }
                lean *= 0.6;
                dir = Vec3::Y * lean.cos() + outward * lean.sin();
            }
            // They grow on past its top, and are cut there.
            (foot, dir, p.height * r.range(0.7, 1.0) * OVERSHOOT)
        } else if bushy && p.panicle > 0.0 {
            cane(p, s, stems, &mut r)
        } else if bushy {
            let a = s as f32 * GOLDEN_ANGLE + r.signed() * 0.3;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            // The first stem stands in the middle; the others lean apart.
            let lean = if s == 0 {
                0.0
            } else {
                p.stem_spread.to_radians() * r.range(0.45, 1.0)
            };
            let dir = Vec3::Y * lean.cos() + outward * lean.sin();
            (
                outward * p.trunk_radius * 2.0 * (s.min(1) as f32),
                dir,
                // An arching bush is canes of every age, short ones under long ones.
                p.height * r.range(if p.arch > 0.0 { 0.4 } else { 0.7 }, 1.0),
            )
        } else {
            let lean = r.unit_vec3() * 0.04 * p.gnarl * (1.0 - p.leader.clamp(0.0, 1.0));
            let bole = 1.0 - BOLE * parted(p);
            (
                Vec3::ZERO,
                (Vec3::Y + lean).normalize(),
                p.height * STEM * bole,
            )
        };
        // A cane arches over the way it leans, some further than others.
        let arch = if bushy && p.arch > 0.0 {
            let a = s as f32 * GOLDEN_ANGLE;
            let over = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::new(a.cos(), 0.0, a.sin()));
            Vec3::Y.cross(over) * p.arch * ARCH_TURN * r.range(0.6, 1.1)
        } else {
            Vec3::ZERO
        };
        let branch = Branch {
            start,
            dir,
            length,
            arch,
            radius: p.trunk_radius * if bushy { r.range(0.7, 1.0) } else { 1.0 },
            max_radius: f32::INFINITY,
            level: 0,
            sway: 0.0,
            tilt: 0.0,
            limb: Limb::ZERO,
            phase: r.f32(),
            v_start: 0.0,
            parent: None,
            collar: f32::INFINITY,
            nominal: if parted(p) > 0.0 {
                p.height * STEM
            } else {
                length
            },
            broken: false,
            dead: false,
            top: 1.0,
            shoot: 1.0,
            cane: p.panicle > 0.0 && s % 2 == 0,
            crowns: false,
            leaves: 1.0,
            dither: 0.0,
            reach: if p.leaf_shape.tufted() {
                p.height * tuft::Habit::of(p.leaf_shape).sap
            } else if p.apical > 0.0 {
                length.max(p.height * STEM * parted(p).ceil()) / p.apical
            } else {
                f32::INFINITY
            },
        };
        grower.grow(&branch, &mut r);
    }
    let count = grower.stems.len().max(1) as f32;
    Grown {
        loads: grower.loads,
        foliage: grower.foliage,
        sites: grower.sites,
        wood: grower.wood,
        bearers: grower.bearers,
        parents: grower.parents,
        swing: grower.swing,
        crests: grower.crests,
        evened: Vec::new(),
        lean: grower.stems.iter().map(|s| s.0).sum::<f32>() / count,
        hz: grower
            .stems
            .iter()
            .map(|s| s.1)
            .fold(f32::INFINITY, f32::min),
    }
}

/// Where cane `s` of a thicket of `stems` starts, which way and how long it is. A thicket has
/// many roots, for canes strike where their tips touch down. Two canes in four are long,
/// rise on the far side and arch over its middle. The others start further out and lie
/// lower, long and short, and hide the feet of all.
fn cane(p: &WoodyParams, s: u32, stems: u32, r: &mut Rng) -> (Vec3, Vec3, f32) {
    let over = (s / 2).is_multiple_of(2);
    // The canes of each kind share out the circle.
    let number = (s / 4 * 2 + s % 2) as f32 + if over { 0.0 } else { 0.5 };
    let a = number * GOLDEN_ANGLE + r.signed() * 0.25;
    let outward = Vec3::new(a.cos(), 0.0, a.sin());
    let out = s as f32 / stems as f32;
    // The foot and the length are shares of `height`, the lean is one of `stem_spread`.
    let (foot, lean, long) = if over {
        let long = r.range(0.85, 1.05);
        (-0.22 * r.range(0.4, 1.3), 0.3 + 0.8 * out, long)
    } else {
        let long = (0.85 - 0.3 * out) * r.range(0.4, 1.0);
        (0.3 * out.sqrt(), 0.45 + 0.8 * out, long)
    };
    let lean = p.stem_spread.to_radians() * lean * r.range(0.8, 1.2);
    let dir = Vec3::Y * lean.cos() + outward * lean.sin();
    // Cut off below the ground, or a leaning cane would show its end.
    let start = outward * p.height * foot - dir * p.trunk_radius * 3.0;
    (start, dir, p.height * long)
}

impl Grower<'_> {
    /// The sway weight of a part that swings `metres` far in wind of strength 1.
    fn sway(&self, metres: f32) -> f32 {
        (metres / self.known.swing.max(1e-6)).clamp(0.0, 1.0)
    }

    /// How high the foliage from number `from` on reaches, metres.
    fn highest(&self, from: usize) -> f32 {
        self.foliage[from..]
            .iter()
            .fold(f32::NEG_INFINITY, |top, f| top.max(f.pos.y))
    }

    /// Grows a branch and everything on it, and returns what it all weighs and what
    /// the wind gets hold of: drag area in place of weight.
    fn grow(&mut self, b: &Branch, r: &mut Rng) -> (Weight, Weight) {
        let p = self.p;
        let index = self.loads.len();
        let grown_before = self.foliage.len();
        self.loads.push(Load::default());
        self.parents.push(b.parent);
        // What the branch carries besides leaves draws from generators of its own, so
        // that a plant with none of it is grown from the same numbers as ever.
        let mut dice = p.organs.any().then(|| organs::Dice::new(self.seed, index));
        let load = self.known.plan.and_then(|plan| plan.get(index).cloned());
        // Strength: the bending stress at the foot of a round branch is 4M / (π r³).
        // The branch is at least thick enough to keep that below what the wood
        // withstands.
        let foot = match &load {
            Some(load) => {
                let needed = p.wood.radius_for(GRAVITY * load.mass * load.reach);
                b.radius.max(needed.min(b.max_radius))
            }
            None => b.radius,
        };
        let taper = load.as_ref().and_then(|load| {
            if load.forks.is_empty() {
                // A twig loses its leaves evenly from where they start to its tip.
                let stout = p.zigzag > 0.0 || p.leaf_shape.tufted();
                let tip = if stout { STOUT_TIP } else { TIP_SHARE };
                (load.pipes > 0.0).then(|| Taper::even(TWIG_BARE, tip))
            } else {
                // An oak's axis goes on as its last branch, no thicker at its end than that.
                let end = if p.leaf_shape.tufted() {
                    TIP_SHARE * 0.1
                } else {
                    TIP_SHARE
                };
                Taper::forked(&load.forks, end)
            }
        });
        let last_level = b.level >= p.levels;
        let parted = parted(p);
        let arched = b.arch != Vec3::ZERO;
        let caned = p.panicle > 0.0;
        let mut segments = if arched {
            let joints = if caned { 16.0 } else { 12.0 };
            detailed(joints, self.detail, if caned { 10 } else { 6 })
        } else {
            let stretch = match p.leaf_stalk > 0.0 {
                true if p.cyme > 0.0 => 2.5,
                true => 2.0,
                false => 1.5,
            };
            // A sympodial limb winds: it has a node every metre or so.
            let winding = if p.zigzag > 0.0 && b.level + 2 < p.levels {
                ZIGZAG_JOINTS
            } else if p.leaf_shape.tufted() && b.level + 2 < p.levels {
                CROOK_JOINTS
            } else if b.level == 1 && !last_level {
                1.0 + (WINDS - 1.0) * parted
            } else {
                1.0
            };
            let joints = (8.0 - stretch * b.level as f32).max(3.0) * winding;
            detailed(joints, self.detail, 2)
        };
        if last_level && (p.corymb > 0.0 || p.raceme > 0.0 || p.candle > 0.0) {
            // A rowan's last twigs are short spurs, a hand or two long: one bend is all
            // that shows of them among their leaves. A black locust's kink at a bud, and
            // a horse chestnut's turn up once.
            segments = segments.min(2);
        }
        if last_level && p.leaf_shape.tufted() {
            // Its tufts hide all but one bend of a twig, and a twig so short that it only
            // bears the one on its end has none.
            segments = segments.min(if self.leaf_nodes(b) > 1 { 2 } else { 1 });
        }
        // The strings hide all but one bend of the shoots they hang from, which then takes
        // all the turning of three.
        let bends = if !last_level && b.level > 2 && parted > 0.0 {
            segments = segments.min(2);
            1.0 + 0.8 * parted
        } else {
            1.0
        };
        if last_level && p.hang > 0.0 {
            // One bend over the side and one plumb line are all a hanging shoot shows.
            segments = segments.min(if p.curtain > 0.0 { 2 } else { 3 });
        }
        if last_level && p.leaf_stalk <= 0.0 {
            // Leaves, blossoms and fruits sit in pairs at the joints of their twig: wind
            // bends a twig joint by joint, and anything fixed between two joints would
            // come off it.
            // The long strings of a curtain are nearly straight, and there are many.
            let to_a_joint = if p.hang > 0.0 && p.curtain > 0.0 {
                4
            } else {
                2
            };
            segments = segments.max(self.leaf_nodes(b).div_ceil(to_a_joint));
        }
        let sides = (10.0 - 2.5 * b.level as f32).max(3.0);
        // Where every leaf is built the thin wood between them has to cost less.
        let sides = if p.leaf_stalk > 0.0 && b.level > 0 {
            if self.out.is_full() && p.bark == BarkStyle::Winged {
                // Its twigs are square.
                4.0
            } else if self.out.is_full() {
                5.0 - (b.level as f32).min(2.0)
            } else {
                3.0
            }
        } else {
            sides
        };
        // A cane has five edges.
        let sides = if caned && b.level == 0 && self.out.is_full() {
            5.0
        } else {
            sides
        };
        // So has what a curtain of hanging shoots grows from.
        let sides = if p.hang > 0.0 && b.level > 1 {
            // A string of a curtain is thinner than a pencil.
            let string = last_level && p.curtain > 0.0;
            sides.min(if string || (parted > 0.0 && b.level > 2) {
                3.0
            } else {
                4.0
            })
        } else {
            sides
        };
        let sides = detailed(sides, self.detail, 3);
        let bushy = p.stems > 1;

        // A sympodial axis turns at every node, to one side and then to the other. Which
        // way it turned there, and by how much, for the branches that leave the node.
        let zigzag = if arched || b.cane {
            0.0
        } else {
            p.zigzag.max(0.0)
        };
        let floor = p.height * 0.03
            + if p.hang > 0.0 && p.curtain > 0.0 {
                CLEAR_OF_THE_GROUND
            } else if p.leaves {
                p.leaf_size * (0.3 + p.leaf_droop * 0.6).min(1.0)
            } else {
                0.0
            };
        // Walk the branch: it wanders, and turns towards (or away from) the sky. Every
        // walk draws the same numbers, however long the branch.
        let walk = |length: f32, r: &mut Rng| {
            // More joints, each of them turned less.
            let finer = if b.level == 1 && !last_level {
                1.0 + (WINDS - 1.0) * parted
            } else {
                1.0
            };
            let mut dir = b.dir;
            let mut pos = b.start;
            let mut path = Vec::with_capacity(segments as usize + 1);
            let mut dirs = Vec::with_capacity(segments as usize + 1);
            let mut wood = Vec::with_capacity(segments as usize + 1);
            let step = length / segments as f32;
            let mut kinks = vec![(Vec3::ZERO, 0.0f32); segments as usize + 1];
            let mut turned = Vec3::ZERO;
            let (mut aside, mut swung) = (Vec3::ZERO, 0.0f32);
            for i in 0..=segments {
                let t = i as f32 / segments as f32;
                let mut radius = foot
                    * match &taper {
                        // A broken branch ends where it broke, nearly as thick as it was.
                        _ if b.broken => 1.0 - 0.3 * t,
                        // A sympodial axis ends in its last fork, as thick as that needs.
                        Some(taper) if (zigzag > 0.0 || p.leaf_shape.tufted()) && !last_level => {
                            taper.radius(t.min(0.999))
                        }
                        Some(taper) => taper.radius(t),
                        None => (1.0 - t).powf(0.75).max(0.08),
                    };
                if b.level == 0 && !bushy {
                    // Root flare.
                    radius *= 1.0 + 0.7 * (-t * 14.0).exp();
                }
                path.push(TubePoint {
                    pos,
                    radius,
                    sway: 0.0,
                    limb: Limb::ZERO,
                });
                dirs.push(dir);
                wood.push(radius);
                if zigzag > 0.0 && i > 0 && i < segments {
                    // Away from where it turned last, give or take.
                    let from = (-turned).reject_from_normalized(dir).normalize_or_zero();
                    let from = if from == Vec3::ZERO {
                        Quat::from_axis_angle(dir, r.f32() * TAU) * dir.any_orthonormal_vector()
                    } else {
                        Quat::from_axis_angle(dir, r.signed() * ZIGZAG_SWING) * from
                    };
                    // A stem turns less the straighter its leader grows.
                    // A twig kinks a little at each bud; the elbows come with the years.
                    let stiff = if b.level == 0 {
                        1.0 - p.leader.clamp(0.0, 1.0)
                    } else if last_level {
                        TWIG_KINK
                    } else {
                        1.0
                    };
                    let turn =
                        zigzag * ZIGZAG * p.branch_angle.to_radians() * r.range(0.6, 1.2) * stiff;
                    kinks[i as usize] = (from, turn);
                    turned = from;
                    dir = (dir * turn.cos() + from * turn.sin()).normalize_or(dir);
                }
                let wander = r.unit_vec3()
                    * p.gnarl
                    * if b.level == 0 {
                        0.12 * (1.0 - p.leader.clamp(0.0, 1.0))
                    } else {
                        0.3
                    };
                let tropism = if arched {
                    Vec3::ZERO
                } else if b.level == 0 {
                    Vec3::Y * 0.12
                } else {
                    // Weeping trees hold their limbs up and let the twigs hang.
                    let weep = if p.upward < 0.0 {
                        (b.level as f32 / p.levels.max(1) as f32).powi(2)
                    } else {
                        1.0
                    };
                    // The ends of the outer branches turn up to the light, see `upturn`.
                    let outer = (b.level as f32 / p.levels.max(1) as f32).powi(2);
                    Vec3::Y * p.upward * (0.22 + 0.1 * b.level as f32) * weep
                        + Vec3::Y * p.upturn.max(0.0) * outer * t * t
                        - Vec3::Y * hanging(p, b.level, t)
                        - Vec3::Y * arching(p, b.top, t)
                };
                // Towards the light: away from the shade of the rest of the crown.
                let light = match self.known.canopy {
                    Some(canopy) if b.level > 0 => canopy.brighter(pos) * p.light * PHOTOTROPISM,
                    _ => Vec3::ZERO,
                };
                // The limb in the middle of a dome keeps to its top, however it winds.
                let middle = if b.crowns {
                    (self.summit - pos).normalize_or(Vec3::Y) * TO_THE_TOP * parted
                } else {
                    Vec3::ZERO
                };
                dir = (dir + wander / finer + tropism * bends + light / finer + middle)
                    .normalize_or(dir);
                if arched {
                    // Stiff at its foot, a cane stands nearly straight and then bends more and
                    // more towards its thin tip. A bramble's is limp and bends from the foot on.
                    let bend = if caned { 2.0 * t } else { 3.0 * t * t };
                    let turn = b.arch * (bend / segments as f32);
                    dir = Quat::from_scaled_axis(turn) * dir;
                }
                // Sag: the weight further out bends the branch down. The curvature of a
                // beam is M / (E I), with I = π r⁴ / 4 for a round one; a branch that
                // already hangs straight down is not bent any further.
                if let Some(load) = &load {
                    let level_part = Vec2::new(dir.x, dir.z).length();
                    let moment = GRAVITY * load.mass * load.arm * level_part * (1.0 - t).powi(3);
                    dir = p.wood.sag(dir, moment, radius, step);
                }
                // Hanging branches trail above the ground instead of diving into it.
                if (b.level > 0 || arched) && dir.y < 0.0 && pos.y + dir.y * step < floor {
                    dir.y = ((floor - pos.y) / step).clamp(dir.y, 0.0);
                    if p.curtain > 0.0 {
                        // Turned level, or a steep limb would still go under the ground.
                        let level = Vec2::new(dir.x, dir.z).normalize_or(Vec2::X)
                            * (1.0 - dir.y * dir.y).sqrt();
                        dir = Vec3::new(level.x, dir.y, level.y);
                    }
                    dir = dir.normalize_or(Vec3::X);
                }
                // An oak's limb loses its end bud time and again, and a side bud goes on:
                // it snakes to and fro about the way it is going, and gets there.
                let ahead = if (p.leaf_shape.tufted() || parted > 0.0) && !last_level {
                    let from = aside.reject_from_normalized(dir).normalize_or_zero();
                    let from = if from == Vec3::ZERO {
                        perpendicular(dir)
                    } else {
                        from
                    };
                    let turn = if i == 0 { TAU } else { CROOK_TURN };
                    aside = Quat::from_axis_angle(dir, r.signed() * turn) * from;
                    let stiff = if b.level == 0 { CROOKED_STEM } else { 1.0 };
                    let own = if p.leaf_shape.tufted() {
                        1.0
                    } else {
                        WINDING * parted
                    };
                    let crook = CROOK * p.gnarl * stiff * own * swung.sin();
                    swung += r.range(CROOK_PACE.0, CROOK_PACE.1);
                    let mut ahead = (dir + aside * crook).normalize_or(dir);
                    if b.level > 0 && ahead.y < 0.0 && pos.y + ahead.y * step < floor {
                        ahead.y = ((floor - pos.y) / step).clamp(ahead.y, 0.0);
                        ahead = ahead.normalize_or(dir);
                    }
                    ahead
                } else {
                    dir
                };
                pos += ahead * step;
            }
            (path, dirs, wood, kinks)
        };
        // A hedge is cut back: the branch ends where it would leave the clipped body.
        // What grows from it is as long as it would have been, and is cut in turn.
        let length = match &self.shears {
            Some(shears) => {
                let fits = |length: f32| {
                    let (path, ..) = walk(length, &mut r.clone());
                    path.iter().skip(1).all(|point| shears.holds(point.pos))
                };
                if fits(b.length) {
                    b.length
                } else {
                    let (mut lo, mut hi) = (0.0f32, b.length);
                    for _ in 0..CUTS {
                        let mid = (lo + hi) * 0.5;
                        if fits(mid) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    // Never so short that it ends inside the wood it leaves.
                    let stub = if b.collar.is_finite() {
                        SHORTEST_CUT.max(b.collar * 3.0)
                    } else {
                        SHORTEST_CUT
                    };
                    lo.max(stub.min(b.length))
                }
            }
            // A limb that winds ends up elsewhere than it set out for: what grows under a dome
            // ends where its own way meets the dome, and a limb grows on until it does.
            None if parted > 0.0 && p.curtain > 0.0 && b.level > 0 && !last_level => {
                let within = |length: f32| {
                    let (path, ..) = walk(length, &mut r.clone());
                    path.iter().skip(1).all(|point| self.in_dome(point.pos))
                };
                let most = b.length * if b.level == 1 { GROWS_ON.1 } else { 1.0 };
                let fits = if within(most) {
                    most
                } else {
                    let (mut lo, mut hi) = (b.length * GROWS_ON.0, most);
                    for _ in 0..CUTS {
                        let mid = (lo + hi) * 0.5;
                        if within(mid) {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    lo
                };
                // What grows from the end of the one in the middle closes the dome.
                let fits = if b.crowns { fits * CLOSED } else { fits };
                b.length + (fits - b.length) * parted
            }
            None => b.length,
        };
        let (mut path, dirs, wood, kinks) = walk(length, r);
        // Which way the axis turned last: `kinks` holds its turns joint by joint.
        let turned = kinks[segments as usize - 1].0;
        let step = length / segments as f32;
        let around = (b.radius / p.trunk_radius.max(1e-4) * 3.0)
            .round()
            .clamp(1.0, if caned { 1.0 } else { 3.0 });
        // Wind: what the branch carries is pushed sideways with a force that bends the
        // branch as a beam fixed at its foot. The bending moment falls off towards
        // where the force acts; the curvature it causes, M / (E I), adds up to a turn,
        // and the turn to a deflection. That deflection, on top of what the place the
        // branch grows from does, is how far each joint swings.
        let mut swing = vec![b.sway; segments as usize + 1];
        let mut tilts = vec![b.tilt; segments as usize + 1];
        if let Some(load) = &load {
            let force = WIND_PRESSURE * load.drag;
            let (mut turn, mut moved) = (0.0f32, 0.0f32);
            // What the force does to the place it acts on, and so how stiff the branch is.
            let mut given = 0.0f32;
            for i in 0..segments as usize {
                let s = (i as f32 + 0.5) * step;
                let moment = force * (load.lever - s).max(0.0);
                let bent = p.wood.curvature(moment, (wood[i] + wood[i + 1]) * 0.5) * step;
                moved += (turn + bent * 0.5) * step;
                turn += bent;
                let along = (i + 1) as f32 * step;
                // Beam theory holds for small turns. A branch that is turned far lies
                // along the wind and is not pushed much further: no stretch of it turns
                // by more than `FURTHEST`. Each joint moves by the turn of the stretch
                // before it, so that no stretch is drawn out by more than that either.
                tilts[i + 1] = FURTHEST * ((b.tilt + turn) / FURTHEST).tanh();
                swing[i + 1] = swing[i] + (tilts[i] + tilts[i + 1]) * 0.5 * step;
                if along <= load.lever + step * 0.5 {
                    given = moved;
                }
            }
            if b.level == 0 {
                // Its own frequency: that of the load on a spring as stiff as the stem.
                let stiffness = force / given.max(1e-9);
                let hz = (stiffness / load.mass.max(1e-6)).sqrt() / TAU;
                self.stems.push((swing[segments as usize], hz));
                // A stem does not swing against itself: the whole plant leans with it,
                // which is the bend of the plant. The stems of a bush all lean with
                // the wind together, by as much as they do on average; if they swung
                // as well, they would move twice as far.
                swing.fill(0.0);
                tilts.fill(0.0);
            }
        }
        for (point, metres) in path.iter_mut().zip(&mut swing) {
            // What hangs from a broken branch is gone and sets no scale.
            if self.broken == 0 {
                self.swing = self.swing.max(*metres);
            }
            // Nothing swings further than the scale of the sway weights reaches. Cut
            // off here, at the joints, so that whatever grows between two joints gets
            // the same share as the wood it sits on.
            *metres = metres.min(self.known.swing);
            point.sway = self.sway(*metres);
        }
        // The swing turns the branch about its foot rather than pushing it along itself.
        Limb::fill(&mut path, b.limb);
        // Bark goes on top of the wood: thick near the ground, thin towards the top.
        let rough = add_bark(&p.wood, &mut path, p.height);
        let mut weight = Weight::default();
        let mut drag = Weight::default();
        for pair in path.windows(2) {
            let (a, c) = (pair[0], pair[1]);
            let length = (c.pos - a.pos).length();
            let volume = std::f32::consts::FRAC_PI_3
                * length
                * (a.radius * a.radius + a.radius * c.radius + c.radius * c.radius);
            weight.add(volume * p.wood.density, (a.pos + c.pos) * 0.5);
            drag.add(
                length * (a.radius + c.radius) * WOOD_DRAG,
                (a.pos + c.pos) * 0.5,
            );
        }
        let wary = p.leaf_shape.tufted() && tuft::Habit::of(p.leaf_shape).wary;
        if (p.leaf_stalk > 0.0 || wary) && self.muted == self.unseen {
            // A sympodial stem is stout up into its crown, and its bark stands out among
            // the leaves there: they keep clear of the ridges too.
            let ridges = |i: usize| match rough.get(i..i + 2) {
                Some(pair) if zigzag > 0.0 => pair[0].max(pair[1]),
                _ => 0.0,
            };
            self.wood.extend(
                path.windows(2)
                    .enumerate()
                    .map(|(i, w)| (w[0].pos, w[1].pos, w[0].radius.max(w[1].radius) + ridges(i))),
            );
        }
        // A branch is drawn no thicker at its foot than the wood it leaves. One that
        // leaves the last stretch of its parent, which narrows to the tip, would
        // otherwise be a sleeve around that tip without touching it. Only the mesh:
        // the weight above is that of the whole branch.
        path[0].radius = path[0].radius.min(b.collar);
        // A stem goes on into the ground if the wood says so.
        let sink = if b.level == 0 { p.wood.sink } else { 0.0 };
        // Swollen wood and strand trunks are drawn in place of the one tube.
        let drawn = match &mut dice {
            Some(dice) => organs::wood(
                &p.organs,
                &mut dice.wood,
                b.level == 0,
                last_level,
                &path,
                &rough,
            ),
            None => None,
        };
        // The twigs between single leaves are most of the wood. Further away they lose the
        // joints that nobody can tell from a straight line there.
        // Canes that arch over stand lower than they are long.
        let stands = if caned { ARCHED } else { 1.0 };
        let error = self.out.coarseness() * p.height * stands;
        let straight = (p.leaf_stalk > 0.0 && last_level && error > 0.0).then(|| {
            // The wind bends the limp shoots of a bramble: what sits half way along a
            // long straight stretch would come off it.
            let longest = if caned { 0.15 } else { f32::MAX };
            straightened(&path, error, longest)
        });
        let (bark, bark_of) = self.bark_of(b);
        // The top of a spindle's stem is as green as the limbs beside it.
        let green = (p.cyme > 0.0 && b.level == 0 && bark == "bark")
            .then(|| path.iter().position(|q| skin_youth(p, q.radius) > 0.5))
            .flatten()
            .filter(|&i| i > 0 && i + 1 < path.len());
        // An old birch's stem is black at its foot and brown in its top.
        let bands = (p.bark == BarkStyle::Birch && b.level < p.levels && bark == "bark")
            .then(|| self.birch_bands(&path, &rough, b.level == 0))
            .filter(|bands| bands.len() > 1);
        match &drawn {
            None if bands.is_some() => {
                let round = Vec2::new(around, self.bark_v);
                let mut v = b.v_start;
                for (i, band) in bands.into_iter().flatten().enumerate() {
                    let (name, style, youth) = band.skin;
                    let (color, seed) = (p.bark_color, self.seed);
                    let skin = move || skin_material(style, color, seed, youth);
                    let sink = if i == 0 { sink } else { 0.0 };
                    let mesh = self.out.part(name, skin);
                    mesh.tube_sunk(&band.path, &band.rough, sides, round, b.phase, v, sink);
                    v += band.length() * self.bark_v;
                }
            }
            None if green.is_some() => {
                let cut = green.unwrap_or(0);
                let (low, mut high) = (&path[..=cut], path[cut..].to_vec());
                // Past its last limb it is a twig.
                if let Some(tip) = high.last_mut() {
                    tip.radius = tip.radius.min(0.0011);
                }
                let long: f32 = low.windows(2).map(|w| w[0].pos.distance(w[1].pos)).sum();
                let round = Vec2::new(around, self.bark_v);
                let (below, above) = match rough.len() == path.len() {
                    true => (&rough[..=cut], &rough[cut..]),
                    false => (&rough[..0], &rough[..0]),
                };
                let mesh = self.out.part(bark, bark_of);
                mesh.tube_sunk(low, below, sides, round, b.phase, b.v_start, sink);
                let (style, color, seed) = (p.bark, p.bark_color, self.seed);
                let skin = move || skin_material(style, color, seed, 1.0);
                let start = b.v_start + long * self.bark_v;
                let mesh = self.out.part("young bark", skin);
                mesh.tube_sunk(&high, above, sides, round, b.phase, start, 0.0);
            }
            None => {
                let drawn = straight.as_deref().unwrap_or(&path);
                let rough = if straight.is_some() { &[] } else { &rough[..] };
                let round = Vec2::new(around, self.bark_v);
                let thin = drawn.last().is_some_and(|tip| tip.radius <= POINTED);
                let mesh = self.out.part(bark, bark_of);
                let string = last_level && p.hang > 0.0 && p.curtain > 0.0;
                if string || p.leaf_stalk > 0.0 && b.level > 0 && thin {
                    // The twigs between single leaves are most of the wood, as are the
                    // strings of a curtain, and each ends too thin to tell a ring from a
                    // point.
                    mesh.twig(drawn, rough, sides, round, b.phase, b.v_start);
                } else {
                    mesh.tube_sunk(drawn, rough, sides, round, b.phase, b.v_start, sink);
                }
            }
            Some(drawn) => {
                // The wood inside is what it was; the flesh around it weighs on it.
                weight.add(drawn.flesh * p.organs.flesh.density, drawn.centre);
                drag.add(drawn.area * WOOD_DRAG, drawn.centre);
                let mesh = self.out.part(bark, bark_of);
                let before = mesh.volume;
                for (i, (tube, rough)) in drawn.tubes.iter().enumerate() {
                    // Strands are thinner than the stem they wind about.
                    let sides = if i == 0 {
                        sides
                    } else {
                        (sides * 2 / 3).max(4)
                    };
                    mesh.tube_sunk(
                        tube,
                        rough,
                        sides,
                        Vec2::new(around, self.bark_v),
                        b.phase,
                        b.v_start,
                        sink,
                    );
                }
                // The mass of the plant counts the wood as wood and the flesh as flesh,
                // whatever tubes they are drawn as.
                mesh.volume = before
                    + drawn.plain
                    + drawn.flesh * p.organs.flesh.density / p.wood.density.max(1.0);
            }
        }

        // Where the branch is at `t`, where it points, how thick its wood is, how far it
        // swings there, metres, and its limbs down to the ground.
        let at = |t: f32| -> (Vec3, Vec3, f32, f32, Limb) {
            let f = t.clamp(0.0, 1.0) * segments as f32;
            let f = if last_level { f.round() } else { f };
            let i = (f as usize).min(segments as usize - 1);
            let k = f - i as f32;
            (
                path[i].pos.lerp(path[i + 1].pos, k),
                dirs[i].lerp(dirs[i + 1], k).normalize_or(b.dir),
                wood[i] + (wood[i + 1] - wood[i]) * k,
                swing[i] + (swing[i + 1] - swing[i]) * k,
                path[i].limb.lerp(path[i + 1].limb, k),
            )
        };

        // Where its last stretch starts.
        let last = 1.0 - 1.0 / segments as f32;

        // Where the branch is drawn to at `t`: its wood, bark and flesh.
        let outer = |t: f32| -> f32 {
            let f = t.clamp(0.0, 1.0) * segments as f32;
            let f = if last_level { f.round() } else { f };
            let i = (f as usize).min(segments as usize - 1);
            let k = f - i as f32;
            let (a, c) = match &drawn {
                Some(drawn) => (drawn.outline[i], drawn.outline[i + 1]),
                None => (path[i].radius, path[i + 1].radius),
            };
            a + (c - a) * k
        };
        let scale = self.known.swing;
        let socket = |t: f32| -> organs::Socket {
            let (pos, dir, _, swing, limb) = at(t);
            let (pos, swing, limb) = match straight.as_deref() {
                // Its prickles sit on the wood as it is drawn.
                Some(path) => {
                    let wind = Wind::new(swing / scale.max(1e-6), 0.0, b.phase);
                    let (pos, held) = seated(path, pos, wind);
                    (pos, held.sway * scale, held.limb)
                }
                None => (pos, swing, limb),
            };
            organs::Socket {
                pos,
                dir,
                radius: outer(t),
                step,
                swing,
                scale,
                limb,
                phase: b.phase,
            }
        };

        let mosaic = self.known.mosaic;
        let clear =
            |a: Vec3, b: Vec3| mosaic.is_none_or(|m| !m.near(a, a.distance(b)).leaf_at(a, b, 0.0));
        if let Some(dice) = &mut dice {
            let seed = self.seed;
            let o = &p.organs;
            let mut carried = Vec::with_capacity(3);
            if o.fringe.density > 0.0 && b.level <= o.fringe.levels {
                carried.push(organs::fringe(
                    &o.fringe,
                    self.detail,
                    &mut dice.fringe,
                    self.out,
                    length,
                    &socket,
                ));
            }
            if o.thorns.density > 0.0 && b.level <= o.thorns.levels {
                carried.push(organs::thorns(
                    &o.thorns,
                    self.detail,
                    &mut dice.thorns,
                    self.out,
                    length,
                    &socket,
                    &clear,
                    seed,
                    p.wood.density,
                ));
            }
            // Strings hang from the limbs, not from the stems.
            if o.beard.density > 0.0 && b.level >= 1 {
                carried.push(organs::beards(
                    &o.beard,
                    self.detail,
                    &mut dice.beards,
                    self.out,
                    length,
                    &socket,
                    floor,
                    seed,
                    p.wood.density,
                ));
            }
            for carried in carried {
                self.carry(&mut weight, &mut drag, carried);
            }
        }

        if p.flowers && p.flower_first && b.level > 0 && !b.dead {
            let load = (&mut weight, &mut drag);
            self.bunches(b, index, length, &socket, load);
        }

        if last_level && p.leaf_stalk > 0.0 {
            if !b.dead {
                let drawn = straight.as_deref();
                let (leaves, catch) = self.single_leaves(b, index, Buds::Twig, &at, drawn, r);
                weight.merge(leaves);
                drag.merge(catch);
                if p.panicle > 0.0 {
                    self.panicle(b, index, &at, drawn, (&mut weight, &mut drag));
                }
                // While its order comes out some shoots bear a head already.
                if b.leaves + b.dither >= 1.0 {
                    self.head(b, index, &at, drawn, (&mut weight, &mut drag));
                }
            }
            self.loads[index] = Load {
                pipes: b.length,
                ..load_of(weight, drag, b.start)
            };
            return (weight, drag);
        }
        if last_level {
            // What the twig holds up to the light, whether or not the plant is in leaf.
            let nodes = self.leaf_nodes(b);
            let area = nodes as f32 * p.leaf_size * p.leaf_size * node_area(p) * LEAF_COVER;
            // What grows from a broken branch is not there to shade anything. A dead
            // twig still counts as it was when its limb grew: the crown took its shape
            // while it was alive, and dying takes only its leaves. While its order
            // comes out, a shoot's foliage counts as the branch's it grows from: the
            // light pass sheds that branch as the one twig it was, or keeps it.
            let twig = match b.parent {
                Some(parent) if b.leaves < 1.0 => parent,
                _ => index,
            };
            if self.broken == 0 && (b.leaves >= 1.0 || nodes > 0) {
                for t in [0.4, 0.7, 1.0] {
                    self.foliage.push(Foliage {
                        pos: at(t).0,
                        area: area / 3.0,
                        twig,
                    });
                }
            }
            // A dead twig bears nothing.
            if !b.dead {
                let (leaves, catch) = self.foliage(b, index, nodes, (&at, last), r);
                weight.merge(leaves);
                drag.merge(catch);
            }
            if let (Some(dice), false) = (&mut dice, b.dead) {
                let seed = self.seed;
                let carried = organs::tip(
                    &p.organs.tip,
                    self.detail,
                    &mut dice.tip,
                    self.out,
                    &socket(1.0),
                    &|| trunk_bark(p, seed),
                    self.bark_v,
                    p.wood.density,
                );
                self.carry(&mut weight, &mut drag, carried);
            }
            self.loads[index] = Load {
                pipes: b.length,
                ..load_of(weight, drag, b.start)
            };
            return (weight, drag);
        }

        // A branch of the order drawn as cards keeps its own wood; what grows from it is
        // shown by its cards, and grown muted so that the rest stays as it was.
        let cluster = self.out.cluster_level(p.levels) == Some(b.level);
        let carded = cluster && self.out.begin_cluster(&path, b.phase, self.crown_centre);
        if carded {
            self.muted += 1;
            self.out.mute(true);
        }

        // Child branches.
        if b.level == 0 {
            self.summit = path[segments as usize].pos
                + Vec3::Y * ((1.0 + DOME_RISE * parted) * b.nominal - b.length);
        }
        let oak = p.leaf_shape.tufted();
        // Where a branch stands in the tables of an oak's branches: a limb first.
        let order = (b.level as usize)
            .saturating_sub(1)
            .min(OAK_FORKS.len() - 1);
        let count = ((p.branches as f32)
            * p.branch_falloff.clamp(0.1, 1.5).powi(b.level as i32)
            * if b.level == 0 { 1.0 } else { p.ramify.max(0.0) }
            * if oak && b.level > 0 {
                OAK_FORKS[order]
            } else if b.crowns {
                1.0 + (CROWNED - 1.0) * parted
            } else {
                1.0
            })
        .round()
        .max(2.0) as u32;
        let count = if b.cane { 0 } else { count };
        let start = if b.level == 0 {
            p.branch_start.clamp(0.02, 0.9)
        } else {
            0.22
        };
        // A new order of shoots is coming out of this branch. Until they have come
        // out it keeps the leaves it bore as a twig, fewer as they lengthen, so the
        // crown's leaves pass from one order to the next and never leap to a crowd
        // of stubs. They draw from a generator of their own: the branch and its
        // shoots are grown from the same numbers at every stage. To the light pass
        // the branch and its shoots are the one twig it was, shed or kept together.
        let coming = b.level + 1 >= p.levels && handing_over(p);
        let mut lent = 0.0;
        // How far its shoots have come out, on the whole.
        let mut handed = 1.0;
        if coming && !b.broken && p.leaf_stalk > 0.0 {
            handed = (0..count).map(|k| self.shoot_out(index, k).0).sum::<f32>() / count as f32;
            lent = 1.0 - handed;
            if !b.dead {
                // The buds it had as a twig, from the numbers it drew for them then.
                let buds = Buds::Lent(lent);
                let (leaves, catch) = self.single_leaves(b, index, buds, &at, None, &mut r.clone());
                weight.merge(leaves);
                drag.merge(catch);
                if self.shoot_out(index, count).1 < lent {
                    self.head(b, index, &at, None, (&mut weight, &mut drag));
                }
            }
        } else if coming && !b.broken {
            let out = (0..count).map(|k| self.shoot_out(index, k).0).sum::<f32>() / count as f32;
            let whole = self.whole_nodes(b.length);
            let mut dice = Rng::new(
                (u64::from(self.seed) << 32)
                    ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ LENT_SEED,
            );
            let nodes = (whole as f32 * (1.0 - out) + dice.f32()).floor() as u32;
            if nodes > 0 && self.broken == 0 {
                let area = nodes as f32 * p.leaf_size * p.leaf_size * node_area(p) * LEAF_COVER;
                for t in [0.4, 0.7, 1.0] {
                    self.foliage.push(Foliage {
                        pos: at(t).0,
                        area: area / 3.0,
                        twig: index,
                    });
                }
            }
            if nodes > 0 && !b.dead {
                lent = nodes as f32 / whole as f32;
                let (leaves, catch) = self.foliage(b, index, nodes, (&at, last), &mut dice);
                weight.merge(leaves);
                drag.merge(catch);
            }
        }
        // The limbs of a trunk that parted are as long as those of the stem it would be.
        let grows = if b.level == 0 && parted > 0.0 {
            b.nominal
        } else {
            b.length
        };
        let spin = r.f32() * TAU;
        let mut forks = Vec::with_capacity(count as usize);
        let mut shift = 0.0;
        // How many branches have left each node of a sympodial axis.
        let mut left = vec![0u32; segments as usize + 1];
        // The last branch of a sympodial axis leaves at its end, and where buds stand in
        // pairs the last pair does: the axis ends in a fork of two arms.
        let last = p
            .arrangement
            .place(count.saturating_sub(1), b.dir.y.abs() > 0.8)
            .0;
        for k in 0..count {
            let mut cr = r.fork();
            let (slot, turn, level) = p.arrangement.place(k, b.dir.y.abs() > 0.8);
            // The branches of a pair leave at the same height.
            let own = cr.f32();
            if slot == k {
                shift = own;
            }
            let along = if oak && p.arrangement == Phyllotaxis::Opposite {
                // A pair takes the place of two: at the front of it the last pair would
                // leave a third of the axis bare behind it.
                0.6 + shift * 1.2
            } else {
                shift * 0.8
            };
            let tn = (slot as f32 + along) / count as f32;
            let t = (start + (1.0 - start) * tn).min(0.97);
            // The branches of a sympodial axis leave at its bends, the last at its end.
            let node = (zigzag > 0.0).then(|| {
                let from = if b.level == 0 { 2 } else { 1 };
                if slot == last {
                    // Or the axis would stick out past its last fork as a stub.
                    segments
                } else {
                    ((t * segments as f32).round() as u32).clamp(from.min(segments), segments)
                }
            });
            // An oak's axis loses itself in its last branch, which goes on from its end:
            // past it the axis would stick out as a stub. Of a last pair one goes on: two
            // leaders would each climb past the other.
            let goes_on = oak && node.is_none() && slot == last && k + 1 == count;
            let domed = p.curtain > 0.0 && b.level + 1 < p.levels;
            // Nor does the leader under a dome end bare: its limbs crowd towards its tip, and
            // it bends over into the last.
            let crowded = (domed && b.level == 0).then(|| {
                let along = (slot as f32 + shift * 0.5) / last.max(1) as f32;
                start + (1.0 - start) * along.min(1.0).powf(CROWDED)
            });
            // Those of a limb that winds up to a dome stand in the light at its end.
            let crowded = crowded.or_else(|| {
                (b.level > 0 && parted > 0.0).then(|| {
                    let (end, most) = match (domed, b.crowns) {
                        (true, true) => (AT_THE_TOP, 1.0),
                        (true, false) => (OUTWARDS.0, 0.97),
                        (false, _) => (OUTWARDS.1, 0.97),
                    };
                    let outwards = 1.0 - (1.0 - end) * parted;
                    if b.crowns && slot == last {
                        // Or its end would stand up out of the crown as a stub.
                        tn + (1.0 - tn) * parted
                    } else {
                        (start + (1.0 - start) * tn.powf(outwards)).min(most)
                    }
                })
            });
            let t = match node {
                Some(node) => node as f32 / segments as f32,
                None if goes_on => 1.0,
                None => crowded.unwrap_or(t),
            };
            let (pos, parent_dir, radius, sway, limb) = at(t);
            let (spin, base) = turn_base(parent_dir, spin, level);
            let azimuth = spin + turn + cr.signed() * 0.35;
            let angle = (p.branch_angle * cr.range(0.75, 1.2)).to_radians()
                // Branches near the top point more steeply upwards, but not those of a dome.
                * (1.0 - if domed && b.level == 0 { 0.0 } else { 0.45 * tn * tn })
                // The last limb of a trunk that parts goes on from its end.
                * (1.0
                    - if b.level == 0 {
                        parted * TAKES_OVER * (slot as f32 / last.max(1) as f32)
                    } else {
                        0.0
                    })
                // Where the cone runs out to a point they stand about the leader.
                * (1.0 - 0.6 * (p.crown_taper - 1.0).clamp(0.0, 1.0) * tn.powi(4))
                * if oak && b.level > 0 { SIDE_ANGLE } else { 1.0 }
                * if goes_on { GOES_ON } else { 1.0 }
                * if b.crowns && slot == last { GOES_ON } else { 1.0 };
            let hinge = Quat::from_axis_angle(parent_dir, azimuth) * base;
            let mut dir = Quat::from_axis_angle(hinge, angle) * parent_dir;
            if let Some(node) = node {
                let nth = left[node as usize];
                left[node as usize] += 1;
                let (side, turn) = kinks[node as usize];
                let about = |by: f32, from: Vec3| Quat::from_axis_angle(parent_dir, by) * from;
                let (out, open) = if node < segments {
                    // The axis turned one way: the first branch leaves the other way, and
                    // the two open `angle` between them. Any more stand to its sides.
                    let half = if nth % 2 == 1 { 1.0 } else { -1.0 };
                    match nth {
                        0 => (
                            about(cr.signed() * 0.4, -side),
                            (angle - turn).max(angle * 0.4),
                        ),
                        _ => (about(half * cr.range(1.2, 1.9), -side), angle * 0.85),
                    }
                } else {
                    // The end of the axis parts into its last branches: one keeps most
                    // of its way, the next leans as far to the other side.
                    let side = (-turned).reject_from_normalized(parent_dir);
                    let side = side.normalize_or(parent_dir.any_orthonormal_vector());
                    match nth {
                        0 => (side, angle * 0.35),
                        1 => (about(cr.signed() * 0.5, -side), angle * 0.65),
                        _ => (
                            about(TAU * 0.25 * (2 * nth - 3) as f32 + cr.signed() * 0.5, side),
                            angle,
                        ),
                    }
                };
                // Buds in pairs keep their places about the axis: only its end forks.
                if node == segments || p.arrangement != Phyllotaxis::Opposite {
                    dir = (parent_dir * open.cos() + out * open.sin()).normalize_or(dir);
                }
            }
            if arched {
                // The buds on the upper side of an arch grow out.
                let up = Vec3::Y - parent_dir * parent_dir.y;
                let under = dir.dot(up.normalize_or_zero()).min(0.0);
                if up.length() > 0.35 {
                    dir -= 2.0 * under * up.normalize();
                }
            }
            // The leader straightens up over the stem.
            let leads = goes_on && b.level == 0;
            if leads {
                dir = dir.lerp(Vec3::Y, UPRIGHT).normalize_or(Vec3::Y);
            }
            if domed && b.level == 0 && slot == last {
                // It closes the dome in the middle.
                let top = (self.summit - pos).normalize_or(Vec3::Y);
                dir = dir.lerp(top, parted).normalize_or(Vec3::Y);
            }
            if oak && dir.y < 0.0 {
                dir.y *= DIP;
                dir = dir.normalize_or(Vec3::X);
            }
            // How near the tip of a dome's leader the branch starts, from 0 to 1.
            let near = if domed && b.level > 0 {
                let out = Vec2::new(pos.x - self.summit.x, pos.z - self.summit.z);
                (1.0 - out.length() / (SPREAD_WITHIN * p.height.max(0.1))).max(0.0)
            } else {
                0.0
            };
            let steepest = if b.crowns && slot == last {
                // The one at its tip carries on, and bends over from there.
                DOME_SIDE.1
            } else {
                DOME_SIDE.1 + (DOME_SIDE.0 - DOME_SIDE.1) * near
            };
            if domed && b.level > 0 && dir.y > steepest {
                // The side shoots of a dome's limbs lean out, or they would stand on it.
                let level = Vec2::new(dir.x, dir.z).normalize_or(Vec2::X)
                    * (1.0 - steepest * steepest).sqrt();
                dir = Vec3::new(level.x, steepest, level.y);
            }
            if b.level == 0 && p.panicle > 0.0 {
                // A fruiting shoot rises at 45 degrees whichever way its cane leans there.
                let level = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
                let rise = (45.0 + 14.0 * cr.signed()).to_radians();
                dir = level * rise.cos() + Vec3::Y * rise.sin();
            }
            // Crown outline: round (longest in the middle) or conical (longest at the bottom).
            let round = 0.5 + 0.5 * (std::f32::consts::PI * tn.powf(0.8)).sin();
            let cone = 1.0 - 0.72 * tn;
            // Past 1 the cone runs out to a point.
            let point = 1.0 - (p.crown_taper - 1.0).clamp(0.0, 1.0) * tn * tn * tn;
            let profile = (round + (cone - round) * p.crown_taper.clamp(0.0, 1.0)) * point;
            // An oak's branch has its longest side shoots about its end.
            let profile = if oak && b.level > 0 {
                OAK_SHOOTS[order] * (FIRST_SHOOT + (1.0 - FIRST_SHOOT) * tn)
            } else {
                profile
            };
            // The limbs of a dome all reach out to it.
            let (least, most) = if domed { (0.92, 1.06) } else { (0.8, 1.15) };
            let grown = p.branch_length * profile * cr.range(least, most);
            // The limbs of a trunk that parts into them are longer than it is.
            let grown = if b.level == 0 {
                grown * p.limbs.max(0.0)
            } else {
                grown
            };
            let nominal = b.nominal * grown;
            if nominal < 0.02 {
                continue;
            }
            // A young plant's newest shoots are still short. Which twigs there are is
            // still decided on their full length, so they lengthen as the plant ages.
            // While the order comes out, a shoot that has not started is grown like
            // one that was shed, so that the rest is grown from the same numbers, and
            // one on its way bears its leaves in step with its length.
            let (shoot, leaves, dither) = if coming {
                let (out, dither) = self.shoot_out(index, k);
                let full = p.shoots.max(SHORTEST_SHOOT);
                (SHORTEST_SHOOT + (full - SHORTEST_SHOOT) * out, out, dither)
            } else if b.level + 1 >= p.levels && p.shoots < 1.0 && hung_with_strings(p) {
                // A new string is as long as the old ones, and more of them join by the year.
                let started = (p.shoots - SHORTEST_SHOOT) / (1.0 - SHORTEST_SHOOT);
                let share = FIRST_STRINGS + (1.0 - FIRST_STRINGS) * started;
                let dither = self.shoot_out(index, k).1;
                (1.0, if dither < share { 1.0 } else { 0.0 }, dither)
            } else if b.level + 1 >= p.levels && p.shoots < 1.0 {
                (p.shoots.max(SHORTEST_SHOOT), 1.0, 0.0)
            } else {
                (1.0, 1.0, 0.0)
            };
            let length = grows * grown * shoot;
            // A shoot that hangs has nothing to hold up, and grows long.
            let length = if b.level + 1 >= p.levels {
                length * (1.0 + p.hang.max(0.0) * STRINGS)
            } else {
                length
            };
            let curtain = p.hang > 0.0 && p.curtain > 0.0 && b.level + 1 >= p.levels;
            let child_index = self.loads.len();
            // How thick this branch is where the child leaves it, bark included.
            let collar = {
                let f = (t * segments as f32).min(segments as f32 - 0.001);
                let i = f as usize;
                path[i].radius + (path[i + 1].radius - path[i].radius) * (f - i as f32)
            };
            // The core of a strand trunk is thinner than the trunk.
            let collar = match &drawn {
                Some(drawn) => collar * drawn.collar,
                None => collar,
            };
            let fate = self
                .known
                .fates
                .and_then(|fates| fates.get(child_index).copied());
            // A twig that found no place in the light for a single leaf is shed as well.
            let bare = b.level + 1 >= p.levels
                && sheds_bare(p)
                && self
                    .known
                    .mosaic
                    .is_some_and(|mosaic| !mosaic.feeds(child_index));
            // Everything on a broken branch is gone with what broke off.
            // Nor has a shoot that has not started a place on the plant yet.
            let shed = fate.is_some_and(|fate| fate.shed) || b.broken || bare || leaves <= 0.0;
            // A branch in good light grows longer than its siblings in the shade.
            let length = length * fate.map_or(1.0, |fate| fate.vigour);
            // The way up to the fork has used up some of what the roots can feed, and a side
            // branch gets less of the rest than the axis it leaves. A branch grows shorter
            // the closer it comes to what it can live on.
            // The top of a stem that rules its limbs is young itself, and its shoots short.
            let least = if p.apical > 0.0 && b.level == 0 {
                grows * if domed { DOME_TOP } else { TOP_SHOOT }
            } else {
                0.0
            };
            let reach =
                (b.reach - t * b.length).max(least) * if goes_on { 1.0 } else { SIDE_SHARE };
            let length = if reach.is_finite() {
                let part = length / (reach * OWN_WOOD).max(1e-3);
                length / (1.0 + part.powi(4)).powf(0.25)
            } else {
                length
            };
            let length = if curtain {
                self.string(child_index, pos, floor) * shoot
            } else {
                length
            };
            // The leader is what the roots feed best: no branch of a dome climbs past its tip,
            // and the further out the lower it ends.
            let length = if domed {
                let climb = dir.y * DOME_CLIMB * (1.0 - WINDS_UP * parted);
                let most = self.under_dome(pos, Vec3::new(dir.x, climb, dir.z));
                // Or all that hangs from the tip would hang in one strand.
                let spread = DOME_SPREAD * p.height * near;
                let most = most.max(least).max(grows * TOP_SHOOT).max(spread);
                length.min(most) * fate.map_or(1.0, |fate| fate.evened)
            } else {
                length
            };
            let mut summit = None;
            let length = if leads {
                // Every limb has grown by now: the leader ends a little above the highest,
                // however strongly that one grew.
                let before = self
                    .known
                    .crests
                    .and_then(|crests| crests.get(self.crests.len()).copied());
                let highest = match before {
                    Some(Crest { limbs, .. }) if p.broken > 0.0 => limbs,
                    _ => self.highest(grown_before),
                };
                summit = Some(highest);
                let over = tuft::Habit::of(p.leaf_shape).over * (highest - b.start.y);
                if highest > pos.y {
                    (highest - pos.y + over) / before.map_or(CLIMB, |crest| crest.climb)
                } else {
                    length
                }
            } else if oak && b.level == 0 {
                let low = tuft::Habit::of(p.leaf_shape).shaded;
                let shaded = 1.0 - low * (1.0 - tn).powf(SHADED);
                length * shaded * fate.map_or(1.0, |fate| fate.evened)
            } else if p.apical > 0.0 && b.level == 0 && !domed {
                length * fate.map_or(1.0, |fate| fate.evened)
            } else {
                length
            };
            // The oak's leader neither breaks nor dies, or a side limb would stand highest.
            // Limbs, not twigs, break; by the branch's number alone, so every pass and
            // level of detail breaks the same ones. Shedding still wins over it.
            let broken = (p.broken > 0.0 && b.level + 1 < p.levels && !leads).then(|| {
                let mut dice = Rng::new(
                    (u64::from(self.seed) << 32)
                        ^ (child_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ BROKEN_SEED,
                );
                let breaks = dice.f32() < p.broken.min(1.0);
                let left = dice.range(BROKEN_LEFT.0, BROKEN_LEFT.1);
                let droop = dice.f32() * BROKEN_DROOP;
                breaks.then_some((left, droop))
            });
            let broken = broken.flatten();
            // How high in the crown the child grows: a limb by where it leaves the
            // stem, what grows from it a little above or below that.
            let top = if b.level == 0 {
                tn
            } else {
                (b.top + (tn - 0.5) * 0.15).clamp(0.0, 1.0)
            };
            // Limbs die the same way, by number; a broken one is gone already. `dead`
            // is about the share of the crown that dies, so each order of limbs that
            // can die takes its root of it; a main limb dies less often than that and
            // takes a large piece of the crown with it when it does.
            let dies = !b.dead
                && !leads
                && broken.is_none()
                && p.dead > 0.0
                && b.level + 1 < p.levels
                && Rng::new(
                    (u64::from(self.seed) << 32)
                        ^ (child_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ DEAD_SEED,
                )
                .f32()
                    < (1.0 - (1.0 - p.dead.min(1.0)).powf(1.0 / (p.levels - 1).max(1) as f32))
                        * if b.level == 0 { MAIN_LIMB_DEATHS } else { 1.0 }
                        * dieback(top);
            let (length, dir) = match broken {
                Some((left, droop)) => {
                    // It hangs a little lower than it grew, about where it leaves.
                    let level = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X);
                    let axis = Vec3::Y.cross(level).normalize_or(Vec3::Z);
                    // Long enough to come out of the wood it leaves.
                    let left = (length * left).max(collar * 3.0).min(length);
                    (left, Quat::from_axis_angle(axis, droop) * dir)
                }
                None => (length, dir),
            };
            // A shoot that hangs leaves its branch over the side, not upwards.
            let dir = if p.hang > 0.0 && b.level + 1 >= p.levels {
                let over = if curtain {
                    STRAIGHT_DOWN
                } else {
                    OVER_THE_SIDE
                };
                (dir - Vec3::Y * p.hang * over).normalize_or(dir)
            } else {
                dir
            };
            let child = Branch {
                start: pos,
                dir,
                length,
                radius: match &taper {
                    _ if curtain && !shed => STRING_RADIUS,
                    _ if shed => 0.0,
                    _ if broken.is_some() => (radius * 0.62).min(foot * 0.55),
                    Some(taper) => foot * taper.child(forks.len()),
                    None => (radius * 0.62).min(foot * 0.55),
                }
                // A sympodial twig is as thick as its buds: a few millimetres on any tree.
                // So is an oak's.
                .max(
                    if b.level + 1 >= p.levels && (zigzag > 0.0 || p.leaf_shape.tufted()) {
                        STOUT_TWIG.max(p.twig_radius)
                    } else if curtain {
                        STRING_RADIUS
                    } else {
                        p.trunk_radius * 0.02
                    },
                ),
                max_radius: radius * 0.9,
                level: b.level + 1,
                sway,
                limb,
                tilt: {
                    let f = (t.clamp(0.0, 1.0) * segments as f32).min(segments as f32 - 0.001);
                    let i = f as usize;
                    tilts[i] + (tilts[i + 1] - tilts[i]) * (f - i as f32)
                },
                // A limb gets its own rhythm only where it leaves a part that doesn't sway
                // (a stem); anything else would tear it off its parent.
                phase: if b.level > 0 { b.phase } else { cr.f32() },
                v_start: cr.f32(),
                parent: Some(index),
                collar,
                nominal,
                broken: broken.is_some(),
                dead: b.dead || dies,
                top,
                shoot,
                cane: false,
                arch: Vec3::ZERO,
                leaves,
                dither,
                reach,
                crowns: domed && b.level == 0 && slot == last,
            };
            // A lower level of detail leaves out some twigs with all they carry.
            let bare = !p.leaves && !p.flowers && !p.organs.dress_twigs();
            let left_out = child.level >= p.levels && !self.out.keeps_twig(bare);
            // A branch that is left out or was shed is still grown, so that the random
            // numbers stay the same, but nothing of it is built. A dead limb keeps its
            // twigs, bare: an old oak's dead top stands above its living crown.
            // A dead limb of an oak soon drops its twigs and stands as an antler.
            let fallen = oak && child.dead && child.level >= ANTLER;
            let muted = left_out || shed || fallen;
            if muted {
                self.muted += 1;
                self.out.mute(true);
            }
            self.gone += u32::from(shed);
            if b.broken {
                self.broken += 1;
            }
            let shoots_before = self.foliage.len();
            let carried = self.grow(&child, &mut cr);
            if let Some(limbs) = summit {
                let climb = (self.highest(shoots_before) - pos.y) / child.length.max(1e-3);
                self.crests.push(Crest {
                    limbs,
                    climb: if climb.is_finite() {
                        climb.clamp(0.7, 2.5)
                    } else {
                        CLIMB
                    },
                });
            }
            if b.broken {
                self.broken -= 1;
            }
            self.gone -= u32::from(shed);
            if muted {
                self.muted -= 1;
                if self.muted == 0 {
                    self.out.mute(false);
                }
            }
            // What was shed weighs nothing and takes no share of the wood. A broken
            // branch weighs what is left of it, and feeds no leaves.
            if !shed && !fallen {
                weight.merge(carried.0);
                drag.merge(carried.1);
            }
            if !shed && !child.broken {
                forks.push((t, self.loads[child_index].pipes));
            }
        }
        // What a stem or a limb grew this year carries leaves of its own.
        // A cane that bears has lost its own by then.
        let leafy = p.panicle <= 0.0 || b.cane;
        if p.leaf_stalk > 0.0 && !b.dead && !b.broken && leafy {
            let (leaves, catch) = self.single_leaves(b, index, Buds::Year(handed), &at, None, r);
            weight.merge(leaves);
            drag.merge(catch);
        }
        if carded {
            self.muted -= 1;
            if self.muted == 0 {
                self.out.mute(false);
            }
        }
        if cluster {
            self.out.end_cluster();
        }
        self.loads[index] = Load {
            // The leaves the branch still holds for its shoots count as its own twig.
            pipes: if b.cane {
                b.length
            } else {
                forks.iter().map(|f| f.1).sum::<f32>() + b.length * lent
            },
            forks,
            ..load_of(weight, drag, b.start)
        };
        (weight, drag)
    }

    /// The part a branch's wood is drawn in, and its material: dead wood is grey and
    /// smooth, its bark gone; the youngest twigs may still be smooth brown shoots.
    fn bark_of(&self, b: &Branch) -> (&'static str, impl FnOnce() -> MaterialSpec + use<>) {
        let (p, seed) = (self.p, self.seed);
        let (style, color, dead) = (p.bark, p.bark_color, b.dead);
        let golden = p.curtain > 0.0;
        let young = (!dead && b.level >= p.levels).then_some(p.young_wood.clamp(0.0, 1.0));
        let young = young.filter(|&young| young > 0.0);
        // A limb much thinner than the trunk still wears its skin where the trunk has
        // bark. On a tree whose trunk is all skin, limb and trunk are one part.
        let youth = skin_youth(p, p.trunk_radius);
        let skin = b.level > 0 && youth < 1.0 && skin_youth(p, b.radius) > 0.5;
        let name = match (dead, young, skin) {
            (true, ..) => "dead wood",
            (false, Some(_), _) => "twigs",
            (false, None, true) => "young bark",
            (false, None, false) => "bark",
        };
        (name, move || {
            if dead {
                let grey = [0, 1, 2].map(|i| color[i] + (WEATHERED[i] - color[i]) * 0.85);
                bark_material(BarkStyle::Smooth, grey, seed)
            } else if let Some(young) = young {
                let brown = match style {
                    BarkStyle::Birch => BIRCH_SHOOT,
                    _ if golden => WILLOW_SHOOT,
                    _ => SHOOT_BROWN,
                };
                bark_material(BarkStyle::Smooth, mix3(color, brown, young), seed)
            } else if skin {
                skin_material(style, color, seed, 1.0)
            } else {
                skin_material(style, color, seed, youth)
            }
        })
    }

    /// The skins of a birch's stem from the ground up: dark cork as high as one tile of bark
    /// if the stem is old, white bark, and the brown skin of its thin top. A limb has the
    /// last two. Each band begins with the ring the one below ends with.
    fn birch_bands(&self, path: &[TubePoint], rough: &[f32], stem: bool) -> Vec<Band> {
        let p = self.p;
        let youth = skin_youth(p, p.trunk_radius);
        let mut path = path.to_vec();
        let mut rough = rough.to_vec();
        let mut bands = Vec::with_capacity(3);
        let old = (p.trunk_radius - CORK_FROM.0) / (CORK_FROM.1 - CORK_FROM.0);
        let old = old.clamp(0.0, 1.0);
        let tile = 1.0 / self.bark_v;
        if stem
            && old > 0.0
            && let Some(cut) = split_at(&mut path, &mut rough, tile)
        {
            let foot = path[..=cut].to_vec();
            bands.push(Band {
                skin: ("old bark", BarkStyle::BirchFoot, 1.0 - old),
                rough: rough.get(..=cut).unwrap_or(&[]).to_vec(),
                path: foot,
            });
            path.drain(..cut);
            rough.drain(..cut.min(rough.len()));
        }
        let top = (youth < 1.0)
            .then(|| path.iter().position(|q| skin_youth(p, q.radius) > 0.5))
            .flatten()
            .filter(|&i| i > 0 && i + 1 < path.len());
        let white = top.unwrap_or(path.len() - 1);
        bands.push(Band {
            skin: ("bark", BarkStyle::Birch, youth),
            rough: rough.get(..=white).unwrap_or(&[]).to_vec(),
            path: path[..=white].to_vec(),
        });
        if let Some(cut) = top {
            bands.push(Band {
                skin: ("young bark", BarkStyle::Birch, 1.0),
                rough: rough.get(cut..).unwrap_or(&[]).to_vec(),
                path: path.split_off(cut),
            });
        }
        bands
    }

    /// Adds what organs weigh and catch of the wind to the branch they sit on.
    fn carry(&mut self, weight: &mut Weight, drag: &mut Weight, carried: organs::Carried) {
        weight.0 += carried.mass;
        weight.1 += carried.moment;
        drag.0 += carried.drag;
        drag.1 += carried.drag_moment;
        if self.broken == 0 {
            self.swing = self.swing.max(carried.swing);
        }
    }

    /// How many places along a twig carry leaves, blossoms and fruits.
    fn leaf_nodes(&self, b: &Branch) -> u32 {
        let whole = self.twig_nodes(b);
        if b.leaves >= 1.0 {
            whole
        } else {
            (whole as f32 * b.leaves + b.dither).floor() as u32
        }
    }

    /// [`Grower::leaf_nodes`] of `b` once it bears all its leaves.
    fn twig_nodes(&self, b: &Branch) -> u32 {
        // A spur is short and carries its leaves in a tuft.
        // A young shoot has most of its leaves already, crowded on it before it
        // lengthens.
        let length = if b.shoot < 1.0 {
            b.length / b.shoot * b.shoot.powf(0.25)
        } else {
            b.length
        };
        self.whole_nodes(length)
    }

    /// [`Grower::leaf_nodes`] of a twig `length` long that bears all its leaves.
    fn whole_nodes(&self, length: f32) -> u32 {
        let least = if self.p.leaf_stalk > 0.0 { TUFT } else { 2 };
        ((self.p.leaf_density * length * self.detail.clamp(0.5, 1.5)).round() as u32).max(least)
    }

    /// Single leaves on stalks of their own along a branch, where the [`Mosaic`] has
    /// placed them, and the strings of berries or flowers that hang from its older wood.
    /// `buds` says which of the branch's buds they grow from. `drawn` is the path the
    /// branch is drawn along where that is not its own.
    fn single_leaves(
        &mut self,
        b: &Branch,
        index: usize,
        buds: Buds,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb),
        drawn: Option<&[TubePoint]>,
        r: &mut Rng,
    ) -> (Weight, Weight) {
        let p = self.p;
        let mut weight = Weight::default();
        let mut drag = Weight::default();
        let spur = !matches!(buds, Buds::Year(_));
        // To the light pass a branch and its coming shoots are the one twig it was.
        let twig = match b.parent {
            Some(parent) if b.leaves < 1.0 => parent,
            _ => index,
        };
        let (first, nodes) = if spur {
            (TWIG_BARE, self.leaf_nodes(b))
        } else if b.cane {
            let nodes = p.leaf_density * CANE_LEAVES * b.length * self.detail.clamp(0.5, 1.5);
            (0.08, (nodes.round() as u32).max(TUFT))
        } else {
            let grown = (p.height * NEW_SHOOT).min(b.length * 0.6);
            let nodes = (p.leaf_density * grown * self.detail.clamp(0.5, 1.5)).round() as u32;
            (1.0 - grown / b.length.max(1e-4), nodes.max(2))
        };
        let aspect = leaf_card_aspect(p.leaf_shape, 1);
        let spin = r.f32() * TAU;
        // Leaves in pairs: two buds share a place, and the last two the tip.
        let paired = p.arrangement == Phyllotaxis::Opposite;
        let even = |nodes: u32| if paired { nodes.div_ceil(2) * 2 } else { nodes };
        let nodes = even(nodes);
        // A shoot on its way has the leaves of its tip first, the largest it will have.
        let whole = if spur && b.leaves < 1.0 {
            even(self.twig_nodes(b)).max(nodes)
        } else {
            nodes
        };
        let mut shift = 0.0;
        for i in 0..nodes {
            let (slot, turn, level) = p.arrangement.place(i, false);
            let own = r.f32();
            let own = if slot == i {
                shift = own;
                own
            } else {
                shift + 0.12 * own
            };
            let t = if i + if paired { 2 } else { 1 } >= nodes {
                1.0
            } else {
                first + (1.0 - first) * (slot as f32 + own) / nodes as f32
            };
            let (pos, along, radius, swing, limb) = at(t);
            let (spin, base) = turn_base(along, spin, level);
            let out = Quat::from_axis_angle(along, spin + turn + r.signed() * 0.25) * base;
            let left = nodes - 1 - i;
            let size = if spur && paired {
                // The lowest pair of a shoot is the smallest, the last the largest.
                let pair = (whole - nodes + i) / 2;
                r.range(0.85, 1.0) * (0.62 + 0.38 * pair as f32 / (whole / 2 - 1).max(1) as f32)
            } else if spur && p.panicle > 0.0 {
                // Smaller than a cane's, and smaller still up to the panicle.
                r.range(0.8, 1.0) * (1.0 - 0.4 * i as f32 / nodes as f32)
            } else if spur {
                // The first leaf of a spur stays small.
                r.range(0.75, 1.0) * if whole - nodes + i == 0 { 0.8 } else { 1.0 }
            } else {
                // The last ones of a shoot are still unfolding.
                [0.45, 0.65, 0.85]
                    .get(left as usize)
                    .copied()
                    .unwrap_or(1.0)
            };
            // A sympodial limb ends in a fork of old wood, not in a shoot of this year:
            // it has leaves only where it is still as thin as one.
            if !spur && p.zigzag > 0.0 && radius > YOUNG_SHOOT {
                continue;
            }
            let number = (u64::from(self.seed) << 32)
                ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(i).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            // A branch and its shoots hand their leaves over bud by bud.
            let turn = || Rng::new(number ^ LENT_SEED).f32();
            let (node, there) = match buds {
                Buds::Twig => (i, true),
                Buds::Year(share) => (i, share >= 1.0 || turn() < share),
                Buds::Lent(share) => (i | mosaic::LENT, turn() < share),
            };
            if !there {
                continue;
            }
            let (withered, yellow) = self.withering(number, b.top);
            let seen = self.muted == self.unseen;
            if seen && self.known.mosaic.is_none() {
                self.sites.push(Site {
                    twig: index,
                    node,
                    pos,
                    // A bush's leaves keep the places they had on its thin shoots.
                    radius: if p.stems <= 1 { radius } else { 0.0 },
                    along,
                    out,
                    size,
                    down: left as f32 / (nodes - 1).max(1) as f32,
                    dry: withered && !yellow,
                    three: spur && p.panicle > 0.0,
                });
            }
            let sway = self.sway(swing);
            let wind = Wind::new(sway, LEAF_FLUTTER, b.phase).with_limb(limb);
            // Where the bud is on the branch as drawn, and how that moves.
            let seat = drawn.map_or((pos, wind), |path| seated(path, pos, wind));
            let spines = p.organs.thorns.at_leaves;
            if spines > 0.0 && self.out.is_full() && Rng::new(number ^ SPINE_SEED).chance(spines) {
                self.spines(seat, (along, out), (radius, b.phase), number);
            }
            if p.leaves {
                let full = p.leaf_size * size;
                if self.broken == 0 {
                    self.foliage.push(Foliage {
                        pos,
                        area: full * full * aspect * LEAF_COVER * mosaic::KEPT,
                        twig,
                    });
                    self.swing = self.swing.max(swing + LEAF_SWING * full * 1.3);
                }
                // Until the leaves have their places, a share of the buds stands in.
                let (blade, share) = match self.known.mosaic {
                    Some(mosaic) => (mosaic.blade(index, node), 1.0),
                    None => (None, mosaic::KEPT),
                };
                if blade.is_some() || self.known.mosaic.is_none() {
                    let length = blade.map_or(full, |blade| blade.length);
                    let middle = blade.map_or(pos, |blade| {
                        pos + blade.stalk + blade.dir * blade.length * 0.25
                    });
                    let area = length * length * aspect * share;
                    weight.add(area * LEAF_KG_PER_M2, middle);
                    drag.add(area * LEAF_COVER * LEAF_DRAG, middle);
                }
                if let Some(blade) = blade {
                    self.single_leaf(&blade, (pos, seat), (withered, yellow), wind, swing);
                }
            }
            // Berries and flowers hang from wood of the years before: from spurs, not from
            // this year's shoots, and hardly any at the top of the bush, which is young.
            // A spur too dark to keep a leaf does not bear.
            let fed = self.known.mosaic.is_none_or(|mosaic| mosaic.feeds(index));
            if spur && fed && p.cyme > 0.0 && 5 * i < 3 * nodes {
                let mut own = Rng::new(number ^ CYME_SEED);
                let bud = (index, node, pos, along, out);
                self.cyme(b, bud, seat, &mut own, (&mut weight, &mut drag));
            }
            let strung = p.panicle <= 0.0 && p.cyme <= 0.0 && p.corymb <= 0.0 && p.candle <= 0.0;
            if spur && fed && 4 * i < 3 * nodes && strung {
                let mut own = Rng::new(number ^ BERRY_SEED);
                self.strings(
                    b,
                    (index, node),
                    (pos, seat),
                    &mut own,
                    (&mut weight, &mut drag),
                );
            }
        }
        (weight, drag)
    }

    /// The pair of spines at the foot of a leaf that leaves its twig towards `out`:
    /// one to each side of the stalk, standing out of wood `radius` thick at `seat`.
    fn spines(
        &mut self,
        (pos, wind): (Vec3, Wind),
        (along, out): (Vec3, Vec3),
        (radius, phase): (f32, f32),
        number: u64,
    ) {
        let o = self.p.organs.thorns;
        let mut r = Rng::new(number ^ SPINE_SEED ^ 0x5350);
        let seed = self.seed;
        for side in [-1.0, 1.0] {
            // Thin wood carries small spines.
            let long = (o.length * r.range(0.6, 1.15)).min(radius * 14.0);
            let width = o.width.min(radius * 1.6);
            if long < 1e-3 || width < 1e-4 {
                continue;
            }
            let turn = side * r.range(0.75, 1.1);
            let axis = (Quat::from_axis_angle(along, turn) * out + along * r.range(0.0, 0.3))
                .normalize_or(out);
            // A spike of three triangles, its foot inside the wood.
            let wood = |pos: Vec3, radius: f32| TubePoint {
                pos,
                radius,
                sway: wind.sway,
                limb: wind.limb,
            };
            self.out
                .part("thorns", || bark_material(BarkStyle::Smooth, o.color, seed))
                .spike(
                    wood(pos + axis * radius * 0.4, width * 0.5),
                    wood(pos + axis * (radius + long), 0.0),
                    3,
                    Vec2::ONE,
                    phase,
                );
        }
    }

    /// Builds one leaf of a [`Mosaic`]: its stalk from the bud at `pos`, which is
    /// drawn at `seat`, and its blade.
    fn single_leaf(
        &mut self,
        blade: &Blade,
        (pos, seat): (Vec3, (Vec3, Wind)),
        (withered, yellow): (bool, bool),
        wind: Wind,
        swing: f32,
    ) {
        let p = self.p;
        let length = blade.length;
        let (part, color, accent) = leaf_look(p, withered, yellow);
        let tip = self.sway(swing + LEAF_SWING * length);
        let full = self.out.is_full();
        let relief = if blade.three {
            &self.three
        } else {
            &self.relief
        };
        let leaf = ReliefLeaf {
            relief,
            pose: &blade.pose,
            joint: pos + blade.stalk,
            dir: blade.dir,
            normal: blade.normal,
            length,
            wind,
            // The steeper its parts stand, the more a push aside draws them out.
            sway_gain: (tip - wind.sway) / relief.loose,
            puff: Some((self.crown_centre, 0.3)),
            floor: 0.01,
        };
        // A stalk that the leaf's picture carries on beyond is a sliver next to it.
        let sides = if full && !p.leaf_shape.stalk_drawn() {
            3
        } else {
            1
        };
        let mesh = self
            .out
            .part(part, || leaf_material(p.leaf_shape, color, accent, 1));
        // A plant of single leaves keeps them all at every level.
        mesh.blade(&leaf, seat, p.leaf_shape.stalk_paint(), sides);
        // Leaves are weighed by the area of their cards, of which the blade leaves out
        // the corners.
        let card = length * length * leaf_card_aspect(p.leaf_shape, 1);
        mesh.volume += (1.0 - relief.cover()) * card * LEAF_KG_PER_M2 / GREEN_KG_PER_M3;
    }

    /// Whether the leaf with the random `number` withers at `top` of the crown, and
    /// whether it is still yellow. Both come from its own generator, drawn whether it
    /// withers or not.
    fn withering(&self, number: u64, top: f32) -> (bool, bool) {
        let p = self.p;
        if p.withered <= 0.0 {
            return (false, false);
        }
        let mut dice = Rng::new(number ^ WITHERED_SEED);
        let withers = dice.f32() < p.withered.min(1.0) * dieback(top);
        let still = STILL_YELLOW.0 + (STILL_YELLOW.1 - STILL_YELLOW.0) * top.clamp(0.0, 1.0);
        (withers, dice.f32() < still)
    }

    /// Half the width of the dome over the tree and how far down its round top reaches, metres.
    fn dome(&self) -> (f32, f32) {
        let wide = YOUNG_DOME + (DOME.0 - YOUNG_DOME) * parted(self.p);
        (wide * self.p.height, DOME.1 * self.p.height)
    }

    /// Whether a place is under the dome of [`Self::under_dome`].
    fn in_dome(&self, at: Vec3) -> bool {
        let (wide, high) = self.dome();
        let from = at - (self.summit - Vec3::Y * high);
        let out = Vec2::new(from.x, from.z) / wide;
        let up = from.y.max(0.0) / high;
        out.length_squared() + up * up <= 1.0
    }

    /// How far a branch that sets out from `from` along `way` grows before it meets the dome
    /// over the stem: half an egg as wide as [`DOME`] says, on a cylinder.
    fn under_dome(&self, from: Vec3, way: Vec3) -> f32 {
        let (wide, high) = self.dome();
        let foot = self.summit - Vec3::Y * high;
        // Where it leaves an egg squashed into a ball, whose top half ends the way up.
        let leaves = |flat: f32| {
            let scale = Vec3::new(1.0 / wide, flat / high, 1.0 / wide);
            let (at, along) = ((from - foot) * scale, way * scale);
            let (a, b) = (along.length_squared().max(1e-6), at.dot(along));
            let room = 1.0 - at.length_squared();
            ((b * b + a * room).max(0.0).sqrt() - b).max(0.0) / a
        };
        let side = leaves(0.0);
        if from.y + way.y * side <= foot.y {
            side
        } else {
            leaves(1.0)
        }
    }

    /// How long the shoot with number `index` hangs down from `from`, see
    /// [`WoodyParams::curtain`]: to within a hand or so of `floor` where it would trail.
    fn string(&self, index: usize, from: Vec3, floor: f32) -> f32 {
        let mut dice = Rng::new(
            (u64::from(self.seed) << 32)
                ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ CURTAIN_SEED,
        );
        let grown = self.p.curtain * dice.range(STRING_LENGTH.0, STRING_LENGTH.1);
        let room = ((from.y - floor) * dice.range(0.85, 1.0)).max(STUB);
        grown.min(room)
    }

    /// How far shoot `k` of branch `index` has come out while its order comes out, 0
    /// (not started) to 1, and the shoot's own number for rounding. The shoots start
    /// one after another, the last `SHOOT_STAGGER` of the way through, and all are
    /// out together when `shoots` reaches `HANDED_OVER`. By the branch's number
    /// alone, so every pass grows the same ones.
    fn shoot_out(&self, index: usize, k: u32) -> (f32, f32) {
        let through =
            ((self.p.shoots - SHORTEST_SHOOT) / (HANDED_OVER - SHORTEST_SHOOT)).clamp(0.0, 1.0);
        let mut dice = Rng::new(
            (u64::from(self.seed) << 32)
                ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(k).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                ^ SHOOT_SEED,
        );
        let late = dice.f32() * SHOOT_STAGGER;
        (((through - late) / (1.0 - late)).max(0.0), dice.f32())
    }

    /// Leaves, blossoms and fruits along one twig.
    fn foliage(
        &mut self,
        b: &Branch,
        index: usize,
        nodes: u32,
        (at, last): (&dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb), f32),
        r: &mut Rng,
    ) -> (Weight, Weight) {
        let p = self.p;
        let mut weight = Weight::default();
        let mut drag = Weight::default();
        let leaf_aspect = leaf_card_aspect(p.leaf_shape, p.leaf_spray);
        // The cards of a curtain are pieces of its strings, end to end and straight.
        let curtain = p.hang > 0.0 && p.curtain > 0.0;
        let segments = detailed(if curtain { 1.0 } else { 2.0 }, self.detail, 1);
        let mut shift = 0.0;
        for i in 0..nodes {
            let terminal = i + 1 == nodes && !curtain;
            let (slot, turn, level) = p.arrangement.place(i, false);
            let t = if terminal {
                1.0
            } else {
                // The leaves of a pair sit at the same joint.
                let own = r.f32();
                if slot == i {
                    shift = own;
                }
                if curtain {
                    // The last one ends where the string does.
                    let last = (1.0 - 0.95 * p.leaf_size / b.length.max(1e-3)).max(0.0);
                    last * (i as f32 + 0.3 * (own - 0.5)).max(0.0) / (nodes - 1).max(1) as f32
                } else {
                    TWIG_BARE + (1.0 - TWIG_BARE) * (slot as f32 + shift) / nodes as f32
                }
            };
            let (pos, twig, _, swing, limb) = at(t);
            let sway = self.sway(swing);
            let phase = b.phase;
            let (spin, base) = turn_base(twig, 0.0, level);
            let azimuth = spin + turn + r.signed() * if level { 0.25 } else { 0.5 };
            let hinge = Quat::from_axis_angle(twig, azimuth) * base;
            let spread = if terminal {
                r.range(0.0, 0.3)
            } else {
                r.range(0.7, 1.2)
            };
            // Along a shoot that hangs they are pieces of it, and hang beside it.
            let spread = if curtain {
                spread * ALONG_THE_STRING
            } else {
                spread * (1.0 - HANG_CLOSE * p.hang.clamp(0.0, 1.0))
            };
            // Where the crown runs out to a point its shoots stand close about the leader.
            let spread =
                spread * (1.0 - 0.6 * (p.crown_taper - 1.0).clamp(0.0, 1.0) * b.top.powi(4));
            let mut dir = Quat::from_axis_angle(hinge, spread) * twig;
            // Hanging foliage follows gravity rather than the twig.
            dir = (dir - Vec3::Y * p.leaf_droop * 0.6).normalize_or(dir);
            let outward = match &self.shears {
                Some(shears) => {
                    // A clipped hedge's leaves lie along its surface and face out of it.
                    let out = shears.normal(pos);
                    let across = dir.dot(out);
                    if across > 0.0 {
                        dir = (dir - out * across * FLATTEN).normalize_or(dir);
                    }
                    out
                }
                None => (pos - self.crown_centre).normalize_or(Vec3::Y),
            };
            let side = Vec3::new(outward.x, 0.0, outward.z);
            if p.leaf_rise > 0.0 {
                let stand = (Vec3::Y + side * STANDING_LEAN).normalize();
                dir = dir.lerp(stand, p.leaf_rise * STANDING).normalize_or(stand);
            }
            // The leafy shoot that starts here, which flower heads sit on.
            let mut shoot = Shoot {
                foot: pos,
                dir,
                normal: Vec3::Y,
                length: p.leaf_size,
                segments: 1,
                bend: 0.0,
                wind: Wind::new(sway, LEAF_FLUTTER, phase).with_limb(limb),
                sway_gain: 0.0,
            };
            // Heads have a generator of their own, so that a plant in blossom has the
            // twigs and the leaves it has without.
            let shoot_seed = (u64::from(self.seed) << 32)
                ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(i).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
            let mut own = Rng::new(shoot_seed ^ CORYMB_SEED);
            let mut heads = if p.flowers && p.flower_corymb && !p.flower_first {
                self.lit_share(p.flower_density, &shoot, outward, &mut own)
            } else {
                0
            };
            if heads > 0 {
                // Wood does not flutter, so a shoot with a stalk on it keeps still too.
                let single = p.flower_head <= 1;
                shoot.wind.flutter *= if single { 0.0 } else { LADEN_FLUTTER };
            }

            // So does a shoot with berries on it, which are counted here for that.
            let mut own_berries = Rng::new(shoot_seed ^ BERRY_SEED);
            let mut berries = if p.fruits && p.fruit_seat > 0.0 {
                self.lit_share(p.fruit_density, &shoot, outward, &mut own_berries)
            } else {
                0
            };
            if berries > 0 && heads == 0 {
                shoot.wind.flutter *= LADEN_FLUTTER;
            }

            if (p.leaves || pomes(p)) && p.leaf_shape.tufted() {
                let load = (&mut weight, &mut drag);
                let stem = Stem {
                    seat: pos,
                    twig,
                    dir,
                    terminal,
                    swing,
                    top: b.top,
                };
                // Its one head stands on the end of the spur, above the leaves.
                shoot = self.tuft(b, &stem, &shoot, outward, (shoot_seed, at, last), load);
                heads = heads.min(1);
            } else if p.leaves {
                let mut length = p.leaf_size * r.range(0.75, 1.2);
                if curtain && dir.y < 0.0 {
                    // The last card of a string is as long as the ground lets it be.
                    length = length.min(((pos.y - CLEAR_OF_THE_GROUND) / -dir.y).max(STUB));
                }
                weight.add(
                    length * length * leaf_aspect * LEAF_KG_PER_M2,
                    pos + dir * length * 0.5,
                );
                drag.add(
                    length * length * leaf_aspect * LEAF_COVER * LEAF_DRAG,
                    pos + dir * length * 0.5,
                );
                if self.broken == 0 {
                    self.swing = self.swing.max(swing + LEAF_SWING * length);
                }
                let tip = self.sway(swing + LEAF_SWING * length);
                // The cards along a hanging shoot face every way about it.
                let loose = r.unit_vec3() * (0.35 + 0.65 * p.hang.clamp(0.0, 1.0));
                let sky = Vec3::Y * 0.8 + outward * 0.6;
                let facing = if self.shears.is_some() {
                    // A hedge's leaves face out of it.
                    (Vec3::Y * 0.3 + outward + loose).normalize()
                } else if curtain {
                    // A card on edge does not show, so the next one down is turned from it.
                    Quat::from_rotation_y(index as f32 * GOLDEN_ANGLE + i as f32 * TURNED_NEXT)
                        * Vec3::X
                } else if p.leaf_rise > 0.0 {
                    let out = side.normalize_or(outward) + Vec3::Y * 0.35;
                    (sky.lerp(out, p.leaf_rise) + loose * 1.6).normalize_or(out)
                } else {
                    (sky + loose).normalize()
                };
                let bend = -p.leaf_droop * r.range(0.4, 1.0);
                shoot = Shoot {
                    normal: facing,
                    length,
                    sway_gain: tip - sway,
                    ..shoot
                };
                // A withering leaf yellows on the twig, then hangs on, brown, curled
                // about its midrib and drooping. Both numbers come from the leaf's own
                // generator, drawn whether it withers or not.
                let (withered, yellow) = self.withering(shoot_seed, b.top);
                let dry = withered && !yellow;
                // Berries have dropped from a shoot that is dying, and no blossom opens on
                // one that has withered.
                if withered {
                    berries = 0;
                }
                if withered && p.flower_head <= 1 {
                    heads = 0;
                }
                let (part, color, accent) = leaf_look(p, withered, yellow);
                let built = self
                    .out
                    .part(part, || {
                        leaf_material(p.leaf_shape, color, accent, p.leaf_spray)
                    })
                    .leaf(&Leaf {
                        base: pos,
                        dir,
                        normal: facing,
                        // A yellowing leaf has only begun to curl.
                        length: if dry { length * 0.85 } else { length },
                        width: length * leaf_aspect * if dry { 0.8 } else { 1.0 },
                        bend: match (withered, dry) {
                            (_, true) => bend - 0.6,
                            (true, false) => bend - 0.2,
                            _ => bend,
                        },
                        fold: match (withered, dry) {
                            (_, true) => 0.7,
                            (true, false) => 0.25,
                            _ => 0.0,
                        },
                        segments,
                        wind: shoot.wind,
                        sway_gain: tip - sway,
                        puff: Some((self.shears.map_or(self.crown_centre, |s| s.core(pos)), 0.65)),
                        // A hedge's leaves stand upright on its sides: half the card's
                        // width hangs below its midrib.
                        floor: Some(match self.shears {
                            Some(_) => 0.02 + length * leaf_aspect * 0.5,
                            None => 0.02,
                        }),
                        ..Leaf::default()
                    });
                let (length, segments) = built.unwrap_or((0.0, 1));
                shoot.length = length;
                shoot.segments = segments;
                shoot.bend = bend / segments as f32;
            }

            if heads > 0 {
                let load = (&mut weight, &mut drag);
                self.corymbs(p, &shoot, heads, outward, &mut own, load);
            }

            // Densities above 1 put several blossoms at a node.
            let mut blossoms = p.flower_density.max(0.0);
            while p.flowers && !p.flower_corymb && !p.flower_first && r.chance(blossoms.min(1.0)) {
                blossoms -= 1.0;
                let size = p.flower_size * r.range(0.75, 1.15);
                let facing = (outward + Vec3::Y * 0.5 + r.unit_vec3() * 0.7).normalize_or(Vec3::Y);
                // The blossom sits on the twig: the twig meets the card inside its outline.
                let slide = r.unit_vec3();
                let slide =
                    (slide - facing * slide.dot(facing)).normalize_or(perpendicular(facing));
                let centre = pos + slide * size * r.range(0.0, 0.3);
                weight.add(size * size * FLOWER_KG_PER_M2, centre);
                drag.add(size * size * LEAF_COVER * LEAF_DRAG, centre);
                let blossom = || MaterialSpec {
                    texture: TextureSpec::Blossom {
                        color: p.flower_color,
                        centre: p.flower_centre,
                        petals: p.flower_petals,
                        florets: 1,
                        notch: p.flower_notch,
                        blush: p.flower_blush,
                    },
                    roughness: 0.6,
                    thin: true,
                    glow: Glow::default(),
                    look: Look::default(),
                };
                // The head turns by the number a single blossom turns its card by.
                let spin = r.f32() * TAU;
                if p.flower_head > 1 {
                    if self.out.keeps_whole() {
                        self.umbel(p, pos, facing, size, spin, (sway, limb, phase), &blossom);
                    }
                } else {
                    self.out.part("flowers", blossom).card(
                        pos,
                        centre,
                        facing,
                        size,
                        spin,
                        Wind::new(sway, 0.6, phase).with_limb(limb),
                    );
                }
                if blossoms <= 0.0 {
                    break;
                }
            }

            if p.fruits && p.fruit_seat > 0.0 {
                let load = (&mut weight, &mut drag);
                self.berries(p, &shoot, berries, &mut own_berries, load);
            } else if p.fruits && !pomes(p) && r.chance(p.fruit_density) {
                let cluster = p.fruit_cluster.max(1);
                let hang =
                    pos - Vec3::Y * (p.fruit_hang + p.fruit_size * 0.5 * p.fruit_length.max(1.0));
                for c in 0..cluster {
                    let size = p.fruit_size * r.range(0.8, 1.1);
                    let jitter = if cluster == 1 {
                        Vec3::ZERO
                    } else {
                        let a = c as f32 * GOLDEN_ANGLE;
                        Vec3::new(a.cos(), -0.6 * (c as f32 / cluster as f32), a.sin()) * size * 1.5
                    };
                    // Each fruit hangs from the twig on its own stalk.
                    let stalk = (size * 0.05).max(0.0008);
                    weight.add(
                        4.0 / 3.0
                            * std::f32::consts::PI
                            * size.powi(3)
                            * 0.5
                            * (0.5 * p.fruit_length)
                            * 0.5
                            * FRUIT_KG_PER_M3,
                        hang + jitter,
                    );
                    drag.add(
                        std::f32::consts::FRAC_PI_4 * size * size * FRUIT_DRAG,
                        hang + jitter,
                    );
                    if !self.out.keeps_whole() {
                        continue;
                    }
                    self.out.part("bark", || trunk_bark(p, self.seed)).tube(
                        &[
                            TubePoint {
                                pos,
                                radius: stalk,
                                sway,
                                limb,
                            },
                            TubePoint {
                                pos: hang + jitter,
                                radius: stalk * 0.8,
                                sway,
                                limb,
                            },
                        ],
                        3,
                        Vec2::new(1.0, self.bark_v),
                        phase,
                        0.0,
                    );
                    self.out.part("fruits", || fruit_material(p)).ellipsoid(
                        hang + jitter,
                        Vec3::new(size * 0.5, size * 0.5 * p.fruit_length, size * 0.5),
                        Vec3::Y,
                        // Berries are too small to need a round outline.
                        detailed(if p.fruit_size < 0.03 { 2.0 } else { 4.0 }, self.detail, 2),
                        detailed(if p.fruit_size < 0.03 { 5.0 } else { 7.0 }, self.detail, 4),
                        Wind::new(sway, 0.0, phase).with_limb(limb),
                    );
                }
            }
        }
        (weight, drag)
    }

    /// The leaves of a tree that crowds them around the ends of its shoots, as an oak
    /// does: `leaf_spray` of them on a short shoot from the side of the twig, or on the
    /// end of the twig itself. They stand two turns to five leaves, or in pairs. The lowest are the
    /// largest and spread or droop, those above are smaller and stand up from the middle,
    /// and all turn their faces to the light. A leaf that would cut through one that is
    /// there already, or through its own twig, is moved, made smaller or left out. Returns
    /// where a head of flowers stands on it.
    fn tuft(
        &mut self,
        b: &Branch,
        stem: &Stem,
        shoot: &Shoot,
        outward: Vec3,
        (number, at, last): (u64, &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb), f32),
        (weight, drag): (&mut Weight, &mut Weight),
    ) -> Shoot {
        let p = self.p;
        let size = p.leaf_size;
        let habit = tuft::Habit::of(p.leaf_shape);
        let mut r = Rng::new(number ^ TUFT_SEED);
        let sky = (Vec3::Y * 0.8 + outward * 0.6).normalize_or(Vec3::Y);
        let (withered, yellow) = self.withering(number, stem.top);
        let dry = withered && !yellow;
        // The shoot bends up to the light.
        let axis = (stem.dir + sky * if stem.terminal { 0.35 } else { 0.55 }).normalize_or(sky);
        let long = if stem.terminal {
            0.0
        } else {
            size * r.range(habit.shoot.0, habit.shoot.1)
        };
        let end = stem.seat + axis * long;
        let reach = stem.swing + LEAF_SWING * long;
        let sway = self.sway(reach);
        let foot_limb = shoot.wind.limb;
        // The shoot turns about its foot in the wind, and is not drawn out.
        let turned = |sway: f32| foot_limb.and(axis, sway - shoot.wind.sway);
        let limb = turned(sway);
        if long > 0.0 {
            let radius = (size * habit.stout).max(0.0008);
            let (name, material) = self.bark_of(b);
            self.out.part(name, material).spike(
                TubePoint {
                    pos: stem.seat,
                    radius,
                    sway: shoot.wind.sway,
                    limb: foot_limb,
                },
                TubePoint {
                    pos: end,
                    radius: 0.0,
                    sway,
                    limb,
                },
                3,
                Vec2::ONE,
                shoot.wind.phase,
            );
            // Shoots as long as a leaf get in the way of the leaves around them.
            if habit.shoots_block && self.muted == self.unseen {
                self.wood.push((stem.seat, end, radius));
            }
        }
        let step = if stem.terminal {
            size * habit.step
        } else {
            (size * habit.step).min(long * 0.8)
        };
        let across = perpendicular(axis);
        let beside = axis.cross(across);
        let first = r.f32() * TAU;
        let first = if habit.paired {
            // The lowest pair opens to the two sides of the twig the shoot stands on, or one
            // of the two would point back into it; that at the end of a twig lies level.
            let twig = if stem.terminal { Vec3::Y } else { stem.twig };
            let side = axis.cross(twig).normalize_or(across);
            side.dot(beside).atan2(side.dot(across)) + (first / TAU - 0.5) * 0.6
        } else {
            first
        };
        let light = match self.known.canopy {
            Some(canopy) => canopy.light_at(end),
            None => 0.7,
        };
        // A shoot in the shade has fewer leaves, larger and flatter ones.
        let shade = 1.0 - (light / tuft::SUNLIT).clamp(0.0, 1.0);
        let count = p.leaf_spray.max(1) as f32 + r.below(3) as f32 - 1.0;
        // So has a twig of an order that is still short.
        let short = if b.level >= p.levels {
            1.0 - p.shoots.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let count = count * (1.0 - tuft::SPARSE * shade) * (1.0 - tuft::SHORT * short);
        let count = if habit.paired {
            // The least a shoot unfolds is one pair.
            2 * (count * 0.5).round().max(1.0) as u32
        } else {
            count.round().max(1.0) as u32
        };
        let size = size * (1.0 + tuft::LARGER * shade);
        let (part, color, accent) = leaf_look(p, withered, yellow);
        // The leaves in the sun turn first.
        let late = p.leaf_late > 0.0 && !withered && {
            let own = Rng::new(number ^ LATE_SEED).signed() * 0.24;
            sunned(light, stem.top) + own < p.leaf_late
        };
        let (part, color, accent) = if late {
            (
                season::SHADED_LEAVES,
                mix3(LATE_LEAF, color, LATE_OWN),
                mix3(LATE_LEAF_EDGE, accent, LATE_OWN),
            )
        } else {
            (part, color, accent)
        };
        let card = leaf_card_aspect(p.leaf_shape, 1);
        // The joint below the end of the twig, where its last stretch starts. The leaves of an
        // oak or an apple sit so close to the end that it may be the one below that.
        let below = at(if habit.paired { last } else { 0.4 });
        let mut near = std::mem::take(&mut self.near);
        self.tufts.around(end, &mut near);
        if pomes(p) && !stem.terminal && !withered {
            let wind = Wind::new(sway, 0.0, shoot.wind.phase).with_limb(limb);
            let mut own = Rng::new(number ^ BERRY_SEED);
            self.pomes(
                stem,
                (end, axis),
                outward,
                wind,
                &mut near,
                &mut own,
                (weight, drag),
            );
        }
        let count = if p.leaves { count } else { 0 };
        let relief = if shade > tuft::FLAT {
            &self.shaded
        } else {
            &self.relief
        };
        for k in 0..count {
            // 0 for the lowest leaf, 1 for the highest.
            let (up, azimuth) = if habit.paired {
                let pair = k / 2;
                let last = (count.div_ceil(2) - 1).max(1);
                let turn = pair as f32 * 0.25 + (k % 2) as f32 * 0.5;
                (pair as f32 / last as f32, first + turn * TAU)
            } else {
                (
                    k as f32 / (count - 1).max(1) as f32,
                    first + k as f32 * TAU * 0.4 + (k / 5) as f32 * TAU * 0.1,
                )
            };
            let azimuth = azimuth + r.signed() * 0.2;
            let open = habit.open.0 + (habit.open.1 - habit.open.0) * up + r.signed() * 0.16;
            let own = size * (1.0 - habit.dwindle * up * up) * r.range(0.82, 1.14);
            // It swings as the wood does where it sits: a twig's tip swings further.
            let back = step * (1.0 - up);
            let (foot, reach, limb) = if stem.terminal {
                let share = (back / end.distance(below.0).max(1e-6)).min(1.0);
                (
                    end.lerp(below.0, share),
                    reach + (below.3 - reach) * share,
                    foot_limb.lerp(below.4, share),
                )
            } else {
                let reach = reach - LEAF_SWING * back;
                (end - axis * back, reach, turned(self.sway(reach)))
            };
            let sway = self.sway(reach);
            let pose = if dry {
                Pose::dry(&mut r)
            } else {
                Pose::of(p.leaf_relief, p.leaf_droop, light, &mut r)
            };
            // How high it lies over its plane where it is drawn.
            let heights = relief.heights(&pose);
            let off = relief.height(&heights, Vec2::ZERO);
            let drawn = |at: Vec2| relief.height(&heights, at) - off;
            let drawn = habit.wary.then_some(&drawn as &dyn Fn(Vec2) -> f32);
            // How it lies as it comes, and what it tries where that is taken.
            let found = tuft::TRIES.iter().find_map(|&(turn, lift, scale)| {
                let (sin, cos) = (azimuth + turn).sin_cos();
                let out = across * cos + beside * sin;
                let (sin, cos) = (open - lift).sin_cos();
                let dir = axis * cos + out * sin - Vec3::Y * p.leaf_droop * 0.5 * sin.max(0.0);
                let dir = dir.normalize_or(out);
                let face = axis * sin - out * cos + sky * habit.level;
                let normal = face
                    .reject_from_normalized(dir)
                    .normalize_or(perpendicular(dir));
                let length = own * scale;
                let blade = Kite::new(foot, (dir, normal), length, &pose, habit, drawn);
                let clear = stem.terminal || blade.clear_of(stem.seat, stem.twig);
                let clear = clear && self.known.wood.is_none_or(|wood| wood.clears(&blade));
                (clear && !tuft::taken(&blade, &near)).then_some((dir, normal, length, blade))
            });
            let Some((dir, normal, length, blade)) = found else {
                continue;
            };
            near.push(blade);
            if self.gone == 0 {
                self.tufts.add(blade);
            }
            let area = length * length * card;
            let centre = foot + dir * length * 0.55;
            weight.add(area * LEAF_KG_PER_M2, centre);
            drag.add(area * LEAF_COVER * LEAF_DRAG, centre);
            if self.broken == 0 {
                self.swing = self.swing.max(reach + LEAF_SWING * length);
            }
            let tip = self.sway(reach + LEAF_SWING * length);
            let leaf = ReliefLeaf {
                relief,
                pose: &pose,
                joint: foot,
                dir,
                normal,
                length,
                wind: Wind {
                    sway,
                    limb,
                    ..shoot.wind
                },
                sway_gain: tip - sway,
                puff: Some((self.crown_centre, 0.35)),
                floor: 0.01,
            };
            let mesh = self
                .out
                .part(part, || leaf_material(p.leaf_shape, color, accent, 1));
            let drawn = if mesh.form.is_plain() {
                mesh.blade(&leaf, (foot, leaf.wind), (0.0, 0.0), 0)
            } else {
                // A leaf with a form of its own is a sheet, as on every other plant.
                let sheet = Leaf {
                    base: foot,
                    dir,
                    normal,
                    length,
                    width: length * card,
                    segments: 2,
                    wind: leaf.wind,
                    sway_gain: leaf.sway_gain,
                    puff: leaf.puff,
                    floor: Some(leaf.floor),
                    ..Leaf::default()
                };
                mesh.leaf(&sheet).is_some()
            };
            if drawn {
                mesh.volume += (1.0 - relief.cover()) * area * LEAF_KG_PER_M2 / GREEN_KG_PER_M3;
            }
        }
        self.near = near;
        Shoot {
            foot: end + axis * p.leaf_size * tuft::HEAD,
            dir: across,
            normal: axis,
            length: shoot.length.min(p.leaf_size * 0.1),
            segments: 1,
            bend: 0.0,
            wind: Wind::new(self.sway(reach), 0.0, shoot.wind.phase).with_limb(limb),
            sway_gain: 0.0,
        }
    }

    /// The apples of the spur that ends at `end`, if it bears: each hangs on a short stalk of
    /// its own, its red side out of the crown. One that has no room there is left out, and
    /// the leaves that are laid after it keep out of it.
    #[allow(clippy::too_many_arguments)]
    fn pomes(
        &mut self,
        stem: &Stem,
        (end, axis): (Vec3, Vec3),
        outward: Vec3,
        wind: Wind,
        near: &mut Vec<Kite>,
        r: &mut Rng,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        // The young shoots at the top of the crown make wood and leaves.
        let high = ((outward.y - 0.5) / 0.4).clamp(0.0, 1.0);
        if !r.chance(p.fruit_density * (1.0 - 0.95 * high * high * (3.0 - 2.0 * high))) {
            return;
        }
        let count = 1 + r.below(p.fruit_cluster.max(1));
        let level = Vec3::new(axis.x, 0.0, axis.z).normalize_or(Vec3::X);
        for k in 0..count {
            let size = p.fruit_size * r.range(0.8, 1.1);
            let long = size * p.fruit_length;
            let away = Quat::from_rotation_y(k as f32 * TAU / count as f32) * level;
            let beside = if count > 1 { 0.62 } else { 0.2 } * p.fruit_size;
            let drop = p.fruit_hang * r.range(0.6, 1.2);
            let up = (Vec3::Y - away * 0.25 + r.unit_vec3() * 0.2).normalize_or(Vec3::Y);
            let top = end + away * beside - Vec3::Y * drop;
            let centre = top - up * long * 0.3;
            let turn = r.signed() * 1.1;
            let whole = self.out.keeps_whole();
            let off = centre - stem.seat;
            let clear = off.reject_from_normalized(stem.twig).length() > size * 0.54
                && (self.known.wood).is_none_or(|wood| wood.clears_ball(centre, size * 0.5));
            let room = Kite::ball(centre, size * 0.62);
            if !clear || centre.y < size || room.iter().any(|flat| tuft::taken(flat, near)) {
                continue;
            }
            near.extend(room);
            if self.gone == 0 {
                for flat in room {
                    self.tufts.add(flat);
                }
            }
            weight.add(
                std::f32::consts::FRAC_PI_6 * size * size * long * FRUIT_KG_PER_M3,
                centre,
            );
            drag.add(
                std::f32::consts::FRAC_PI_4 * size * size * FRUIT_DRAG,
                centre,
            );
            if !whole {
                continue;
            }
            let sun = Quat::from_rotation_y(turn) * Vec3::new(outward.x, 0.0, outward.z);
            let sectors = detailed(8.0, self.detail, 5);
            let mesh = self.out.part("fruits", || fruit_material(p));
            mesh.pome(
                (centre, up, sun),
                (size, long),
                p.fruit_dimple,
                sectors,
                wind,
            );
            // Its stalk goes with it in winter, so it is drawn on the same picture.
            let point = |pos: Vec3, radius: f32| TubePoint {
                pos,
                radius,
                sway: wind.sway,
                limb: wind.limb,
            };
            let reach = end.distance(top).max(1e-4);
            mesh.spike(
                point(end, (size * 0.03).max(0.0008)),
                point(top, 0.0),
                3,
                Vec2::new(1.0, 0.9 * POME_STALK / reach),
                wind.phase,
            );
        }
    }

    /// How many flower heads or clusters of berries a leafy shoot bears: `density` of
    /// them on average where the crown faces the open sky, and hardly any in its shade
    /// and on its underside.
    fn lit_share(&self, density: f32, shoot: &Shoot, outward: Vec3, r: &mut Rng) -> u32 {
        // Without a picture of the crown's shade, which way the shoot faces stands in.
        let light = match self.known.canopy {
            Some(canopy) => canopy.light_at(shoot.foot + shoot.dir * shoot.length * 0.5),
            None => 0.5 + 0.5 * outward.y,
        };
        let sun = ((light - BLOOM_LIGHT.0) / (BLOOM_LIGHT.1 - BLOOM_LIGHT.0)).clamp(0.0, 1.0);
        let sun = sun * (0.15 + 0.85 * (outward.y + 0.9).clamp(0.0, 1.0));
        let heads = density.max(0.0) * (0.02 + 0.98 * sun);
        heads.floor() as u32 + u32::from(r.chance(heads.fract()))
    }

    /// The `count` flower heads of one leafy shoot, each drawn whole on a low dome. They
    /// sit along it to the left and the right in turn, over its leaves, and face the
    /// light. A level of detail that leaves the shoot out, with a length of 0, leaves
    /// them out too.
    fn corymbs(
        &mut self,
        p: &WoodyParams,
        shoot: &Shoot,
        count: u32,
        outward: Vec3,
        r: &mut Rng,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let normal = (shoot.normal - shoot.dir * shoot.normal.dot(shoot.dir))
            .normalize_or(perpendicular(shoot.dir));
        let across = shoot.dir.cross(normal).normalize();
        let mut side = if r.chance(0.5) { 1.0 } else { -1.0 };
        let single = p.flower_head <= 1;
        for k in 0..count {
            let size = p.flower_size * r.range(0.75, 1.15);
            // A single blossom opens near the end of its shoot, heads all along it.
            let (first, along) = if single { (0.55, 0.4) } else { (0.08, 0.72) };
            let t = first + along * (k as f32 + r.f32()) / count as f32;
            // A far leaf is one straight piece, whose middle swings unlike its ends: there
            // a blossom keeps close to the tip, so that a storm does not part them. A
            // head too small to bridge the gap keeps close to the foot, which is still.
            let stalked = single && self.out.is_full();
            let small = !self.out.is_full() && size < SMALL_HEAD * shoot.length;
            let t = if small && !single {
                0.1 * t
            } else if single && !stalked {
                1.0 - 0.25 * (1.0 - t)
            } else {
                t
            };
            let (pos, up, limb) = shoot.at(t, across, normal);
            let axis =
                (up + across * side * 0.15 + outward * 0.2 + r.unit_vec3() * 0.15).normalize_or(up);
            // Beside the shoot, where its spurs end. The card passes through the dome, however the head is tilted: so it never hangs loose over the leaves,
            // even when they flutter.
            let shoot_at = pos;
            let pos = pos + across * side * size * r.range(0.2, 0.5);
            // A head is a dome, a single blossom a cup on a stalk of its own, clear of
            // the leaves. Lower levels of detail leave the stalk out and draw the
            // blossom as they draw a head.
            let (centre, rise) = if stalked {
                (pos + axis * size * 0.42, -size * 0.2)
            } else {
                let sunk = if single { 0.12 } else { 0.04 };
                (pos - axis * size * sunk, size * 0.35)
            };
            weight.add(size * size * FLOWER_KG_PER_M2, centre);
            drag.add(size * size * LEAF_COVER * LEAF_DRAG, centre);
            let wind = Wind::new(
                shoot.wind.sway + shoot.sway_gain * t,
                shoot.wind.flutter * t,
                shoot.wind.phase,
            )
            .with_limb(limb);
            side = -side;
            if shoot.length <= 0.0 {
                continue;
            }
            if stalked {
                // From just behind the card, so that it stays on it in the wind. A part
                // of its own, in the bark's picture: it hangs from a leaf, so a season
                // that takes the blossom or the leaves off takes it too (see `season`).
                let foot = shoot_at - up * size * 0.12;
                let stalk = [(foot, 0.0009), (centre + axis * rise, 0.0012)];
                self.out
                    .part(season::FLOWER_STALKS, || trunk_bark(p, self.seed))
                    .tube(
                        &stalk.map(|(pos, radius)| TubePoint {
                            pos,
                            radius,
                            sway: wind.sway,
                            limb,
                        }),
                        3,
                        Vec2::new(1.0, self.bark_v),
                        shoot.wind.phase,
                        0.0,
                    );
            }
            self.out.part("flowers", || blossom_material(p)).domed_card(
                pos,
                centre,
                axis,
                size,
                rise,
                r.f32() * TAU,
                wind,
            );
        }
    }

    /// The bunches of blossom that a plant which flowers before its leaves bears on branch
    /// `b`, `length` long: `p.flower_density` to a metre of it wherever it is thin enough to
    /// have short shoots, each a ball of flowers on one of those, turned a golden angle from
    /// the last, so that they stand on every side of it.
    fn bunches(
        &mut self,
        b: &Branch,
        index: usize,
        length: f32,
        socket: &dyn Fn(f32) -> organs::Socket,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        let mut r = Rng::new(
            (u64::from(self.seed) << 32)
                ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ CORYMB_SEED,
        );
        let many = p.flower_density.max(0.0) * length * self.detail.clamp(0.5, 1.5);
        let count = (many + r.f32()).floor() as u32;
        let first = r.f32() * TAU;
        for k in 0..count {
            let mut r = r.fork();
            let at = socket((k as f32 + r.f32()) / count as f32);
            if at.radius > BUNCH_WOOD {
                continue;
            }
            let size = p.flower_size * r.range(0.8, 1.15);
            let turn = first + k as f32 * GOLDEN_ANGLE + r.signed() * 0.4;
            let out = Quat::from_axis_angle(at.dir, turn) * perpendicular(at.dir);
            let along = (out + at.dir * r.signed() * 0.35).normalize_or(out);
            // It faces any way about its short shoot, so that some of them show their broad
            // side wherever one looks from.
            let normal = Quat::from_axis_angle(along, r.f32() * TAU) * perpendicular(along);
            let centre = at.pos + along * size * BUNCH_SEAT;
            weight.add(size * size * FLOWER_KG_PER_M2, centre);
            drag.add(size * size * LEAF_COVER * LEAF_DRAG, centre);
            let wind = Wind::new(self.sway(at.swing), 0.0, b.phase).with_limb(at.limb);
            self.out.part("flowers", || blossom_material(p)).bunch_card(
                at.pos,
                along,
                normal,
                (size, BUNCH_SEAT, BUNCH_FOLD),
                r.below(4),
                wind,
                (self.crown_centre, BUNCH_PUFF),
            );
        }
    }

    /// The `count` clusters of berries of a leafy shoot, see [`WoodyParams::fruit_seat`]:
    /// each `p.fruit_cluster` berries drawn on one domed card, which the card of the
    /// shoot passes through.
    fn berries(
        &mut self,
        p: &WoodyParams,
        shoot: &Shoot,
        count: u32,
        r: &mut Rng,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let normal = (shoot.normal - shoot.dir * shoot.normal.dot(shoot.dir))
            .normalize_or(perpendicular(shoot.dir));
        let across = shoot.dir.cross(normal).normalize();
        let berries = p.fruit_cluster.max(1);
        let width = crate::texture::berry_cluster(berries) * p.fruit_size;
        let mut side = if r.chance(0.5) { 1.0 } else { -1.0 };
        for k in 0..count {
            let size = width * r.range(0.8, 1.15);
            let t = p.fruit_seat.min(1.0) * (0.12 + 0.88 * (k as f32 + r.f32()) / count as f32);
            // A far shoot is one straight piece whose middle swings unlike its foot.
            let t = if self.out.is_full() { t } else { 0.1 * t };
            let (pos, up, limb) = shoot.at(t, across, normal);
            let axis = (up + across * side * 0.3 + r.unit_vec3() * 0.25).normalize_or(up);
            // The card of the shoot passes through the dome.
            let pos = pos + across * side * size * r.range(0.0, 0.2);
            side = -side;
            let volume = std::f32::consts::FRAC_PI_6
                * p.fruit_size.powi(3)
                * p.fruit_length
                * berries as f32;
            weight.add(volume * FRUIT_KG_PER_M3, pos);
            drag.add(size * size * FRUIT_DRAG * 0.5, pos);
            if shoot.length <= 0.0 {
                continue;
            }
            let wind = Wind::new(
                shoot.wind.sway + shoot.sway_gain * t,
                shoot.wind.flutter * t,
                shoot.wind.phase,
            )
            .with_limb(limb);
            let mesh = self.out.part("fruits", || MaterialSpec {
                texture: TextureSpec::Berries {
                    color: p.fruit_color,
                    blush: p.fruit_blush,
                    count: berries,
                },
                // The berries have their light spots drawn on.
                roughness: 0.95,
                thin: true,
                glow: Glow::default(),
                look: Look::default(),
            });
            mesh.domed_card(
                pos,
                pos - axis * size * 0.05,
                axis,
                size,
                size * 0.4,
                r.f32() * TAU,
                wind,
            );
            mesh.volume += volume;
        }
    }

    /// The panicle at the end of side shoot `b` (see [`WoodyParams::panicle`]): an axis that
    /// goes on from the shoot, with a berry or a flower on a stalk at every turn, the lower
    /// stalks longer. The one at the end ripens first. The [`Mosaic`] has found it a place.
    fn panicle(
        &mut self,
        b: &Branch,
        index: usize,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb),
        drawn: Option<&[TubePoint]>,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        let number = (u64::from(self.seed) << 32)
            ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ PANICLE_SEED;
        let mut r = Rng::new(number);
        let (own, which) = (r.f32(), r.f32());
        let fruits = p.fruits && own < p.fruit_density;
        let flowers = p.flowers && own < p.flower_density;
        // Flowers open as the first berries ripen: a plant with both bears them apart.
        let (berries, count, size) = match (fruits, flowers) {
            (false, false) => return,
            (true, false) => (true, p.fruit_cluster, p.fruit_size),
            (false, true) => (false, p.flower_head, p.flower_size),
            (true, true) if which < 0.5 => (true, p.fruit_cluster, p.fruit_size),
            (true, true) => (false, p.flower_head, p.flower_size),
        };
        let (pos, along, _, swing, limb) = at(1.0);
        let full = p.panicle * r.range(0.75, 1.2);
        let count = ((count.max(2) as f32 * r.range(0.6, 1.25)).round() as u32).max(2);
        let mass = if berries {
            FRUIT_KG_PER_M3
                * std::f32::consts::FRAC_PI_6
                * size.powi(3)
                * p.fruit_length
                * count as f32
        } else {
            size * size * FLOWER_KG_PER_M2 * count as f32
        };
        let placed = match self.known.mosaic {
            None => {
                let dir = (along + Vec3::Y * 0.6).normalize_or(along);
                if self.muted == self.unseen {
                    self.bearers.push(Bearer {
                        twig: index,
                        node: 0,
                        pos,
                        dir,
                        length: full,
                        reach: full * 0.7 * PEDICEL.0 + size * 0.6,
                        aside: mosaic::ASIDE_MOST,
                        hang: None,
                    });
                }
                Some((dir, full))
            }
            Some(mosaic) => mosaic.panicle(index, 0).filter(|&(dir, length)| {
                let (from, to) = (pos + dir * length * 0.1, pos + dir * length);
                !mosaic.near(from, length).leaf_at(from, to, 0.001)
            }),
        };
        let Some((dir, length)) = placed else { return };
        let middle = pos + dir * length * 0.6;
        weight.add(mass, middle);
        drag.add(
            size * size * count as f32 * FRUIT_DRAG * std::f32::consts::FRAC_PI_4,
            middle,
        );
        let Some(mosaic) = self.known.mosaic else {
            return;
        };
        let wind = Wind::new(self.sway(swing), 0.0, b.phase).with_limb(limb);
        let (seat, held) = drawn.map_or((pos, wind), |path| seated(path, pos, wind));
        let side = perpendicular(dir);
        let other = dir.cross(side);
        let spin = r.f32() * TAU;
        // The axis bends a little at its middle.
        let bow = (side * r.signed() + other * r.signed()) * length * 0.04;
        // Further away it is drawn straight.
        let bow = if self.out.is_full() { bow } else { Vec3::ZERO };
        let axis = |t: f32| seat + dir * length * 0.92 * t + bow * (4.0 * t * (1.0 - t));
        let whole = self.out.is_full();
        let far = self.relief.is_flat();
        let (bark, bark_of) = self.bark_of(b);
        let joints: &[f32] = if whole { &[0.0, 0.5, 1.0] } else { &[0.0, 1.0] };
        let wood = |pos: Vec3, radius: f32, wind: Wind| TubePoint {
            pos,
            radius,
            sway: wind.sway,
            limb: wind.limb,
        };
        let path: Vec<TubePoint> = joints
            .iter()
            .map(|&t| {
                let wind = if t == 0.0 { held } else { wind };
                wood(axis(t), 0.0013 - 0.0005 * t, wind)
            })
            .collect();
        let mesh = self.out.part(bark, bark_of);
        let round = Vec2::new(1.0, self.bark_v);
        mesh.tube(&path, 3, round, b.phase, 0.0);
        let mut heads = Vec::with_capacity(count as usize);
        for k in 0..count {
            let last = k + 1 == count;
            let up = k as f32 / (count - 1) as f32;
            let t = mosaic::BARE_STALK + (1.0 - mosaic::BARE_STALK) * up;
            let (turn, jitter, chance) = (r.signed() * 0.4, r.range(0.8, 1.2), r.f32());
            let a = spin + k as f32 * GOLDEN_ANGLE + turn;
            let out = side * a.cos() + other * a.sin();
            // The lower stalks stand out, the upper ones close up round the end.
            let lean = if last {
                0.0
            } else {
                (72.0 - 34.0 * up).to_radians()
            };
            let way = out * lean.sin() + dir * lean.cos() - Vec3::Y * 0.12;
            let way = way.normalize_or(dir);
            let from = axis(t);
            let stalk = length * (PEDICEL.0 + (PEDICEL.1 - PEDICEL.0) * up) * jitter;
            let to = from + way * if last { length * 0.06 } else { stalk };
            // One that would stand in a leaf has dropped.
            let radius = size * if berries { 0.58 } else { 0.5 };
            let centre = to + way * if berries { size * 0.47 } else { 0.0 };
            let near = mosaic.near(centre, radius + from.distance(centre));
            if near.leaf_in(centre, radius) || near.leaf_at(from, to, 0.0) {
                continue;
            }
            // Where the stalks are too thin to draw, the berries sit on the axis.
            let to = if far { from } else { to };
            heads.push((from, to, way, up, chance));
        }
        if !far {
            for &(from, to, way, ..) in &heads {
                // It runs to a point inside the berry.
                let end = to + way * size * 0.25;
                mesh.spike(
                    wood(from, 0.0009, wind),
                    wood(end, 0.0, wind),
                    3,
                    round,
                    b.phase,
                );
            }
        }
        for (k, &(_, to, way, up, chance)) in heads.iter().enumerate() {
            // Far away every other one, larger, has to do.
            if far && k % 2 == 1 {
                continue;
            }
            let grow = if far { 1.35 } else { 1.0 };
            let open = berries || chance < 0.62;
            let ripe = if berries {
                let ahead = 0.1 + 0.42 * up + 0.48 * chance;
                [0.2, 0.56, 0.64].iter().filter(|&&at| ahead > at).count()
            } else {
                0
            };
            if open && !berries {
                let facing = (way + Vec3::Y * 0.35).normalize_or(way);
                let size = size * grow * (0.85 + 0.3 * up);
                self.out
                    .part("flowers", || MaterialSpec {
                        texture: TextureSpec::Blossom {
                            color: p.flower_color,
                            centre: p.flower_centre,
                            petals: p.flower_petals,
                            florets: 1,
                            notch: p.flower_notch,
                            blush: p.flower_blush,
                        },
                        roughness: 0.6,
                        thin: true,
                        glow: Glow::default(),
                        look: Look::default(),
                    })
                    .domed_card(
                        to,
                        to + facing * size * 0.16,
                        facing,
                        size,
                        -size * 0.16,
                        chance * 40.0,
                        wind,
                    );
                continue;
            }
            // A bud is as large as a berry that has just set.
            let size = if berries { size } else { p.fruit_size };
            let size = size * grow * [0.58, 0.82, 0.95, 1.0][ripe] * (0.9 + 0.2 * chance);
            let radii = Vec3::new(0.5, 0.5 * p.fruit_length, 0.5) * size;
            let column = ripe as f32 / RIPENESS as f32;
            let u_range = (column, column + 1.0 / RIPENESS as f32);
            let centre = to + way * radii.y * 0.9;
            let mesh = self.out.part("fruits", || MaterialSpec {
                texture: TextureSpec::Drupes {
                    color: p.fruit_color,
                    blush: p.fruit_blush,
                },
                roughness: 0.32,
                thin: false,
                glow: Glow::default(),
                look: Look::default(),
            });
            if whole {
                mesh.ellipsoid_in(centre, radii, -way, 3, 6, u_range, wind);
            } else {
                mesh.diamond_in(centre, radii.x, -way, u_range, wind);
            }
        }
    }

    /// The head at the end of a twig, of whichever kind the plant bears.
    fn head(
        &mut self,
        b: &Branch,
        index: usize,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb),
        drawn: Option<&[TubePoint]>,
        carried: (&mut Weight, &mut Weight),
    ) {
        if corymbs(self.p) {
            self.corymb(b, index, at, drawn, carried);
        } else if candles(self.p) {
            self.candle(b, index, at, drawn, carried);
        }
    }

    /// The head at the end of twig `b` (see [`WoodyParams::corymb`]): a stalk from the end of
    /// the twig and, on one domed card, the berries that hang under its end or the flowers
    /// that stand on it. Twigs in the light bear. The [`Mosaic`] has found it a place.
    fn corymb(
        &mut self,
        b: &Branch,
        index: usize,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb),
        drawn: Option<&[TubePoint]>,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        let number = (u64::from(self.seed) << 32)
            ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ HEAD_SEED;
        let mut r = Rng::new(number);
        let (own, which, spin) = (r.f32(), r.f32(), r.f32() * TAU);
        let (wide, long, tilt) = (r.range(0.8, 1.15), r.range(0.75, 1.2), r.unit_vec3());
        let (pos, along, _, swing, limb) = at(1.0);
        let light = self.known.canopy.map_or(0.6, |c| c.light_at(pos));
        let sun = ((light - BLOOM_LIGHT.0) / (BLOOM_LIGHT.1 - BLOOM_LIGHT.0)).clamp(0.02, 1.0);
        let own = own / sun;
        let fruits = p.fruits && own < p.fruit_density;
        let flowers = p.flowers && own < p.flower_density;
        let berries = match (fruits, flowers) {
            (false, false) => return,
            (true, true) => which < 0.5,
            (fruits, _) => fruits,
        };
        let count = p.fruit_cluster.max(1);
        let size = wide
            * if berries {
                crate::texture::berry_cluster(count) * p.fruit_size
            } else {
                p.flower_size
            };
        let length = p.corymb * long;
        let outward = (pos - self.crown_centre).normalize_or(Vec3::Y);
        // Berries pull their stalk level and hang under its end, flowers stand on it. The
        // picture is within half its width of its middle.
        let (like, under, reach) = if berries {
            let like = along + outward * 0.5 - Vec3::Y * 0.4;
            (like.normalize_or(along), 0.4 * size, 0.5 * size)
        } else {
            let like = along + Vec3::Y * 1.2 + outward * 0.3;
            (like.normalize_or(Vec3::Y), -0.1 * size, 0.42 * size)
        };
        // Berries face out of the crown and a little down, flowers the sky.
        let facing = if berries {
            outward - Vec3::Y * 0.3 + tilt * 0.25
        } else {
            Vec3::Y + outward * 0.4 + tilt * 0.15
        };
        let facing = facing.normalize_or(Vec3::Y);
        let rise = size * if berries { HEAD_RISE.0 } else { HEAD_RISE.1 };
        // The twig bends under the head it set out to bear, whether or not the leaves
        // leave room for it: they were laid out round the twig bent so.
        let middle = pos + like * length - Vec3::Y * under;
        if berries {
            let volume =
                std::f32::consts::FRAC_PI_6 * p.fruit_size.powi(3) * p.fruit_length * count as f32;
            weight.add(volume * FRUIT_KG_PER_M3, middle);
            drag.add(size * size * FRUIT_DRAG * 0.5, middle);
        } else {
            weight.add(size * size * FLOWER_KG_PER_M2, middle);
            drag.add(size * size * LEAF_COVER * LEAF_DRAG, middle);
        }
        // The stalk starts where the twig is drawn to, which can be short of its end.
        let wind = Wind::new(self.sway(swing), 0.0, b.phase).with_limb(limb);
        let (seat, held) = drawn.map_or((pos, wind), |path| seated(path, pos, wind));
        let placed = match self.known.mosaic {
            None => {
                if self.muted == self.unseen {
                    self.bearers.push(Bearer {
                        twig: index,
                        node: 0,
                        pos,
                        dir: like,
                        length,
                        reach,
                        aside: mosaic::ASIDE_MOST,
                        hang: Some((under, under)),
                    });
                }
                Some((like, length))
            }
            // A twig too dark to keep a leaf does not bear, nor one whose stalk would
            // run through a leaf.
            Some(mosaic) => mosaic.panicle(index, 0).filter(|&(dir, length)| {
                let end = seat + dir * length;
                let top = end - Vec3::Y * under + facing * rise * 0.5;
                let near = mosaic.near(end, seat.distance(end) + size);
                mosaic.feeds(index)
                    && !near.leaf_at(seat.lerp(end, 0.1), end, STALK_CLEAR)
                    && !near.leaf_at(end, top, STALK_CLEAR)
            }),
        };
        let Some((dir, length)) = placed else { return };
        if self.known.mosaic.is_none() {
            return;
        }
        let end = seat + dir * length;
        let middle = end - Vec3::Y * under;
        // The card's foot lies behind the middle of the head, its top before it.
        let foot = middle - facing * rise * 0.5;
        let (bark, bark_of) = self.bark_of(b);
        let wood = |pos: Vec3, radius: f32, wind: Wind| TubePoint {
            pos,
            radius,
            sway: wind.sway,
            limb: wind.limb,
        };
        // The stalk runs to the top of the dome, from whichever side it comes: the card
        // has no floor to pass through.
        let top = foot + facing * rise;
        let round = Vec2::new(1.0, self.bark_v);
        let whole = self.out.is_full();
        let mesh = self.out.part(bark, bark_of);
        if whole {
            let path = [
                wood(seat, 0.0016, held),
                wood(end, 0.0012, wind),
                wood(top, 0.0006, wind),
            ];
            mesh.twig(&path, &[], 3, round, b.phase, 0.0);
        } else {
            // Further away one straight piece holds the head to its twig.
            mesh.spike(
                wood(seat, 0.0016, held),
                wood(top, 0.0, wind),
                3,
                round,
                b.phase,
            );
        }
        if berries {
            let volume =
                std::f32::consts::FRAC_PI_6 * p.fruit_size.powi(3) * p.fruit_length * count as f32;
            let mesh = self.out.part("fruits", || MaterialSpec {
                texture: TextureSpec::Berries {
                    color: p.fruit_color,
                    blush: p.fruit_blush,
                    count,
                },
                // The berries have their light spots drawn on.
                roughness: 0.95,
                thin: true,
                glow: Glow::default(),
                look: Look::default(),
            });
            mesh.domed_card(end, foot, facing, size, rise, spin, wind);
            mesh.volume += volume;
        } else {
            self.out
                .part("flowers", || blossom_material(p))
                .domed_card(end, foot, facing, size, rise, spin, wind);
        }
    }

    /// What ends twig `b` (see [`WoodyParams::candle`]): a panicle of flowers that stands
    /// upright on the end of the twig, whichever way that points, or the few fruits that
    /// are left of it in autumn, hanging there on its stalk. The [`Mosaic`] has found it
    /// a place, and the leaves keep clear of it.
    fn candle(
        &mut self,
        b: &Branch,
        index: usize,
        at: &dyn Fn(f32) -> (Vec3, Vec3, f32, f32, Limb),
        drawn: Option<&[TubePoint]>,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        let number = (u64::from(self.seed) << 32)
            ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ HEAD_SEED;
        let mut r = Rng::new(number);
        let (own, which, spin) = (r.f32(), r.f32(), r.f32() * TAU);
        let (long, tilt, share) = (r.range(0.7, 1.15), r.unit_vec3(), r.f32());
        let (pos, along, _, swing, limb) = at(1.0);
        let light = self.known.canopy.map_or(0.6, |c| c.light_at(pos));
        let sun = ((light - BLOOM_LIGHT.0) / (BLOOM_LIGHT.1 - BLOOM_LIGHT.0)).clamp(0.02, 1.0);
        let own = own / sun;
        let fruits = p.fruits && own < p.fruit_density;
        let flowers = p.flowers && own < p.flower_density;
        let conkers = match (fruits, flowers) {
            (false, false) => return,
            (true, true) => which < 0.5,
            (fruits, _) => fruits,
        };
        let outward = pos - self.crown_centre;
        let outward = Vec3::new(outward.x, 0.0, outward.z).normalize_or_zero();
        // Of the hundred and more flowers of a panicle one to a few set fruit.
        let most = p.fruit_cluster.max(1);
        let count = (1 + (share * share * most as f32) as u32).min(most);
        let ball = 0.5 * p.fruit_size;
        let width = CANDLE_WIDE * p.flower_size * long;
        let (like, length, reach, aside) = if conkers {
            // What is left of the stalk bends over under the fruits.
            let like = along * 0.6 + outward * 0.4 - Vec3::Y * 0.7;
            (
                like.normalize_or(-Vec3::Y),
                CONKER_STALK + ball,
                ball * (0.8 + 0.25 * (count - 1) as f32),
                mosaic::ASIDE_MOST,
            )
        } else {
            let like = Vec3::Y + along * 0.3 + outward * 0.12 + tilt * 0.08;
            (
                like.normalize_or(Vec3::Y),
                p.candle * long,
                0.4 * width,
                CANDLE_LEAN,
            )
        };
        let volume =
            std::f32::consts::FRAC_PI_6 * p.fruit_size.powi(3) * p.fruit_length * count as f32;
        let middle = pos + like * length * 0.6;
        if conkers {
            weight.add(volume * FRUIT_KG_PER_M3, middle);
            drag.add(reach * reach * FRUIT_DRAG, middle);
        } else {
            weight.add(width * length * FLOWER_KG_PER_M2, middle);
            drag.add(width * length * LEAF_COVER * LEAF_DRAG, middle);
        }
        let wind = Wind::new(self.sway(swing), 0.0, b.phase).with_limb(limb);
        let (seat, held) = drawn.map_or((pos, wind), |path| seated(path, pos, wind));
        let placed = match self.known.mosaic {
            None => {
                if self.muted == self.unseen {
                    self.bearers.push(Bearer {
                        twig: index,
                        node: 0,
                        pos,
                        dir: like,
                        length,
                        reach,
                        aside,
                        hang: None,
                    });
                }
                return;
            }
            // A twig too dark to keep a leaf does not bear.
            Some(mosaic) => mosaic.panicle(index, 0).filter(|&(dir, length)| {
                let (from, to) = (seat + dir * length * 0.3, seat + dir * length);
                mosaic.feeds(index) && !mosaic.near(from, length).leaf_at(from, to, 0.001)
            }),
        };
        let Some((dir, length)) = placed else { return };
        if !conkers {
            let sides = if self.out.is_full() { 2 } else { 1 };
            self.out
                .part("flowers", || MaterialSpec {
                    texture: TextureSpec::Candle {
                        color: p.flower_color,
                        blotch: p.flower_centre,
                        count: p.flower_head.max(1),
                        long: p.candle / p.flower_size.max(1e-4),
                    },
                    roughness: 0.6,
                    thin: true,
                    glow: Glow::default(),
                    look: Look::default(),
                })
                .stood_card(seat, dir, (width, length), spin, sides, held);
            return;
        }
        if !self.out.keeps_whole() {
            return;
        }
        let end = seat + dir * CONKER_STALK;
        let (bark, bark_of) = self.bark_of(b);
        let wood = |pos: Vec3, radius: f32, wind: Wind| TubePoint {
            pos,
            radius,
            sway: wind.sway,
            limb: wind.limb,
        };
        let round = Vec2::new(1.0, self.bark_v);
        self.out.part(bark, bark_of).spike(
            wood(seat, 0.003, held),
            wood(end, 0.0022, wind),
            3,
            round,
            b.phase,
        );
        let mesh = self.out.part("fruits", || fruit_material(p));
        for k in 0..count {
            let a = spin + k as f32 * TAU / count as f32;
            let aside = if count > 1 {
                Vec3::new(a.cos(), 0.0, a.sin()) * ball * 0.7
            } else {
                Vec3::ZERO
            };
            mesh.ellipsoid(
                end + dir * ball * 0.5 + aside,
                Vec3::new(ball, ball * p.fruit_length, ball),
                dir,
                detailed(3.0, self.detail, 2),
                detailed(5.0, self.detail, 3),
                wind,
            );
        }
        mesh.volume += volume;
    }

    /// The cyme of bud `node` on branch `index` (see [`WoodyParams::cyme`]): a stiff stalk from
    /// the axil of a leaf that forks at its end. Flowers stand on the forks, and capsules hang
    /// from them. The [`Mosaic`] has found it a place.
    fn cyme(
        &mut self,
        b: &Branch,
        (index, node, pos, along, out): (usize, u32, Vec3, Vec3, Vec3),
        (seat, wind): (Vec3, Wind),
        r: &mut Rng,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        // Shoots in the sun bear most.
        let light = self.known.canopy.map_or(0.6, |c| c.light_at(pos));
        let sun = ((light - BLOOM_LIGHT.0) / (BLOOM_LIGHT.1 - BLOOM_LIGHT.0)).clamp(0.05, 1.0);
        let (own, which) = (r.f32() / sun, r.f32());
        let fruits = p.fruits && own < p.fruit_density;
        let flowers = p.flowers && own < p.flower_density;
        let capsules = match (fruits, flowers) {
            (false, false) => return,
            (true, true) => which < 0.5,
            (fruits, _) => fruits,
        };
        let (most, size) = if capsules {
            (p.fruit_cluster, p.fruit_size)
        } else {
            (p.flower_head, p.flower_size)
        };
        // Not every flower sets fruit.
        let share = r.range(if capsules { 0.3 } else { 0.5 }, 1.0);
        let count = ((most.max(1) as f32 * share).ceil() as u32).max(1);
        let length = p.cyme * r.range(0.75, 1.2);
        let spin = r.f32() * TAU;
        // Four at most stand round the fork, and the others under its middle.
        let ring = count.min(4);
        let wide = size
            * match ring {
                1 => 0.0,
                2 => 0.56,
                3 => 0.66,
                _ => 0.8,
            };
        let ring_of = |k: u32| k < ring;
        let long = size * p.fruit_length;
        // From the fork to the stalk of a capsule, up its ring, and down.
        let drop = size * 0.5;
        let hang = (
            drop + 0.35 * long,
            drop + 0.75 * long + (count - ring) as f32 * long * 1.15,
        );
        let mass = if capsules {
            FRUIT_KG_PER_M3 * 0.5 * size * size * long * count as f32
        } else {
            size * size * FLOWER_KG_PER_M2 * count as f32
        };
        let like = (out + Vec3::Y * 0.25 + along * 0.35).normalize_or(out);
        let placed = match self.known.mosaic {
            None => {
                if self.muted == self.unseen {
                    self.bearers.push(Bearer {
                        twig: index,
                        node,
                        pos,
                        dir: like,
                        length,
                        reach: wide + size * 0.62,
                        aside: mosaic::ASIDE_MOST,
                        hang: Some(if capsules { hang } else { (0.0, 0.0) }),
                    });
                }
                Some((like, length))
            }
            Some(mosaic) => mosaic.panicle(index, node).filter(|&(dir, length)| {
                let (from, to) = (pos + dir * length * 0.3, pos + dir * length);
                !mosaic.near(from, length).leaf_at(from, to, 0.001)
            }),
        };
        let Some((dir, length)) = placed else { return };
        let fork = pos + dir * length;
        weight.add(mass, fork);
        drag.add(
            size * size * count as f32 * FRUIT_DRAG * std::f32::consts::FRAC_PI_4,
            fork,
        );
        let Some(mosaic) = self.known.mosaic else {
            return;
        };
        let wind = Wind {
            flutter: 0.0,
            ..wind
        };
        let fork = seat + dir * length;
        let whole = self.out.is_full();
        let far = self.relief.is_flat();
        let wood = |pos: Vec3, radius: f32| TubePoint {
            pos,
            radius,
            sway: wind.sway,
            limb: wind.limb,
        };
        // Where each head is fixed, which way it points and how it differs.
        let mut heads = Vec::with_capacity(count as usize);
        for k in 0..count {
            let (tilt, jitter, chance) = (r.unit_vec3() * 0.22, r.f32(), r.f32());
            let a = spin + k as f32 * TAU / ring as f32;
            let aside = Vec3::new(a.cos(), 0.0, a.sin());
            let (at, way) = if capsules {
                let (aside, down) = if ring_of(k) {
                    (aside * wide, drop * (0.8 + 0.35 * jitter))
                } else {
                    let under = long * 1.15 * (k + 1 - ring) as f32;
                    (Vec3::ZERO, drop + under)
                };
                let lean = aside * (0.35 / size.max(1e-4));
                (
                    fork + aside - Vec3::Y * down,
                    (lean + tilt - Vec3::Y).normalize(),
                )
            } else if k == 0 {
                (fork + dir * size * 0.5, (dir + Vec3::Y + tilt).normalize())
            } else {
                let a = spin + k as f32 * TAU / (count - 1) as f32;
                let aside = Vec3::new(a.cos(), 0.0, a.sin());
                let way = (aside + dir * 0.5 + Vec3::Y * 0.45).normalize();
                (
                    fork + way * size * 0.95,
                    (way + Vec3::Y * 0.6 + tilt).normalize(),
                )
            };
            // One that would stand in a leaf has dropped.
            let (centre, radius) = if capsules {
                (at + way * long * 0.5, size * 0.56)
            } else {
                (at, size * 0.5)
            };
            let near = mosaic.near(centre, radius + size);
            if !near.leaf_in(centre, radius) && !near.leaf_at(fork, at, 0.0) {
                heads.push((at, way, jitter, chance));
            }
        }
        if heads.is_empty() {
            return;
        }
        let (bark, bark_of) = self.bark_of(b);
        let mesh = self.out.part(bark, bark_of);
        let round = Vec2::new(1.0, self.bark_v);
        if whole {
            let path = [wood(seat, 0.0011), wood(fork, 0.0009)];
            mesh.tube(&path, 3, round, b.phase, 0.0);
        } else {
            mesh.spike(wood(seat, 0.0012), wood(fork, 0.0), 3, round, b.phase);
        }
        if !far {
            for &(at, way, ..) in &heads {
                let end = at + way * size * if capsules { 0.12 } else { 0.0 };
                mesh.spike(wood(fork, 0.0008), wood(end, 0.0), 3, round, b.phase);
            }
        }
        // Where the forks are too thin to draw, one head stands for all.
        let (kept, grow) = if far {
            (1, (heads.len() as f32).powf(0.4) * 1.1)
        } else {
            (heads.len(), 1.0)
        };
        for &(at, way, jitter, chance) in &heads[..kept] {
            let at = if far { fork } else { at };
            if !capsules {
                let size = size * grow * (0.85 + 0.3 * jitter);
                self.out
                    .part("flowers", || MaterialSpec {
                        texture: TextureSpec::Cross {
                            color: p.flower_color,
                            centre: p.flower_centre,
                        },
                        roughness: 0.6,
                        thin: true,
                        glow: Glow::default(),
                        look: Look::default(),
                    })
                    .domed_card(
                        at,
                        at + way * size * 0.1,
                        way,
                        size,
                        -size * 0.1,
                        chance * 40.0,
                        wind,
                    );
                continue;
            }
            let ripe = [0.12, 0.4, 0.6].iter().filter(|&&at| chance > at).count();
            let size = size * grow * (0.9 + 0.2 * jitter) * [0.9, 1.0, 1.0, 0.98][ripe];
            let long = size * p.fruit_length;
            let column = ripe as f32 / CAPSULES as f32;
            let u_range = (column, column + 1.0 / CAPSULES as f32);
            let mesh = self.out.part("fruits", || MaterialSpec {
                texture: TextureSpec::Capsules {
                    color: p.fruit_color,
                    blush: p.fruit_blush,
                },
                roughness: 0.55,
                thin: false,
                glow: Glow::default(),
                look: Look::default(),
            });
            if whole {
                let open = [0.0, 0.0, 0.35, 1.0][ripe];
                mesh.capsule((at, way), (size, long), open, jitter * TAU, u_range, wind);
                // Seeds hang out of an open one.
                let coat = (4.0 / CAPSULES as f32, 1.0);
                for k in 0..if ripe == 3 {
                    1 + (jitter * 2.0) as u32
                } else {
                    0
                } {
                    let a = jitter * 40.0 + k as f32 * 2.4;
                    let aside = Vec3::new(a.cos(), 0.0, a.sin()) * size * 0.2;
                    let down = long * (0.84 + 0.24 * k as f32 * jitter);
                    let radii = Vec3::new(0.23, 0.29, 0.23) * size;
                    mesh.ellipsoid_in(at + way * down + aside, radii, -way, 3, 5, coat, wind);
                }
            } else {
                mesh.diamond_in(at + way * size * 0.4, size * 0.48, -way, u_range, wind);
            }
        }
    }

    /// The strings of berries or flowers of one bud on a spur of branch `b`, which sits at
    /// `pos` and is drawn at `seat` (see [`WoodyParams::fruit_hang`] and [`WoodyParams::flower_hang`]).
    fn strings(
        &mut self,
        b: &Branch,
        (index, node): (usize, u32),
        (pos, (seat, wind)): (Vec3, (Vec3, Wind)),
        r: &mut Rng,
        (weight, drag): (&mut Weight, &mut Weight),
    ) {
        let p = self.p;
        // The top of the bush is this year's growth. A stem that leans out has its own top.
        let top = self
            .known
            .mosaic
            .map_or(p.height * 1.15, |mosaic| mosaic.top);
        let high = (pos.y / top.max(0.01)).max(b.top);
        let old = 1.0 - ((high - FRUITING.0) / (FRUITING.1 - FRUITING.0)).clamp(0.0, 1.0);
        // A tree's racemes hang from last year's shoots, and those are all over its crown.
        let racemes = p.raceme > 0.0;
        let old = if racemes { 1.0 } else { old };
        let pod = p.fruit_size * p.fruit_length;
        let kinds = [
            (
                p.fruits,
                "fruits",
                p.fruit_density,
                if racemes {
                    pod * PODS_LONG
                } else {
                    p.fruit_hang
                },
                p.fruit_size,
            ),
            (
                p.flowers,
                "flowers",
                p.flower_density,
                if racemes { p.raceme } else { p.flower_hang },
                p.flower_size,
            ),
        ];
        for (on, part, density, hang, size) in kinds {
            if !on || hang <= 0.0 {
                continue;
            }
            let count = density.max(0.0) * old;
            let count = count.floor() as u32 + u32::from(r.chance(count.fract()));
            let spin = r.f32() * TAU;
            let berries = part == "fruits";
            let (mass, texture) = if racemes && berries {
                (
                    // A dry pod is a tenth as thick as it is wide.
                    FRUIT_KG_PER_M3 * 0.1 * size * size * pod * p.fruit_cluster as f32,
                    TextureSpec::Pods {
                        color: p.fruit_color,
                        blush: p.fruit_blush,
                        count: p.fruit_cluster.max(1),
                        long: p.fruit_length,
                    },
                )
            } else if racemes {
                (
                    size * size * p.flower_head as f32 * FLOWER_KG_PER_M2,
                    TextureSpec::Raceme {
                        color: p.flower_color,
                        blotch: p.flower_centre,
                        count: p.flower_head.max(1),
                        long: hang / size,
                    },
                )
            } else if berries {
                (
                    FRUIT_KG_PER_M3
                        * std::f32::consts::FRAC_PI_6
                        * size.powi(3)
                        * p.fruit_cluster as f32,
                    TextureSpec::Strig {
                        color: p.fruit_color,
                        blush: p.fruit_blush,
                        count: p.fruit_cluster.max(1),
                        long: hang / size,
                        petals: 0,
                    },
                )
            } else {
                (
                    size * size * p.flower_head as f32 * FLOWER_KG_PER_M2,
                    TextureSpec::Strig {
                        color: p.flower_color,
                        blush: p.flower_centre,
                        count: p.flower_head.max(1),
                        long: hang / size,
                        petals: p.flower_petals.max(1),
                    },
                )
            };
            for k in 0..count {
                let long = hang * r.range(0.75, 1.15);
                let turn = spin + k as f32 * GOLDEN_ANGLE;
                // Of a few ways to hang it takes the first that touches no leaf
                // and no wood.
                let wide = match (racemes, berries) {
                    (true, true) => PODS_WIDE,
                    (true, false) => RACEME_WIDE,
                    _ => crate::texture::STRIG_WIDE,
                };
                let width = wide * size * long / hang;
                // None where it would hang to the ground or close over it.
                let low = pos.y < 2.0 * long;
                let (down, long) = if racemes {
                    // A raceme is limp and hangs plumb. It is out before the leaves have
                    // their size, so it has its room first and the leaves keep clear.
                    if k > 0 || low {
                        continue;
                    }
                    let key = node + if berries { POD_BUD } else { 0 };
                    let placed = match self.known.mosaic {
                        None => {
                            if self.muted == self.unseen {
                                self.bearers.push(Bearer {
                                    twig: index,
                                    node: key,
                                    pos,
                                    dir: -Vec3::Y,
                                    length: long,
                                    // Its room starts below its own twig, so it is
                                    // no wider than that is far.
                                    reach: (width * 0.5).min(long * 0.3 - 0.008).max(0.01),
                                    aside: PLUMB,
                                    hang: None,
                                });
                            }
                            Some((-Vec3::Y, long))
                        }
                        Some(mosaic) => mosaic.panicle(index, key).filter(|&(dir, length)| {
                            let (from, to) = (pos + dir * length * 0.3, pos + dir * length);
                            !mosaic.near(from, length).leaf_at(from, to, 0.001)
                        }),
                    };
                    let Some(placed) = placed else { continue };
                    placed
                } else {
                    let near = self
                        .known
                        .mosaic
                        .map(|mosaic| mosaic.near(pos, long + width));
                    let mut free: Option<Vec3> = None;
                    for way in 0..WAYS {
                        let a = turn + way as f32 * (TAU / 12.0 + 0.05);
                        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.1, 0.6);
                        let down = (lean - Vec3::Y).normalize();
                        let clear = |near: &Near| !near.touched(pos, pos + down * long, width);
                        if free.is_none() && near.as_ref().is_none_or(clear) {
                            free = Some(down);
                        }
                    }
                    let Some(down) = free else { continue };
                    if low {
                        continue;
                    }
                    (down, long)
                };
                let width = wide * size * long / hang;
                weight.add(mass, pos);
                drag.add(width * long * FRUIT_DRAG * 0.5, pos);
                let sides = if self.out.is_full() { 2 } else { 1 };
                let texture = texture.clone();
                let mesh = self.out.part(part, || MaterialSpec {
                    texture,
                    // The berries have their light spots drawn on.
                    roughness: 0.95,
                    thin: true,
                    glow: Glow::default(),
                    look: Look::default(),
                });
                let wind = Wind {
                    flutter: 0.0,
                    ..wind
                };
                mesh.hung_card(seat, down, (width, long), turn, sides, wind);
                if berries {
                    mesh.volume += mass / FRUIT_KG_PER_M3;
                }
            }
        }
    }

    /// A flat-topped head of `p.flower_head` florets, `width` across, on a stalk from
    /// the twig at `pos` (an umbel): rays fan out from the top of the stalk to the
    /// florets, set by the golden angle, so the head draws no random numbers. All of it
    /// is fixed to the joint it grows from and takes its wind.
    #[allow(clippy::too_many_arguments)]
    fn umbel(
        &mut self,
        p: &WoodyParams,
        pos: Vec3,
        facing: Vec3,
        width: f32,
        spin: f32,
        (sway, limb, phase): (f32, Limb, f32),
        blossom: &dyn Fn() -> MaterialSpec,
    ) {
        let n = p.flower_head;
        // Heads face the sky, leaning the way the blossom would have faced.
        let axis = (facing + Vec3::Y * 1.5).normalize_or(Vec3::Y);
        let (u, v) = {
            let u = perpendicular(axis);
            (u, axis.cross(u))
        };
        let stalk = (width * 0.025).max(0.0008);
        let base = pos + axis * width * 0.35;
        let floret = width * 0.85 / (n as f32).sqrt();
        let point = |at: Vec3, radius: f32| TubePoint {
            pos: at,
            radius,
            sway,
            limb,
        };
        let mut stalks = vec![[point(pos, stalk), point(base, stalk * 0.8)]];
        let mut florets = Vec::with_capacity(n as usize);
        for k in 0..n {
            let t = ((k as f32 + 0.5) / n as f32).sqrt();
            let a = k as f32 * GOLDEN_ANGLE + spin;
            let out = u * a.cos() + v * a.sin();
            // The rays reach a nearly flat top: the outer florets a little lower.
            let tip = base + axis * width * (0.25 - 0.1 * t * t) + out * t * width * 0.5;
            stalks.push([point(base, stalk * 0.45), point(tip, stalk * 0.3)]);
            florets.push((tip, (axis + out * t * 0.35).normalize(), a));
        }
        for ray in &stalks {
            self.out.part("bark", || trunk_bark(p, self.seed)).tube(
                ray,
                3,
                Vec2::new(1.0, self.bark_v),
                phase,
                0.0,
            );
        }
        // The florets are a part of their own, which a level of detail does not thin
        // out: whether a head is drawn at all is `keeps_whole`'s to say, and a head
        // thinned again floret by floret left rays bare.
        for (tip, normal, a) in florets {
            self.out.part("umbels", blossom).card(
                tip,
                tip,
                normal,
                floret,
                a,
                Wind::new(sway, 0.6, phase).with_limb(limb),
            );
        }
    }
}

/// A standing shoot, see [`WoodyParams::leaf_rise`]: how far it leans out of the crown,
/// and how much of the way it turns from where its twig sends it.
const STANDING_LEAN: f32 = 0.5;
const STANDING: f32 = 0.7;

/// How much a leaf trembles in the wind, and the share of that left to a shoot that
/// flower heads weigh down: they tremble on their own, and would part from it.
const LEAF_FLUTTER: f32 = 0.8;
const LADEN_FLUTTER: f32 = 0.06;

/// The width of a flower head, in lengths of its shoot, below which it is small: the
/// middle of a far shoot swings clear of it in a storm.
const SMALL_HEAD: f32 = 0.1;

/// What the generator of a shoot's flower heads is told apart by.
const CORYMB_SEED: u64 = 0x5BD1_E995_0C0B_1A5E;
/// And that of its berries.
const CYME_SEED: u64 = 0x4359_4D45;
const SPINE_SEED: u64 = 0x5350_494E;
/// What tells the bunch of pods of a bud from its raceme where both ask for room.
const POD_BUD: u32 = 1 << 16;
/// How far a horse chestnut's panicle may lean out of the way it would like to stand, as
/// the tangent of the angle.
const CANDLE_LEAN: f32 = 0.35;
/// What is left of a panicle's stalk under its fruits, metres.
const CONKER_STALK: f32 = 0.12;
const BERRY_SEED: u64 = 0x3C6E_F372_FE94_F82B;
/// And that of a side shoot's panicle.
const PANICLE_SEED: u64 = 0x50414E_49434C45;
/// And that of the head at a twig's end.
const HEAD_SEED: u64 = 0x4845_4144;
/// How high a head of berries is domed, and a head of flowers, in widths of the head.
const HEAD_RISE: (f32, f32) = (0.5, 0.3);
/// How far, in metres, the stalk of such a head keeps from every leaf: a blade's folds
/// stand that far off the sheet the leaves are laid out as.
const STALK_CLEAR: f32 = 0.006;

/// The share of the open sky's light below which a shoot hardly flowers, and the share
/// from which it flowers in full.
const BLOOM_LIGHT: (f32, f32) = (0.3, 0.75);

/// A leafy shoot drawn on one card, for what grows on it.
#[derive(Clone, Copy)]
struct Shoot {
    foot: Vec3,
    dir: Vec3,
    normal: Vec3,
    length: f32,
    /// The card is this many straight stretches, each turned by `bend` radians from the
    /// one before it, the first from `dir`.
    segments: u32,
    bend: f32,
    /// The wind at its tip, and how much more it sways there than at its foot.
    wind: Wind,
    sway_gain: f32,
}

impl Shoot {
    /// The point `t` (0 to 1) of the way along the card's middle, the way the card faces
    /// there and the limb that point swings with, as `MeshData::leaf` bends it.
    fn at(&self, t: f32, across: Vec3, normal: Vec3) -> (Vec3, Vec3, Limb) {
        let turn = Quat::from_axis_angle(across, self.bend);
        let (mut pos, mut dir, mut normal) = (self.foot, self.dir, normal);
        let mut limb = self.wind.limb;
        let step = 1.0 / self.segments as f32;
        let mut left = t;
        while left > 0.0 {
            (dir, normal) = (turn * dir, turn * normal);
            let part = left.min(step);
            limb = limb.and(dir, self.sway_gain * part);
            pos += dir * part * self.length;
            left -= step;
        }
        (pos, normal, limb)
    }
}

/// The angle and the axis that the turns of the shoots around `parent` start from. In
/// `level` rows the shoots leave to the left and right of the parent rather than
/// starting from the random `spin`, unless the parent stands upright.
fn turn_base(parent: Vec3, spin: f32, level: bool) -> (f32, Vec3) {
    let side = parent.cross(Vec3::Y);
    if level && side.length_squared() > 0.01 {
        (0.0, parent.cross(side).normalize())
    } else {
        (spin, perpendicular(parent))
    }
}

/// The load a branch that starts at `foot` carries, from the weight on it and from what
/// the wind gets hold of.
pub(super) fn load_of(weight: Weight, drag: Weight, foot: Vec3) -> Load {
    if weight.0 <= 0.0 {
        return Load::default();
    }
    let offset = weight.1 / weight.0 - foot;
    Load {
        mass: weight.0,
        arm: offset.length(),
        reach: Vec2::new(offset.x, offset.z).length(),
        drag: drag.0,
        lever: if drag.0 > 0.0 {
            (drag.1 / drag.0 - foot).length()
        } else {
            0.0
        },
        ..Load::default()
    }
}

/// The light each branch gets, as a share of the open sky: the mean over the foliage of
/// all its twigs. Branches that carry none get `None`.
fn light_of(grown: &Grown, canopy: &Canopy, skip: impl Fn(usize) -> bool) -> Vec<Option<f32>> {
    let mut sums = vec![(0.0f32, 0.0f32); grown.loads.len()];
    for f in &grown.foliage {
        if !skip(f.twig) {
            sums[f.twig].0 += f.area;
            sums[f.twig].1 += f.area * canopy.light_on(f);
        }
    }
    // Branches are numbered in the order they are grown, so every branch comes after
    // the one it grows from.
    for i in (0..sums.len()).rev() {
        if let Some(parent) = grown.parents[i] {
            sums[parent].0 += sums[i].0;
            sums[parent].1 += sums[i].1;
        }
    }
    sums.iter()
        .map(|&(area, light)| (area > 0.0).then(|| light / area))
        .collect()
}

/// How much longer or shorter each branch of an oak or a birch has to grow for a crown that reaches
/// about as far on every side of the stem. In the open the light is the same all round: a
/// limb that has a gap beside it grows into it, and one far out feeds its own weight.
fn even_out(grown: &Grown) -> Vec<f32> {
    let side = |f: &Foliage| {
        let turn = f.pos.z.atan2(f.pos.x) / TAU + 0.5;
        (turn * SIDES as f32) as usize % SIDES
    };
    let mut sides = vec![Vec::new(); SIDES];
    let mut limbs = vec![(Vec::new(), [0u32; SIDES]); grown.parents.len()];
    for f in &grown.foliage {
        let out = Vec2::new(f.pos.x, f.pos.z).length();
        sides[side(f)].push(out);
        let mut limb = f.twig;
        while let Some(parent) = grown.parents[limb].filter(|&i| i > 0) {
            limb = parent;
        }
        limbs[limb].0.push(out);
        limbs[limb].1[side(f)] += 1;
    }
    // Where the foliage ends, but for the last few leaves.
    let end = |foliage: &mut Vec<f32>| {
        foliage.sort_by(f32::total_cmp);
        foliage.get(foliage.len() * 19 / 20).copied().unwrap_or(0.0)
    };
    let reach: Vec<f32> = sides.iter_mut().map(end).collect();
    let mean = reach.iter().sum::<f32>() / SIDES as f32;
    limbs
        .iter_mut()
        .zip(&grown.parents)
        .map(|((foliage, leaves), parent)| {
            if *parent != Some(0) || foliage.is_empty() {
                return 1.0;
            }
            // How far the crown reaches where this limb has its leaves, and the limb itself
            // if that is further out than the rest.
            let around = leaves.iter().zip(&reach).map(|(&n, r)| n as f32 * r);
            let around = around.sum::<f32>() / foliage.len() as f32;
            let own = end(foliage);
            let far = if own > mean { own } else { around.min(mean) };
            (mean / far.max(1e-3))
                .powf(EVEN)
                .clamp(1.0 - EVENED, 1.0 + EVENED)
        })
        .collect()
}

/// How long each branch grows: in proportion to the light it gets next to the light the
/// branch it grows from gets on the whole, as in Borchert and Honda's model, where a
/// fork shares what it has to give by what each side earns.
fn vigour(p: &WoodyParams, grown: &Grown, canopy: &Canopy) -> Vec<Fate> {
    let light = light_of(grown, canopy, |_| false);
    (0..grown.loads.len())
        .map(|i| {
            let own = light[i];
            let parents = grown.parents[i].and_then(|parent| light[parent]);
            let vigour = match (own, parents) {
                (Some(own), Some(parents)) if parents > 0.0 => (own / parents)
                    .powf(p.light.max(0.0))
                    .clamp(VIGOUR.0, VIGOUR.1),
                _ => 1.0,
            };
            Fate {
                vigour,
                evened: 1.0,
                shed: false,
            }
        })
        .collect()
}

/// `path` without the joints that lie within `error` of a straight line between those
/// that stay, which are no further apart than `longest` where the path has joints enough.
fn straightened(path: &[TubePoint], error: f32, longest: f32) -> Vec<TubePoint> {
    let mut kept = vec![path[0]];
    let mut from = 0;
    while from + 1 < path.len() {
        let to = (from + 2..path.len())
            .take_while(|&to| {
                let (a, b) = (path[from].pos, path[to].pos);
                let near = a.distance(b) <= longest;
                near && path[from + 1..to].iter().all(|p| {
                    let along = b - a;
                    let t = (p.pos - a).dot(along) / along.length_squared().max(1e-12);
                    p.pos.distance(a + along * t.clamp(0.0, 1.0)) <= error
                })
            })
            .last()
            .unwrap_or(from + 1);
        kept.push(path[to]);
        from = to;
    }
    kept
}

/// The place on the drawn `path` nearest to `pos`, with the sway the path has there: a
/// path with fewer joints moves in straighter lines than the branch.
fn seated(path: &[TubePoint], pos: Vec3, wind: Wind) -> (Vec3, Wind) {
    path.windows(2)
        .map(|w| {
            let along = w[1].pos - w[0].pos;
            let k = (pos - w[0].pos).dot(along) / along.length_squared().max(1e-12);
            let k = k.clamp(0.0, 1.0);
            let held = Wind {
                sway: w[0].sway + (w[1].sway - w[0].sway) * k,
                limb: w[0].limb.lerp(w[1].limb, k),
                ..wind
            };
            (w[0].pos + along * k, held)
        })
        .min_by(|a, b| a.0.distance(pos).total_cmp(&b.0.distance(pos)))
        .unwrap_or((pos, wind))
}

/// The pattern of the blades of `p`.
/// Whether the plant drops the twigs that carry no leaf. One that sheds what gets less
/// light than a leaf needs anywhere ([`mosaic::DARKEST`]) does: its leaves stand where
/// that much light is, and a twig without one has nothing to live on. A bush that keeps
/// leaves in deeper shade keeps its bare twigs too.
fn sheds_bare(p: &WoodyParams) -> bool {
    p.leaf_stalk > 0.0 && p.shed > mosaic::DARKEST
}

/// Whether the twigs of `p` end in heads on domed cards (`corymb`). A twig end has room
/// for one kind of head, and the part they are drawn in has one picture: a plant with
/// panicles or cymes bears those, and no heads.
fn corymbs(p: &WoodyParams) -> bool {
    p.corymb > 0.0 && p.panicle <= 0.0 && p.cyme <= 0.0
}

/// The picture of a whole flower head.
fn blossom_material(p: &WoodyParams) -> MaterialSpec {
    let (color, centre, petals) = (p.flower_color, p.flower_centre, p.flower_petals);
    let (notch, blush) = (p.flower_notch, p.flower_blush);
    MaterialSpec {
        texture: if p.flower_first {
            TextureSpec::Umbel {
                color,
                centre,
                petals,
                count: p.flower_head,
                notch,
                blush,
            }
        } else {
            TextureSpec::Blossom {
                color,
                centre,
                petals,
                florets: p.flower_head,
                notch,
                blush,
            }
        },
        roughness: 0.6,
        thin: true,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// Whether the twigs of `p` end in upright panicles (`candle`): as [`corymbs`], and a
/// plant with those heads bears no candles.
fn candles(p: &WoodyParams) -> bool {
    p.candle > 0.0 && p.corymb <= 0.0 && p.panicle <= 0.0 && p.cyme <= 0.0
}

/// The area of the cards at one node of a twig, against the square of a card's length:
/// one card, or all the leaves of a tuft.
fn node_area(p: &WoodyParams) -> f32 {
    let card = leaf_card_aspect(p.leaf_shape, p.leaf_spray);
    if p.leaf_shape.tufted() {
        card * p.leaf_spray.max(1) as f32
    } else {
        card
    }
}

fn relief_of(p: &WoodyParams, cut: Cut) -> Relief {
    Relief::of(p.leaf_shape, leaf_card_aspect(p.leaf_shape, 1), cut)
}

/// Marks the branches that are shed: twigs that get less than `p.shed` of the light,
/// and branches that have lost everything they carried. The darkest go first, and the
/// light is worked out again without them, since what is gone no longer shades the rest.
fn shed(p: &WoodyParams, grown: &Grown, fates: &mut [Fate]) {
    if p.shed <= 0.0 {
        return;
    }
    // A branch handing its leaves over to its shoots is one twig with them, however
    // many pieces of foliage that makes.
    let handing = handing_over(p);
    let mut twigs = grown.foliage.len() / 3;
    if handing {
        twigs = 0;
        let mut seen = vec![false; fates.len()];
        for f in grown.foliage.iter().step_by(3) {
            twigs += usize::from(!std::mem::replace(&mut seen[f.twig], true));
        }
    }
    let mut gone = 0;
    for round in 0..4 {
        let canopy = Canopy::new(&grown.foliage, |f| fates[f.twig].shed);
        let light = light_of(grown, &canopy, |twig| fates[twig].shed);
        let mut dark: Vec<(f32, usize)> = grown
            .foliage
            .iter()
            .step_by(3)
            .filter(|f| !fates[f.twig].shed)
            .filter_map(|f| light[f.twig].map(|light| (light, f.twig)))
            .filter(|&(light, _)| light < p.shed)
            .collect();
        dark.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if handing {
            dark.dedup_by_key(|d| d.1);
        }
        // Half of them each round, and all that are left in the last.
        let take = if round == 3 {
            dark.len()
        } else {
            dark.len().div_ceil(2)
        };
        for &(_, twig) in dark.iter().take(take) {
            if (gone + 1) as f32 > twigs as f32 * MOST_SHED {
                break;
            }
            fates[twig].shed = true;
            gone += 1;
        }
    }
    if p.leaf_shape.tufted() {
        shed_poor_branches(&grown.parents, &grown.foliage, fates);
    }
    shed_bare_branches(&grown.parents, &grown.foliage, fates, handing);
}

/// Sheds the twigs that are left on a branch which has lost most of them: a branch lives
/// on what its own leaves earn, and a long one with a tuft at its end cannot pay for its
/// wood. The stems stay, and so does the leader.
fn shed_poor_branches(parents: &[Option<usize>], foliage: &[Foliage], fates: &mut [Fate]) {
    let mut had = vec![0u32; fates.len()];
    let mut has = vec![0u32; fates.len()];
    for f in foliage.iter().step_by(3) {
        had[f.twig] += 1;
        has[f.twig] += u32::from(!fates[f.twig].shed);
    }
    // The leader is the last branch of the stem. The roots feed it first.
    let leader = (0..fates.len())
        .rev()
        .find(|&i| parents[i].is_some_and(|s| parents[s].is_none()));
    for i in (0..fates.len()).rev() {
        if let Some(parent) = parents[i] {
            // What a poor branch has left is lost to the branch it grows from as well.
            if Some(i) != leader && (has[i] as f32) < had[i] as f32 * PAYS {
                has[i] = 0;
            }
            had[parent] += had[i];
            has[parent] += has[i];
        }
    }
    for i in 0..fates.len() {
        if had[i] > 0 && has[i] == 0 && parents[i].is_some() {
            fates[i].shed = true;
        } else if let Some(parent) = parents[i] {
            fates[i].shed |= parents[parent].is_some() && fates[parent].shed;
        }
    }
}

/// Sheds every branch all of whose twigs were shed. A branch that never had a twig
/// was not shaded out and stays, and so does what it grows from; the stems always stay.
fn shed_bare_branches(
    parents: &[Option<usize>],
    foliage: &[Foliage],
    fates: &mut [Fate],
    handing: bool,
) {
    let mut alive = vec![false; fates.len()];
    let mut twiggy = vec![false; fates.len()];
    // A branch handing its leaves over to its shoots (see the grower) holds their
    // foliage with its own and was shed, or not, as one twig: its shoots, which hold
    // none, are no reason to keep it.
    let mut own = vec![false; fates.len()];
    for f in foliage {
        alive[f.twig] = !fates[f.twig].shed;
        twiggy[f.twig] = true;
        own[f.twig] = handing;
    }
    // Branches grow after the branch they grow from, so going backwards every branch
    // is reached after all of its own.
    for i in (0..fates.len()).rev() {
        match parents[i] {
            Some(parent) => {
                alive[i] |= !twiggy[i];
                fates[i].shed = !alive[i];
                if twiggy[i] || !own[parent] {
                    alive[parent] |= alive[i];
                }
                twiggy[parent] |= twiggy[i];
            }
            None => fates[i].shed = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PlantKind, PlantParams, PlantSpec};
    use super::*;

    #[test]
    fn only_branches_whose_twigs_all_fell_are_shed() {
        // 0 is the stem. Branch 1 carries twigs 2 and 3; branch 4 carries a bare branch
        // 5 (it never grew a twig) and twig 6.
        let parents = [None, Some(0), Some(1), Some(1), Some(0), Some(4), Some(4)];
        let leaf = |twig: usize| Foliage {
            pos: Vec3::ZERO,
            area: 0.01,
            twig,
        };
        let foliage: Vec<Foliage> = [2, 3, 6].into_iter().flat_map(|t| [leaf(t); 3]).collect();
        let fates = |shed: &[usize]| -> Vec<Fate> {
            (0..parents.len())
                .map(|i| Fate {
                    vigour: 1.0,
                    evened: 1.0,
                    shed: shed.contains(&i),
                })
                .collect()
        };
        let shed = |fates: &[Fate]| -> Vec<usize> {
            (0..fates.len()).filter(|&i| fates[i].shed).collect()
        };

        // Nothing in the dark: nothing falls, the bare branch included.
        let mut none = fates(&[]);
        shed_bare_branches(&parents, &foliage, &mut none, false);
        assert_eq!(shed(&none), Vec::<usize>::new());
        // Both twigs of branch 1 fell: it falls with them.
        let mut first = fates(&[2, 3]);
        shed_bare_branches(&parents, &foliage, &mut first, false);
        assert_eq!(shed(&first), vec![1, 2, 3]);
        // The twig of branch 4 fell, but its bare branch holds it on the plant.
        let mut second = fates(&[6]);
        shed_bare_branches(&parents, &foliage, &mut second, false);
        assert_eq!(shed(&second), vec![6]);
        // The stem stays even when every twig fell.
        let mut all = fates(&[2, 3, 6]);
        shed_bare_branches(&parents, &foliage, &mut all, false);
        assert!(!all[0].shed && !all[4].shed && !all[5].shed && all[1].shed);
    }

    #[test]
    fn a_branch_that_lost_most_of_its_twigs_is_shed_but_not_the_leader() {
        // 0 is the stem. Branch 1 carries twigs 2 to 6, the leader 7 twigs 8 to 12.
        let parents: Vec<Option<usize>> = (0..13)
            .map(|i| match i {
                0 => None,
                1 | 7 => Some(0),
                2..=6 => Some(1),
                _ => Some(7),
            })
            .collect();
        let foliage: Vec<Foliage> = (2..=6)
            .chain(8..=12)
            .flat_map(|twig| {
                [Foliage {
                    pos: Vec3::ZERO,
                    area: 0.01,
                    twig,
                }; 3]
            })
            .collect();
        let left = |shed: &[usize]| -> Vec<usize> {
            let mut fates: Vec<Fate> = (0..parents.len())
                .map(|i| Fate {
                    vigour: 1.0,
                    evened: 1.0,
                    shed: shed.contains(&i),
                })
                .collect();
            shed_poor_branches(&parents, &foliage, &mut fates);
            (0..fates.len()).filter(|&i| !fates[i].shed).collect()
        };
        // Two twigs of five pay for the branch, one does not.
        assert_eq!(left(&[2, 3, 4]), [0, 1, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert_eq!(left(&[2, 3, 4, 5]), [0, 7, 8, 9, 10, 11, 12]);
        assert_eq!(left(&[8, 9, 10, 11]), [0, 1, 2, 3, 4, 5, 6, 7, 12]);
    }

    #[test]
    fn no_side_limb_of_a_tufted_tree_stands_above_its_leader() {
        std::thread::scope(|scope| {
            for (name, seed) in ["Oak", "Apple tree", "Maple (autumn)", "Cherry blossom"]
                .into_iter()
                .flat_map(|name| [1, 2, 3, 5, 7, 11, 23, 42].map(|seed| (name, seed)))
            {
                scope.spawn(move || {
                    for age in [0.2, 0.45, 0.7, 1.0] {
                        let share = limbs_against_leader(name, seed, age, None);
                        assert!(
                            share < 1.0,
                            "{name}, seed {seed}, age {age}: the limbs reach {share} of the leader"
                        );
                        // Nor does the leader stand far out of the crown, unless an old tree
                        // has lost its highest limb.
                        let share = limbs_against_leader(name, seed, age, Some(0.0));
                        assert!(
                            share > 0.9,
                            "{name}, seed {seed}, age {age}, whole: the limbs reach {share}"
                        );
                    }
                    // A storm takes limbs, and the leader stays as it grew. The storm can
                    // take its topmost shoots too, which puts it level with a limb, and below
                    // one of a cherry's, which are as stout as it is.
                    let most = if name == "Cherry blossom" { 1.15 } else { 1.02 };
                    let share = limbs_against_leader(name, seed, 0.7, Some(0.4));
                    assert!(
                        share > 0.0 && share < most,
                        "{name}, seed {seed}, broken: the limbs reach {share} of the leader"
                    );
                });
            }
        });
    }

    /// How high the limbs of a tree reach, as a share of the height of its leader.
    fn limbs_against_leader(name: &str, seed: u32, age: f32, broken: Option<f32>) -> f32 {
        let (grown, fates) = tree(name, seed, age, broken);
        let mut tops = vec![0.0f32; grown.parents.len()];
        for f in grown.foliage.iter().filter(|f| !fates[f.twig].shed) {
            let mut limb = f.twig;
            while let Some(parent) = grown.parents[limb].filter(|&i| i > 0) {
                limb = parent;
            }
            tops[limb] = tops[limb].max(f.pos.y);
        }
        let leader = grown.parents.iter().rposition(|&i| i == Some(0)).unwrap();
        tops[1..leader].iter().fold(0.0f32, |a, &b| a.max(b)) / tops[leader]
    }

    #[test]
    fn broad_trees_reach_about_as_far_on_every_side() {
        std::thread::scope(|scope| {
            for (name, seed) in [
                "Oak",
                "Birch",
                "Willow",
                "Apple tree",
                "Maple (autumn)",
                "Cherry blossom",
            ]
            .into_iter()
            .flat_map(|name| [1, 2, 3, 5, 7, 11, 23, 42].map(|seed| (name, seed)))
            {
                scope.spawn(move || {
                    for age in [0.35, 0.7, 1.0] {
                        let (grown, fates) = tree(name, seed, age, None);
                        let mut sides = [const { Vec::new() }; SIDES];
                        for f in grown.foliage.iter().filter(|f| !fates[f.twig].shed) {
                            let turn = f.pos.z.atan2(f.pos.x) / TAU + 0.5;
                            sides[(turn * SIDES as f32) as usize % SIDES]
                                .push(Vec2::new(f.pos.x, f.pos.z).length());
                        }
                        let mut reach = sides.map(|mut side| {
                            side.sort_by(f32::total_cmp);
                            side.get(side.len() * 19 / 20).copied().unwrap_or(0.0)
                        });
                        reach.sort_by(f32::total_cmp);
                        let far = reach[SIDES - 1] / reach[SIDES / 2];
                        // A young birch has few limbs to a side, and a willow has sides
                        // with none. A cherry has four or five limbs in all.
                        let most = match name {
                            "Oak" => 1.25,
                            "Birch" => 1.35,
                            "Cherry blossom" => 1.5,
                            _ => 1.42,
                        };
                        assert!(
                            far < most,
                            "{name}, seed {seed}, age {age}: one side reaches {far} times the median"
                        );
                    }
                });
            }
        });
    }

    /// A tree preset as its last pass leaves it, and what became of its branches.
    fn tree(name: &str, seed: u32, age: f32, broken: Option<f32>) -> (Grown, Vec<Fate>) {
        let kind = PlantKind::Tree;
        let preset = kind.presets().iter().position(|&n| n == name).unwrap();
        let mut spec = PlantSpec::preset(kind, preset, seed);
        spec.params.growth_mut().unwrap().age = age;
        let PlantParams::Tree(mut p) = spec.params.aged(seed).into_owned() else {
            unreachable!("a tree preset")
        };
        p.broken = broken.unwrap_or(p.broken);
        let mut scrap = Builder::default();
        scrap.mute(true);
        let mut rng = Rng::new(u64::from(seed) ^ ((kind as u64) << 40));
        let (grown, study) = raise(&p, 1.0, seed, &mut rng, &mut scrap);
        (grown, study.fates.clone().unwrap())
    }
}
