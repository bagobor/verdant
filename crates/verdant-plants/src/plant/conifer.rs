//! Conifers: a straight trunk with rings of branches that shorten towards the top,
//! each carrying sprigs of needles and, if enabled, cones. An old pine is built apart
//! (`pine`): a few crooked limbs that fork into shoots ending in tufts.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::texture::{LeafShape, NEEDLE_SHADES, mix3, needle_shade_u};

use super::room::{Room, Sketch};
use super::{
    Builder, CONE_KG_PER_M3, ConeShape, ConiferHabit, ConiferParams, GRAVITY, Glow, Look,
    MaterialSpec, NEEDLE_KG_PER_M2, Taper, WindResponse, add_bark, bark_material, detailed,
    festive, leaf_material, skin_material, voxels,
    woody::{WEATHERED, dieback},
};
use crate::{
    meshdata::{Leaf, Limb, TubePoint, Wind},
    rng::Rng,
    texture::{BarkStyle, TextureSpec},
};

/// The share of the trunk's cross-section that is left for the leader at the very top.
const LEADER_SHARE: f32 = 0.01;
/// The share of a branch's cross-section that is left at its tip.
const TWIG_TIP_SHARE: f32 = 0.03;
/// A branch this long, as a share of the tree's height, swings by the tree's whole sway
/// at its tip. A shorter one swings by less in proportion, so that all turn through the
/// same angle: the short branches near the top, or those of a cypress, would otherwise
/// be thrown about by several times their length and through the trunk.
const FULL_SWAY_LENGTH: f32 = 0.26;
/// Seeds the numbers drawn only for the options added after the first conifers (gaps,
/// stubs). They come from their own generator so that a tree without them draws
/// exactly what it always did.
const RAGGED_SEED: u64 = 0x5241_4747_4544;

/// Dead branches and withered sprigs of an old conifer are decided by generators of
/// their own, seeded by these, the seed and where the branch is, so a tree without
/// them draws exactly what it did and every level and pass agrees.
const DEAD_SEED: u64 = 0x4445_4144_434f;
const WITHERED_SEED: u64 = 0x5749_5448_434f;
/// What withered needles turn to, `RUST_SHARE` of the way from their green: the
/// rusty brown of a dying spruce's sprigs.
const RUST: [f32; 3] = [0.56, 0.31, 0.11];
const RUST_EDGE: [f32; 3] = [0.66, 0.45, 0.17];
const RUST_SHARE: f32 = 0.8;

/// A side branch of a flat spray (`ConiferParams::fan`) grows this much for every
/// metre its branch has grown past it, and no longer than `FAN_LONGEST` metres.
const FAN_GROWTH: f32 = 1.0;
const FAN_LONGEST: f32 = 3.2;
/// A side branch is as many of these shares of a sprig long as it has grown, and a
/// sprig beyond. A sprig's card is the end of a branch, twigs and all: one closes
/// the side branch as its last four years, and behind it at most `FAN_PAIRS` pairs
/// of smaller ones fork from the wood, `FAN_PAIR_STEP` of a sprig apart, as the
/// card's own side shoots fork from its twig. A fir keeps its needles eight to
/// twelve years: the wood behind those is bare.
const FAN_STEP: f32 = 0.8;
const FAN_PAIRS: u32 = 3;
const FAN_PAIR_STEP: f32 = 0.5;
/// The branch itself is needled as far back: behind the sprig at its end lie this
/// many more along it, a little smaller, so that a young branch of the top is green
/// to the trunk as a fir's is.
const FAN_AXIS: u32 = 2;
/// How far along its branch a flat spray's first cone may stand: past here the branch
/// is needled, and a fir's cones stand on the shoots of the last years.
const FAN_CONES: f32 = 0.55;
/// The angle such a sprig leaves its branch at, in degrees, and its size against the
/// one at the end: the photographed shoot's side shoots leave at 46 to 60 degrees
/// and are 0.52 to 0.69 as long as what their branch grew beside them.
const FAN_FORK: (f32, f32) = (46.0, 60.0);
const FAN_SIDE: (f32, f32) = (0.7, 0.9);
/// How far a sprig that forks from its branch falls below it, for each radian it
/// turns from it: the sides of a spray hang a little, so a plate has some depth seen
/// from the side.
const FAN_FALL: f32 = 0.35;
/// A side branch's wood is this share as thick as its branch where it leaves it, and
/// no thicker than `FAN_WOOD.1` metres: a fir's side branches are a finger thick.
const FAN_WOOD: (f32, f32) = (0.45, 0.012);
/// How far a side branch falls below its branch, as a share of its length: the plate
/// is a shallow roof, which shows from the side where a flat one would be a line.
const FAN_SAG: f32 = 0.3;
/// The side branches of a flat spray do not all sag alike, and the branches of a ring
/// do not all leave the trunk at one angle (radians either way): the plates of one
/// tier lie at different heights and close the gap to the next.
const FAN_SAG_SPREAD: (f32, f32) = (0.1, 2.3);
/// And no side branch falls more than this many metres below where it leaves.
const FAN_DROP: f32 = 0.6;
const FAN_SPREAD: f32 = 0.2;
/// A fir grows weaker branches between its rings, `FAN_BETWEEN` to a gap, that reach
/// `FAN_BETWEEN_REACH` as far as the ring under them and carry sprigs at their last
/// `FAN_BETWEEN_NEEDLED` places. They close the gap a tier leaves by the trunk.
const FAN_BETWEEN: u32 = 2;
const FAN_BETWEEN_REACH: f32 = 0.5;
const FAN_BETWEEN_NEEDLED: u32 = 3;
/// Where up the crown (0 its foot, 1 its top) a fir's shade shoots give way to sun
/// shoots.
const FAN_SUN: (f32, f32) = (0.55, 0.9);
const FAN_SUN_ROLL: f32 = 0.45;
/// A sprig of a flat spray is at most this many times as long as its branch.
const FAN_YOUNG: f32 = 2.0;
/// How much less a flat spray's sprigs shrink towards the top of the tree.
const FAN_TOP: f32 = 0.3;
/// A flat spray whose shoots hang (`ConiferParams::hang`, a Douglas fir's): each
/// sprig falls this many degrees from the level of its side branch at the foot of
/// the crown with `hang` 1, give or take the share, and `FRINGE_TOP` less of it at
/// the top. The sprigs that fork from the wood behind the end of a side branch fall
/// `FRINGE_SIDE` of that. The side branches stay level, so a branch is a shelf with
/// a fringe.
const FRINGE_FALL: f32 = 80.0;
const FRINGE_SPREAD: (f32, f32) = (0.65, 1.15);
const FRINGE_TOP: f32 = 0.5;
const FRINGE_SIDE: f32 = 0.5;
/// How many pairs of sprigs fork from the wood behind the end of such a side branch:
/// it keeps its needles further back than a fir's does.
const FRINGE_PAIRS: u32 = 5;
/// As `FAN_YOUNG_REACH`, for such a tree: its branches grow faster beside the leader
/// than a fir's, and a young crown is a broad cone from just under its top. A young
/// Douglas fir's side shoots grow up to 50 cm a year beside a leader of 54 to 74.
const FRINGE_YOUNG_REACH: (f32, f32) = (0.8, 0.6);
/// Such a tree bears its cones on the rings above this share of the crown's height:
/// a Douglas fir's hang mainly in its upper crown.
const FRINGE_CONES: f32 = 0.4;
/// A young shoot of its top grows further in a year than a fir's and is drawn in
/// several pieces, so a twig runs through each shoot that leaves a fork or the trunk:
/// every piece then stands on wood, whichever pieces a coarser level leaves out. This
/// is how thick that twig is at its foot, in metres.
const FRINGE_TWIG: f32 = 0.003;
/// How far a sprig of a flat spray rolls about its own length to either side, in
/// radians: a fir's shade shoots lie in the plane of their branch, and the plates
/// show from the side by the fall of their branches. In the light of the upper crown
/// the shoots stand less level, by up to `FAN_SUN_ROLL` more.
const FAN_ROLL: f32 = 0.3;
/// Where the sprays of a fir keep apart (`ConiferParams::brush`): how much of
/// `FAN_SPREAD` the branches of a ring leave within, so that two rings do not cross;
/// the most a side branch sags, in `FAN_SAG`; and by how much a branch leaves higher or
/// lower where its way is taken, radians.
const APART_SPREAD: f32 = 0.35;
const APART_SAG: f32 = 1.4;
/// How far below its branch the end of a side branch hangs at most, metres; the
/// shares of its length it tries in turn; and the angle between a branch and the
/// plates of its sprays, radians: they lie over one another as the tiles of a roof.
const APART_DROP: f32 = 0.09;
const APART_LENGTHS: [f32; 5] = [1.0, 0.75, 0.5, 0.25, 0.0];
const APART_PITCH: f32 = 0.12;
/// Between two rings there, short shoots stand on the trunk and hide it, in rows round
/// it (see `FAN_BETWEEN`). Each row by where in the gap it is seated, as a share of
/// the gap from the ring below; how steeply its sprays stand, radians above level; and
/// how many they are. The first row stands out from the trunk over the feet of the
/// ring's branches, the second lies close against the bark inside it, the third
/// stands out over both. The sprays of one row stand at nearly one angle, so that
/// none cuts through its neighbour.
const APART_ROWS: [(f32, f32, u32); 3] = [(0.15, 0.95, 4), (0.27, 1.4, 3), (0.45, 0.95, 4)];
const APART_BETWEEN: u32 = APART_ROWS[0].2 + APART_ROWS[1].2 + APART_ROWS[2].2;
/// By how much the sprays of a row differ in that angle, radians; how much smaller
/// they are than a ring's; and how far under the ring above they end, metres.
const APART_RISE: f32 = 0.05;
const APART_SMALL: f32 = 0.55;
const APART_HEADROOM: f32 = 0.015;
/// The twig such a shoot stands on: how thick, metres, and how long, as shares of
/// its spray.
const APART_TWIG: f32 = 0.003;
const APART_STUB: (f32, f32) = (0.25, 0.45);
/// How deep in the trunk that twig starts, as a share of the trunk's radius: a trunk
/// drawn with five sides is a fifth thinner between its corners than the bark.
const APART_ROOT: f32 = 0.3;
/// By how much the branches of a ring leave higher and lower in turn there, radians:
/// the sprays of one lie over those of the next.
const APART_STAGGER: f32 = 0.12;
const APART_TILTS: [f32; 5] = [0.0, 0.06, -0.06, 0.12, -0.12];
/// A flat spray's sprigs against `sprig_size`: with the spread they are drawn in, a
/// sprig at the foot of the crown is on average the size the card was measured at.
const FAN_LIFE: f32 = 1.05;
/// A fir's leader ends in a shoot of the year, this thick under its bud (radius,
/// metres): its trunk keeps that much of its cross-section at the very top, and
/// never more than `LEADER_SHARE`.
const FAN_LEADER: f32 = 0.004;
/// How much less a fir's leader grows each year as its top goes flat
/// (`ConiferParams::nest`): the height of ring `w` of `n` below the tip goes with
/// `(w / n)` to the power of 1 and this much of `nest`, so the rings of a flat top
/// crowd under it and those of a young tree stand evenly.
const FAN_SLOWS: f32 = 0.5;
/// The top branches of a fir whose top is all flat (`ConiferParams::nest` 1) reach
/// this share of the lowest ring's reach, and with less of it the square of that
/// share: a tree of a hundred years still has a leader over shoots of a year.
const FAN_FLAT: f32 = 0.52;
/// See where a ring's branches are turned up: how far over the leader's tip one may
/// stand, as a share of its length.
const FAN_OVERTOP: f32 = 0.25;
/// What a fir's branch takes of the trunk's cross-section grows with its reach to
/// this power: it feeds a plate of sprays, and their needles grow with its area.
/// The trunk then thins towards the top as a fir's does, to 3 cm three leaders
/// below the tip of a photographed one.
const FAN_PIPE: f32 = 2.0;
/// A fir's branch is no longer than it has had the years to grow: its first shoot
/// is `FAN_YOUNG_REACH.0` of the leader of its year, and each year after it grows
/// `FAN_YOUNG_REACH.1` of what the leader does. On the photographed top the branches
/// of the youngest ring are 0.7 of the leader, and the crown reaches 0.65 of its
/// depth three rings down, 0.55 four rings down and 0.47 below that.
const FAN_YOUNG_REACH: (f32, f32) = (0.7, 0.45);
/// The branches of a fir's top ring rise this many degrees more than its `lift`
/// gives, and those of each ring below less, 1/e of it every `FAN_RISE.1` rings:
/// young branches stand up beside the leader, and their weight bends them down as
/// they grow. Those of the photographed top ring rise 13 to 77 degrees, and those
/// of the eight rings under it 30 to 40.
const FAN_RISE: (f32, f32) = (25.0, 8.0);
/// The branches of a fir's top `FAN_SHOOTS` rings are too young for a sprig's card,
/// which is four years of shoot. Those of the top ring are one shoot of last year;
/// those of the second have grown on and put out a pair of side shoots, each
/// `FAN_SHOOT_SIDE` of what the branch grew beside it (as on the card).
/// Where the top has gone flat (`ConiferParams::nest`) no ring is that young.
const FAN_SHOOTS: u32 = 2;
const FAN_SHOOT_SIDE: (f32, f32) = (0.52, 0.66);
/// Where on the card a shoot of one year is, clear of its side shoots: the last
/// year of the leading shoot. Half its width as a share of the card's, then `v`
/// at its foot, where a piece that another follows is cut, at its bud and past
/// the needles round the bud.
const FAN_SHOOT_U: f32 = 0.07;
const FAN_SHOOT_V: [f32; 4] = [0.15, 0.07, 0.055, 0.025];
/// A young shoot is drawn piece by piece, each the card's shoot drawn this many
/// times as long: a shoot of the top grows several times what the card's shade
/// shoot grew in its year, and its needles are no longer.
const FAN_SHOOT_STRETCH: f32 = 2.5;
/// A fir's trunk has at least `FAN_TRUNK.0` joints, and a branch starts `FAN_TRUNK.1`
/// metres nearer its axis than a conifer's does. Wind bows a trunk joint by joint;
/// between two joints 6.5 m apart the top of a fir stands 2 cm off where its branches
/// are, and there it is 3 cm thick.
const FAN_TRUNK: (u32, f32) = (8, 0.03);
/// A fir's cones stand in groups: a branch that bears them has up to
/// `FAN_CONE_GROUP.1` at this share of its places, in a row along it, each
/// `FAN_CONE_GROUP.2` of a cone's length from the next (a cone is a third as thick
/// as it is long).
const FAN_CONE_GROUP: (f32, u32, f32) = (0.8, 3, 0.36);

/// Where on a sprig's card a shoot of one year is, for [`shoot`]: the middle of it
/// and half its width as shares of the card's, `v` at its foot, where a piece that
/// another follows is cut, at its bud and past the needles round the bud, and how
/// many times as long as on the card a piece is drawn.
struct Strip {
    centre: f32,
    u: f32,
    v: [f32; 4],
    stretch: f32,
}
const FAN_STRIP: Strip = Strip {
    centre: 0.5,
    u: FAN_SHOOT_U,
    v: FAN_SHOOT_V,
    stretch: FAN_SHOOT_STRETCH,
};
/// A larch's: this year's long shoot at the end of its card's straight branchlet,
/// with single needles. A leader grows several times what a hanging branchlet does.
const LIMP_STRIP: Strip = Strip {
    centre: 0.07,
    u: 0.045,
    v: [0.235, 0.09, 0.045, 0.02],
    stretch: 1.5,
};
/// A larch's whip: all of that branchlet. Its wood of earlier years with the
/// rosettes on it is drawn piece by piece, and the last piece ends in this year's
/// long shoot. A young branch is one, and so is the end of an old branch.
const LIMP_WHIP: Strip = Strip {
    centre: 0.07,
    u: 0.07,
    v: [0.99, 0.45, 0.045, 0.015],
    stretch: 1.0,
};
/// A larch's branch (`ConiferParams::weep`) is a whip with side whips for its first
/// `LIMP_YOUNG` years: the top of the tree is a spire of them. A side whip is
/// `LIMP_SIDE` of what is left of the branch beyond its joint.
const LIMP_YOUNG: u32 = 6;
const LIMP_SIDE: (f32, f32) = (0.45, 0.7);
/// Between two rings of whips the trunk bears this many weak shoots, each this
/// share of the reach of the ring under it.
const LIMP_BETWEEN: (u32, f32, f32) = (5, 0.3, 0.8);
/// An older branch bears side branches, to one side and the other by turns: each as
/// long as this share of what is left of the branch beyond it, and never over
/// `LIMP_LONGEST` metres. It leaves at `LIMP_FORK` degrees to the branch and falls
/// `LIMP_SAG` below it for each unit it runs, give or take.
const LIMP_GROWTH: f32 = 0.45;
const LIMP_LONGEST: f32 = 1.6;
const LIMP_FORK: (f32, f32) = (48.0, 66.0);
const LIMP_SAG: f32 = 0.3;
/// A side branch's wood against its branch's at the joint, and its greatest radius.
const LIMP_WOOD: (f32, f32) = (0.45, 0.012);
/// Pieces of curtain hang along a side branch one every this share of a card's
/// width, and along the branch itself beyond this share of its length: the wood
/// near the trunk is bare.
const LIMP_STEP: f32 = 1.0;
const LIMP_BARE: f32 = 0.15;
/// A larch's branch is a four-sided tube from the first of these radii at its foot
/// and five-sided from the second; thinner ones are three-sided.
const LIMP_ROUND: (f32, f32) = (0.015, 0.035);
/// A larch's branch has a joint for every this many places a curtain hangs from.
const LIMP_JOINT: u32 = 2;
/// A piece of curtain stands at this many degrees to its wood, seen from above.
const LIMP_BARB: (f32, f32) = (30.0, 55.0);
/// How big a piece of curtain is against `sprig_size` on a branch that has just
/// stopped being a whip, and how many years later it is full size: the branchlets
/// of a young branch are a year or two long.
const LIMP_GROWN: (f32, f32) = (0.6, 10.0);
/// A branch grows about this many metres a year. The branches of an old tree's flat
/// top stand in its youngest rings and are as old as they are long.
const LIMP_YEAR: f32 = 0.3;
/// A branch's own end and a side branch's: a whip this many card lengths long.
const LIMP_END: f32 = 0.7;
/// The outer half of a larch's branch turns up by this many radians in all:
/// "downswept branches, ascending near the ends".
const LIMP_UPTURN: f32 = 0.55;
/// As `FAN_YOUNG_REACH`, for a larch: the whips of its top reach up beside the
/// leader, and the top is a cone as wide as it is deep three metres down.
const LIMP_YOUNG_REACH: (f32, f32) = (0.7, 0.55);
/// A larch's branches stand in uneven tiers: each leaves the trunk up to this share
/// of the way to the next ring above or below its own, and `LIMP_SPREAD` degrees
/// above or below the others. This share of them are smaller branches between the
/// main ones, so much shorter.
const LIMP_JITTER: f32 = 0.45;
const LIMP_SPREAD: f32 = 9.0;
const LIMP_MINOR: (f32, f32, f32) = (0.35, 0.45, 0.75);

/// The crown's top branches never reach less than this share of the lowest ring's
/// reach when the top is all flat (`ConiferParams::nest` 1), and those of the top
/// ring rise this many degrees more than they would. The rise sets in over the top
/// `NEST_SHARE` of the crown.
const NEST_REACH: f32 = 0.46;
const NEST_RISE: f32 = 42.0;
const NEST_SHARE: f32 = 0.3;
/// Upright cones (`ConeShape::Upright`) stand only on the rings above this share of
/// the crown's height.
const CONE_TOP: f32 = 0.78;

/// How much of its smooth young skin a stem of this radius still wears, see
/// [`ConiferParams::young_bark`]: 1 all of it, 0 none.
fn skin_youth(p: &ConiferParams, radius: f32) -> f32 {
    let skin = p.young_bark;
    if skin <= 0.0 {
        return 0.0;
    }
    let t = ((radius - skin) / (2.0 * skin)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// How often a conifer branch at `tn` (0 the foot of the crown, 1 its top) dies
/// against the crown's mean. An old conifer's branches die from the foot of its crown
/// up, shaded by the ones above: an old spruce holds grey dead branches under its
/// green, and its living crown climbs the trunk. `dieback` turned upside down.
fn conifer_dieback(tn: f32) -> f32 {
    dieback(1.0 - tn)
}

/// A number in 0..1 of its own for the branch (or shoot) `a`, `b` of a tree.
fn fate(seed: u32, salt: u64, a: u32, b: u32) -> f32 {
    Rng::new(
        (u64::from(seed) << 32)
            ^ u64::from(a).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(b).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ salt,
    )
    .f32()
}

/// Xored with the seed for the generator of a pine's single needles.
const NEEDLE_SEED: u64 = 0x4e45_4544_4c45;

/// The bark of a pine's shoots when it has single needles: grey-brown and scaly with
/// the scars of fallen needles, where the limbs and trunk are orange.
const TWIG_COLOR: [f32; 3] = [0.62, 0.58, 0.51];

/// The joints of a shoot with single needles between one year's growth and the next:
/// it kinks there, and forks.
const YEAR_JOINTS: [usize; 2] = [3, 6];

pub(crate) fn build(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    if p.habit == ConiferHabit::Pine {
        return pine(p, detail, seed, rng, out);
    }
    if p.habit == ConiferHabit::Ascending {
        return ascending(p, detail, seed, rng, out);
    }
    if p.brush > 0.0 && p.fan > 0.0 && p.needle_shape == LeafShape::Comb {
        return kept_apart(p, detail, seed, rng, out).0;
    }
    rings(p, detail, seed, rng, out, None).0
}

/// A fir whose sprays keep apart, which is grown three times. The first pass finds where
/// its branches run. The second lays the sprays along the branches, clear of all that
/// wood. The third draws the tree, with the side branches and their sprays in the room
/// that is left. So no branch runs through a spray laid before it, and no side branch
/// crowds out the end of its neighbour. The passes draw the same random numbers, and
/// the first two are grown in full, whatever level of detail the third draws.
///
/// Also what the last pass leaves, for the tests.
fn kept_apart(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> (WindResponse, Sketch) {
    let study = |known: Option<&Sketch>| {
        let mut scrap = Builder::default();
        scrap.mute(true);
        rings(p, detail, seed, &mut rng.clone(), &mut scrap, known).1
    };
    let wood = study(None);
    let plates = study(Some(&wood));
    rings(p, detail, seed, rng, out, Some(&plates))
}

/// A conifer with rings of branches. `known` is what the passes before this one found,
/// for a fir whose sprays keep apart (see [`build`]); the first pass has none.
fn rings(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
    known: Option<&Sketch>,
) -> (WindResponse, Sketch) {
    // The trunk's bark is as young as the trunk is thin, and a branch much thinner
    // than the trunk still wears its skin where the trunk has bark.
    let youth = skin_youth(p, p.trunk_radius);
    // Needles round the shoots of a fir's sprays: the shoots are those of its picture.
    let (crest, crests) = match p.needle_shape {
        LeafShape::Comb => (p.brush.clamp(0.0, 1.0), crate::texture::comb_crests()),
        _ => (0.0, &[][..]),
    };
    let bark = || skin_material(p.bark, p.bark_color, seed, youth);
    let skin = || skin_material(p.bark, p.bark_color, seed, 1.0);
    let needles = || leaf_material(p.needle_shape, p.needle_color, p.needle_accent, 1);
    let (grey, dry) = old_age(p, seed);
    let aspect = p.needle_shape.aspect();
    let bark_v = 1.0 / (TAU * p.trunk_radius).max(0.05);
    let mut ragged = Rng::new(u64::from(seed) ^ RAGGED_SEED);
    let fan = p.fan.clamp(0.0, 1.0);
    let nest = p.nest.clamp(0.0, 1.0);
    let weep = p.weep.clamp(0.0, 1.0);
    // A fir and a larch grow a ring of branches a year under a leader as thin as a
    // shoot, and their youngest branches are shoots.
    let yearly = fan > 0.0 || weep > 0.0;
    let strip = if fan > 0.0 { &FAN_STRIP } else { &LIMP_STRIP };
    let young_span = if fan > 0.0 && p.hang > 0.0 {
        FRINGE_YOUNG_REACH
    } else if fan > 0.0 {
        FAN_YOUNG_REACH
    } else {
        LIMP_YOUNG_REACH
    };

    // Where the rings of branches leave the trunk, and how far each reaches: a branch
    // takes a share of the trunk's cross-section in proportion to its reach.
    let whorls = p.whorls.max(1);
    let per_whorl = detailed(p.branches_per_whorl as f32, detail.clamp(0.6, 1.2), 3);
    // Where a fir's ring `w` leaves. Its top ring leaves where last year's leader
    // began, one gap below the tip. As the top goes flat the leader grows less each
    // year: the rings under it stand closer.
    let fir_ring = |w: u32| {
        let below = 1.0 - (w as f32 + 0.3) / (whorls as f32 + 0.3);
        1.0 - (1.0 - p.crown_start) * below.powf(1.0 + FAN_SLOWS * nest)
    };
    // How long a fir's branch that leaves at `t` has had the years to grow.
    let leader = 1.0 - fir_ring(whorls - 1);
    let young_reach =
        |t: f32| p.height * (young_span.1 * (1.0 - t) + (young_span.0 - young_span.1) * leader);
    let rings: Vec<(f32, f32)> = (0..whorls)
        .map(|w| {
            let tn = w as f32 / whorls as f32;
            let reach = p.height
                * p.branch_length
                * (1.0 - tn)
                    .powf(p.crown_shape.max(0.05))
                    .max(0.06)
                    .max(nest * NEST_REACH);
            if yearly {
                // A fir's branches are as long as their years let them be, or where
                // the top has gone flat as long as that makes them: those have
                // outgrown the leader.
                let t = fir_ring(w);
                let young = young_reach(t);
                // Past the shoots of the top rings a branch ends in a sprig, which
                // reaches its own length beyond the wood: the wood is that much less.
                let young = if weep > 0.0 {
                    // A larch's whip is all wood; an older branch ends in a whip
                    // that reaches beyond its wood.
                    if whorls - w > LIMP_YOUNG {
                        (young - LIMP_END * p.sprig_size).max(0.25 * young)
                    } else {
                        young
                    }
                } else if whorls - w > FAN_SHOOTS {
                    let sprig = p.sprig_size * (0.6 + 0.4 * (1.0 - tn) + fan * FAN_TOP * tn);
                    (young - sprig * FAN_LIFE).max(0.25 * young)
                } else {
                    young
                };
                let flat = p.height * p.branch_length * nest * nest * FAN_FLAT;
                (t, reach.min(young.max(flat)))
            } else {
                (
                    p.crown_start + (1.0 - p.crown_start) * (tn + 0.3 / whorls as f32) * 0.97,
                    reach,
                )
            }
        })
        .collect();
    let taper = if yearly {
        let tip = (FAN_LEADER / p.trunk_radius.max(1e-3))
            .powi(2)
            .min(LEADER_SHARE);
        let fed: Vec<(f32, f32)> = rings
            .iter()
            .map(|&(t, reach)| (t, reach.powf(FAN_PIPE)))
            .collect();
        Taper::forked(&fed, tip).unwrap_or(Taper::even(0.0, tip))
    } else {
        Taper::forked(&rings, LEADER_SHARE).unwrap_or(Taper::even(0.0, LEADER_SHARE))
    };
    let twig = Taper::even(0.0, TWIG_TIP_SHARE);

    // Trunk.
    let segments = if yearly {
        detailed(10.0, detail, 4).max(FAN_TRUNK.0)
    } else {
        detailed(10.0, detail, 4)
    };
    // How far from the trunk's axis a branch starts.
    let seat = |outward: Vec3, trunk_r: f32| {
        if yearly {
            outward * ((trunk_r - FAN_TRUNK.1).max(0.0) * 0.6)
        } else {
            outward * trunk_r * 0.6
        }
    };
    let lean = rng.unit_vec3() * 0.01;
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            TubePoint {
                pos: Vec3::Y * p.height * t + lean * p.height * t * t,
                radius: p.trunk_radius * (taper.radius(t) + 0.5 * (-t * 16.0).exp()),
                sway: 0.0,
                limb: Limb::ZERO,
            }
        })
        .collect();
    let rough = add_bark(&p.wood, &mut trunk, p.height);
    // A star stands on the very top of the trunk, so a dressed tree keeps all of it.
    let (drawn, drawn_rough) = if p.festive.star > 0.0 {
        (trunk.clone(), rough.clone())
    } else {
        shown_trunk(out, &trunk, &rough, p.height)
    };
    // Where an old trunk has thinned to a young stem, up in the crown, it wears its
    // skin as the branches there do.
    let skinned = (p.young_bark > 0.0 && youth < 1.0 && drawn_rough.len() == drawn.len())
        .then(|| drawn.iter().position(|j| skin_youth(p, j.radius) > 0.5))
        .flatten()
        .filter(|&i| i > 0 && i + 1 < drawn.len())
        .unwrap_or(drawn.len() - 1);
    out.part("bark", bark).tube_sunk(
        &drawn[..=skinned],
        &drawn_rough[..(skinned + 1).min(drawn_rough.len())],
        detailed(9.0, detail, 5),
        Vec2::new(2.0, bark_v),
        0.0,
        0.0,
        p.wood.sink,
    );
    if skinned + 1 < drawn.len() {
        out.part("young bark", skin).tube_rough(
            &drawn[skinned..],
            &drawn_rough[skinned..],
            detailed(9.0, detail, 5),
            Vec2::new(2.0, bark_v),
            0.0,
            0.0,
        );
    }
    let trunk_at = |t: f32| -> (Vec3, f32) {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        (
            trunk[i].pos.lerp(trunk[i + 1].pos, k),
            trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
        )
    };
    // The trunk where a ring leaves it: what the ring's cards are fixed to.
    let ring_joint = |t: f32| -> TubePoint {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        TubePoint {
            pos: trunk[i].pos.lerp(trunk[i + 1].pos, k),
            radius: trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
            sway: trunk[i].sway + (trunk[i + 1].sway - trunk[i].sway) * k,
            limb: trunk[i].limb,
        }
    };

    // Sprays with needles round their shoots are bodies: none is laid through another
    // or through wood.
    let apart = crest > 0.0 && fan > 0.0;
    // Which of its three passes this is: the one that finds the wood, the one that
    // lays the sprays along the branches, or the last.
    let finds_wood = apart && known.is_none();
    let lays_plates = apart && known.is_some_and(|known| known.plates.is_none());
    let last = !apart || known.is_some_and(|known| known.plates.is_some());
    let room = std::cell::RefCell::new(match known {
        Some(known) => Room::seeded(p.sprig_size, known),
        None => {
            let mut room = Room::new(p.sprig_size);
            for pair in trunk.windows(2) {
                room.wood(
                    pair[0].pos,
                    pair[1].pos,
                    pair[0].radius.max(pair[1].radius),
                    0,
                );
            }
            room
        }
    });
    // Branches and side branches by number, and what the first pass notes: how each
    // branch leaves and how the sprays along it lie.
    let (mut boughs, mut sticks) = (0u32, 0u32);
    let mut tilts: Vec<Option<f32>> = Vec::new();
    let mut plates: Vec<Option<(Leaf, u32)>> = Vec::new();
    let mut recalled = 0usize;
    let droop = p.droop.to_radians();
    let crown = crown_centre(p);
    // How far a flat spray at `tn` up the crown is a sun shoot, 0 to 1.
    let sun_at = |tn: f32| {
        let sun = ((tn - FAN_SUN.0) / (FAN_SUN.1 - FAN_SUN.0)).clamp(0.0, 1.0);
        p.fan.clamp(0.0, 1.0) * sun * sun * (3.0 - 2.0 * sun)
    };
    // Where a garland can lie on the branches, if the tree is dressed.
    let mut hangs: Vec<festive::Hang> = Vec::new();
    let mut spin = rng.f32() * TAU;
    for w in 0..whorls {
        let tn = w as f32 / whorls as f32;
        let (t, reach) = rings[w as usize];
        let (origin, trunk_r) = trunk_at(t);
        // How many years a fir's ring has grown, and whether its branches are still
        // shoots; how much more they rise for being young.
        let years = whorls - w;
        let shoots = yearly
            && years <= if weep > 0.0 { LIMP_YOUNG } else { FAN_SHOOTS }
            && p.height * p.branch_length * nest * nest * FAN_FLAT <= young_reach(t);
        let rise =
            FAN_RISE.0.to_radians() * (-((years - 1) as f32) / FAN_RISE.1).exp() * (1.0 - nest);
        // Leonardo's rule: the branches of the ring share what the trunk loses here.
        let pipe = p.trunk_radius * taper.child(w as usize) / (per_whorl as f32).sqrt();
        spin += 0.7 + rng.f32();
        // Further away the whole ring is one cluster, its cards fixed to the trunk.
        let ring = ringed(out);
        out.mute(false);
        let ring_carded = ring && out.begin_cluster(&[ring_joint(t)], ring_phase(w), crown);
        for b in 0..per_whorl {
            let mut r = rng.fork();
            // A larch's branch leaves the trunk a little above or below its ring.
            let (origin, trunk_r) = if weep > 0.0 && !shoots {
                let next = rings.get(w as usize + 1).map_or(1.0, |ring| ring.0);
                trunk_at(t + (next - t) * LIMP_JITTER * r.signed())
            } else {
                (origin, trunk_r)
            };
            // A lower level of detail leaves out some branches with all they carry,
            // unless voxels draw them.
            let kept = out.keeps_twig(false);
            let muted = ring_carded || (!kept && !voxelled(out));
            out.mute(muted);
            let a = spin + (b as f32 + r.signed() * 0.25) / per_whorl as f32 * TAU;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            let mut length = reach * r.range(0.8, 1.1);
            // Lost and dead branches, most of them low down in the shade. A lost one is
            // still grown, unseen, so the numbers stay in step.
            let (lost, dead) = if p.gaps > 0.0 {
                let shade = (1.0 - tn).powi(2);
                let roll = ragged.f32();
                let lose = p.gaps * (0.2 + 0.4 * shade);
                length *= 1.0 - 0.45 * p.gaps * ragged.f32();
                (roll < lose, roll < lose + p.gaps * 0.8 * shade)
            } else {
                (false, false)
            };
            if lost {
                out.mute(true);
            }
            if dead {
                length *= 0.7;
            }
            // Between a larch's main branches stand smaller ones.
            if weep > 0.0 && !shoots && r.chance(LIMP_MINOR.0) {
                length *= r.range(LIMP_MINOR.1, LIMP_MINOR.2);
            }
            // An old crown's lowest branches die, shaded by those above.
            let dies = p.dead > 0.0
                && !(lost || dead)
                && fate(seed, DEAD_SEED, w, b) < p.dead.min(1.0) * conifer_dieback(tn);
            let phase = r.f32();
            // Hanging branches lift again at the tip; upswept ones stay close to the trunk.
            let angle = -droop * r.range(0.8, 1.2);
            // A fir's upper branches rise, and those under the leader of an old one
            // grow up past it.
            let angle = if apart {
                angle + fan * FAN_SPREAD * APART_SPREAD * r.signed()
            } else if fan > 0.0 {
                angle + fan * FAN_SPREAD * r.signed()
            } else if weep > 0.0 {
                angle + LIMP_SPREAD.to_radians() * r.signed()
            } else {
                angle
            };
            let angle = if p.lift != 0.0 || nest > 0.0 {
                let top = ((tn - (1.0 - NEST_SHARE)) / NEST_SHARE).clamp(0.0, 1.0);
                angle + (p.lift * tn.powf(1.5) + nest * NEST_RISE * top * top).to_radians()
            } else {
                angle
            };
            // A fir's branch stands no higher over the leader's tip than `FAN_OVERTOP`
            // of its length: the branches of a flat top spread level under it.
            let angle = if yearly {
                let over = (p.height * (1.0 - t) + FAN_OVERTOP * length) / length.max(1e-3);
                (angle + rise).min(over.min(1.0).asin())
            } else {
                angle
            };
            let pairs = ((length * p.sprig_density * detail.clamp(0.5, 1.5)).round() as u32).max(1);
            // Sprigs and cones sit at the joints of their branch: wind bends a branch
            // joint by joint, and anything fixed between two joints would come off it.
            let steps = if shoots {
                if weep > 0.0 {
                    (years + 1).clamp(2, 6)
                } else {
                    2
                }
            } else if weep > 0.0 {
                // A larch's branch is straight between its joints, and wind moves
                // what hangs between two of them as it moves the wood there.
                (pairs + 1).div_ceil(LIMP_JOINT).max(2)
            } else {
                detailed(4.0, detail, 2).max(pairs)
            };
            let step = length / steps as f32;
            let swing = 0.55 * (length / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);

            // What the branch carries: its sprigs of needles, its cones (as many as it
            // has on average) and its own wood.
            // A sprig is smaller higher up; a fir's less so, its top is as dense as the rest.
            let high = if fan > 0.0 {
                0.6 + 0.4 * (1.0 - tn) + fan * FAN_TOP * tn
            } else {
                0.6 + 0.4 * (1.0 - tn)
            };
            let sprig = p.sprig_size * high;
            let sun = sun_at(tn);
            // The sprigs of a flat spray's side branch at `s` along the branch.
            let fan_pairs = if p.hang > 0.0 {
                FRINGE_PAIRS
            } else {
                FAN_PAIRS
            };
            let fanned = |s: f32, size: f32| -> u32 {
                let reach = (fan * FAN_GROWTH * (1.0 - s) * length).min(FAN_LONGEST);
                ((reach / (size * FAN_STEP)).round() as u32).max(1)
            };
            // How long a larch's side branch at `s` along the branch is, and how much
            // of its card a hanging branchlet here shows.
            let side_reach = |s: f32| (LIMP_GROWTH * (1.0 - s) * length).min(LIMP_LONGEST);
            let since = ((years as f32).max(length / LIMP_YEAR) - (LIMP_YOUNG + 1) as f32).max(0.0);
            let grown = LIMP_GROWN.0 + (1.0 - LIMP_GROWN.0) * (since / LIMP_GROWN.1).min(1.0);
            let sprigs = if shoots && weep > 0.0 {
                // A whip and its side whips, as strips of needles.
                let grown = if years > 1 { 1.8 } else { 1.0 };
                let strip = if years > 1 { &LIMP_WHIP } else { strip };
                grown * length * 4.0 * strip.u * p.sprig_size / (sprig * sprig)
            } else if shoots {
                // A shoot and what forks from it, as strips of needles.
                let grown = if years > 1 { 1.6 } else { 1.0 };
                grown * length * 4.0 * strip.u / sprig
            } else if weep > 0.0 {
                // The pieces of curtain under the branch and its side branches, and
                // the whips at their ends.
                let card = p.sprig_size * grown;
                let stride = card * aspect * LIMP_STEP;
                let hung: f32 = (0..pairs)
                    .map(|k| {
                        let reach = 0.9 * side_reach((k as f32 + 0.5) / pairs as f32);
                        2.15 + (reach / stride).round()
                    })
                    .sum();
                (0.5 + hung) * (card / sprig).powi(2)
            } else if fan > 0.0 {
                // One sprig at the end of each side branch and pairs of smaller ones
                // behind it, each the area of its size squared.
                let side = 0.5 * (FAN_SIDE.0 + FAN_SIDE.1);
                (1 + FAN_AXIS) as f32
                    + 2.0
                        * (0..pairs)
                            .map(|k| {
                                let cards = fanned((k as f32 + 0.5) / pairs as f32, sprig);
                                1.0 + 2.0 * (cards - 1).min(fan_pairs) as f32 * side * side
                            })
                            .sum::<f32>()
            } else {
                (2 * pairs + 1) as f32
            };
            let mut foliage =
                sprigs * sprig * sprig * aspect * NEEDLE_KG_PER_M2 * p.needle_shape.weight();
            if p.cones {
                foliage += pairs as f32
                    * 0.6
                    * p.cone_density.clamp(0.0, 1.0)
                    * (4.0 / 3.0 * std::f32::consts::PI * 0.3 * 0.5 * 0.3 * p.cone_size.powi(3))
                    * CONE_KG_PER_M3;
            }
            let thinnest = pipe.max(0.003);
            // Strength: the branch is at least as thick as its load needs, and never
            // thicker than the trunk it grows from. Written out here, not through
            // `strong`: the call rounds differently and would change every old conifer.
            let level_part = angle.cos().abs();
            let load = |radius: f32| {
                // Its cross-section shrinks evenly towards the tip, to half on average.
                let wood = std::f32::consts::PI * length * radius * radius * 0.5;
                foliage + wood * p.wood.density
            };
            let thickest = (trunk_r * 0.7).max(thinnest);
            let mut radius = thinnest;
            for _ in 0..3 {
                let moment = GRAVITY * load(radius) * 0.5 * length * level_part;
                radius = p.wood.radius_for(moment).clamp(thinnest, thickest);
            }
            let mass = load(radius);

            boughs += 1;
            let bough = 2 * boughs + 1;
            // Where sprays keep apart, a branch that would run through a spray laid
            // before it, or through other wood, leaves the trunk a little higher or
            // lower: the first of `APART_TILTS` that is free, or as it was. The
            // second pass leaves as the first did.
            let begun = r.clone();
            let found = known.map(|known| known.tilts[boughs as usize - 1]);
            let mut tries = APART_TILTS.iter();
            let (path, dirs) = loop {
                let tilt = match found {
                    Some(tilt) => tilt,
                    None => tries.next().copied(),
                };
                let stagger = if apart {
                    APART_STAGGER * ((b % 3) as f32 - 1.0)
                } else {
                    0.0
                };
                let angle = angle + stagger + tilt.unwrap_or(0.0);
                let mut dir = outward * angle.cos() + Vec3::Y * angle.sin();
                let mut pos = origin + seat(outward, trunk_r);
                let mut path = Vec::with_capacity(steps as usize + 1);
                let mut dirs = Vec::with_capacity(steps as usize + 1);
                for i in 0..=steps {
                    let s = i as f32 / steps as f32;
                    path.push(TubePoint {
                        pos,
                        radius: radius * twig.radius(s),
                        sway: swing * s,
                        limb: Limb::ZERO,
                    });
                    dirs.push(dir);
                    dir = (dir
                        + Vec3::Y * 0.5 * droop.max(0.0) / steps as f32
                        + r.unit_vec3() * 0.05)
                        .normalize();
                    // A larch's branch turns up over its outer half.
                    if weep > 0.0 {
                        let outer = ((s - 0.4) / 0.6).clamp(0.0, 1.0);
                        dir = (dir + Vec3::Y * LIMP_UPTURN * outer / (0.3 * steps as f32))
                            .normalize();
                    }
                    // Sag: the weight further out bends the branch down.
                    let moment = GRAVITY
                        * mass
                        * 0.5
                        * length
                        * Vec2::new(dir.x, dir.z).length()
                        * (1.0 - s).powi(3);
                    dir = p.wood.sag(dir, moment, radius * twig.radius(s), step);
                    // A branch that reaches the ground lies on it.
                    let floor = p.sprig_size * 0.3;
                    if dir.y < 0.0 && pos.y + dir.y * step < floor {
                        dir.y = ((floor - pos.y) / step).clamp(dir.y, 0.0);
                        dir = dir.normalize_or(outward);
                    }
                    pos += dir * step;
                }
                // The branches of a ring crowd at the trunk: what counts is the
                // wood past the first joint.
                let free = !finds_wood
                    || path.windows(2).skip(1).all(|pair: &[TubePoint]| {
                        room.borrow_mut().wood_free(
                            pair[0].pos,
                            pair[1].pos,
                            pair[0].radius.max(pair[1].radius),
                            [bough, 0],
                        )
                    });
                if free || tilt.is_none() {
                    if finds_wood {
                        tilts.push(tilt);
                    }
                    break (path, dirs);
                }
                r = begun.clone();
            };
            if finds_wood {
                for pair in path.windows(2) {
                    room.borrow_mut().wood(
                        pair[0].pos,
                        pair[1].pos,
                        pair[0].radius.max(pair[1].radius),
                        bough,
                    );
                }
            }
            // Where sprays keep apart, all of one branch lie level with one plane, its
            // plate, which rises a little towards the end of the branch: two of them
            // lie one over the other and never cut through each other.
            let plate = {
                let chord = (path[steps as usize].pos - path[0].pos).normalize_or(outward);
                let level = chord.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = level.cross(chord).normalize_or(Vec3::Y);
                (up * APART_PITCH.cos() - chord * APART_PITCH.sin()).normalize_or(Vec3::Y)
            };
            let flat = |dir: Vec3| (dir - plate * dir.dot(plate)).normalize_or(outward);
            // Each branch is a cluster, its wood and all it carries: a far level
            // draws it as voxels, or as cards on a stick of its wood that holds them
            // to the trunk. What they stand for is grown muted, so that the rest stays
            // as it was.
            let cluster = clustered(out) && !ring;
            let carded = cluster && out.begin_cluster(&path, phase, crown);
            // A fir's branch is three-sided wood: its plates hide it. A larch's shows
            // between its curtains, so a thick one is rounder.
            let (wood, sides) = if carded {
                (coarse(&path, &out.cluster_anchors()), 3)
            } else if weep > 0.0 && radius > LIMP_ROUND.0 {
                let sides = if radius > LIMP_ROUND.1 { 5.0 } else { 4.0 };
                (path.clone(), detailed(sides, detail, 3))
            } else if yearly {
                (path.clone(), 3)
            } else {
                (path.clone(), detailed(4.0, detail, 3))
            };
            let (wood_part, wood_material): (_, &dyn Fn() -> MaterialSpec) = if dies {
                ("dead wood", &grey)
            } else if youth < 1.0 && skin_youth(p, radius) > 0.5 {
                ("young bark", &skin)
            } else {
                ("bark", &bark)
            };
            out.part(wood_part, wood_material).tube(
                &wood,
                sides,
                Vec2::new(1.0, bark_v),
                phase,
                r.f32(),
            );
            if carded {
                out.mute(true);
            }

            // Sprigs: pairs to either side of the branch, and one at the tip. A dead
            // branch keeps its wood and loses its needles and cones.
            if dead || dies {
                out.mute(true);
            }
            // A fir's branch bears its cones in groups, or none.
            let bears =
                fan > 0.0 && r.chance((2.0 * p.cone_density).min(1.0) / (FAN_CONE_GROUP.0 * 2.0));
            let sprigged = if shoots {
                // The branch of a top ring: a shoot from the trunk, and in its second
                // year another from the end of that with a pair of side shoots beside it.
                let size = if weep > 0.0 {
                    p.sprig_size
                } else {
                    p.sprig_size * high * FAN_LIFE
                };
                let joint = |i: usize| (path[i].pos, path[i].sway);
                let (foot, end) = (joint(0), joint(steps as usize));
                let run = (end.0 - foot.0).normalize_or(outward);
                let level = run.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = level.cross(run).normalize_or(Vec3::Y);
                let mut draw = |from: (Vec3, f32), to: (Vec3, f32)| {
                    shoot(
                        out, &needles, from, to, up, size, aspect, phase, origin, strip, true,
                        apart,
                    );
                };
                if weep > 0.0 && years > 1 {
                    // A larch's young branch is a whip: its wood of earlier years
                    // bears rosettes, and a pair of side whips leaves each joint.
                    // The older the branch, the more they hang.
                    let last = steps as usize - 1;
                    for i in 0..=last {
                        let ends = i == last;
                        shoot(
                            out,
                            &needles,
                            joint(i),
                            joint(i + 1),
                            up,
                            size,
                            aspect,
                            phase,
                            origin,
                            &LIMP_WHIP,
                            ends,
                            apart,
                        );
                    }
                    for i in 1..=last {
                        let fork = joint(i);
                        let left = (end.0 - fork.0).length();
                        for turn in [-1.0f32, 1.0] {
                            let angle = r.range(LIMP_FORK.0, LIMP_FORK.1).to_radians() * turn;
                            let reach = left * r.range(LIMP_SIDE.0, LIMP_SIDE.1);
                            let sag = weep * LIMP_SAG * (years - 1) as f32 / LIMP_YOUNG as f32
                                * r.range(0.5, 1.5);
                            let dir = (run * angle.cos() + level * angle.sin() - Vec3::Y * sag)
                                .normalize();
                            let gain = (end.1 - fork.1) * reach / left.max(1e-4);
                            whip(
                                out, "needles", &needles, fork, dir, up, reach, size, aspect, gain,
                                phase, origin, true,
                            );
                        }
                    }
                } else if years == 1 {
                    draw(foot, end);
                } else {
                    let fork = joint(steps as usize / 2);
                    draw(foot, fork);
                    draw(fork, end);
                    let grown = (end.0 - fork.0).length();
                    let mut twigs = [(Vec3::ZERO, 0.0f32); 2];
                    for (twig, turn) in twigs.iter_mut().zip([-1.0f32, 1.0]) {
                        let angle = r.range(FAN_FORK.0, FAN_FORK.1).to_radians() * turn;
                        let reach = grown * r.range(FAN_SHOOT_SIDE.0, FAN_SHOOT_SIDE.1);
                        let dir = (run * angle.cos() + level * angle.sin()).normalize();
                        let sway = fork.1 + (end.1 - fork.1) * reach / grown.max(1e-4);
                        draw(fork, (fork.0 + dir * reach, sway));
                        *twig = (fork.0 + dir * reach, sway);
                    }
                    // A Douglas fir's side shoots are drawn in several pieces, on a
                    // twig (see `FRINGE_TWIG`).
                    if p.hang > 0.0 {
                        for (pos, sway) in twigs {
                            let [foot, tip] =
                                [(fork, FRINGE_TWIG), ((pos, sway), 0.0)].map(|(at, radius)| {
                                    TubePoint {
                                        pos: at.0,
                                        radius,
                                        sway: at.1,
                                        limb: Limb::ZERO,
                                    }
                                });
                            out.part(wood_part, wood_material).spike(
                                foot,
                                tip,
                                3,
                                Vec2::new(1.0, bark_v),
                                phase,
                            );
                        }
                    }
                }
                0..0
            } else {
                0..pairs + 1
            };
            // Sprays that keep apart are laid from the end of the branch in: those at
            // the end are the ones seen.
            let sprigged: Vec<u32> = if apart {
                sprigged.rev().collect()
            } else {
                sprigged.collect()
            };
            for k in sprigged {
                let tip = k == pairs;
                let s = if tip {
                    1.0
                } else if weep > 0.0 {
                    (k + 1) as f32 / (pairs + 1) as f32
                } else {
                    (k as f32 + 0.35 + 0.3 * r.f32()) / pairs as f32
                };
                let joint = ((s * steps as f32).round() as usize).clamp(1, steps as usize);
                let (base, along, sway, thick) = if weep > 0.0 && !tip {
                    // Where on the wood between two joints the curtain hangs.
                    let at = s * steps as f32;
                    let i = (at as usize).min(steps as usize - 1);
                    let (a, b) = (&path[i], &path[i + 1]);
                    let k = at - i as f32;
                    (
                        a.pos.lerp(b.pos, k),
                        (b.pos - a.pos).normalize_or(dirs[i]),
                        a.sway + (b.sway - a.sway) * k,
                        a.radius + (b.radius - a.radius) * k,
                    )
                } else {
                    (
                        path[joint].pos,
                        dirs[joint],
                        path[joint].sway,
                        path[joint].radius,
                    )
                };
                let across = along.cross(Vec3::Y).normalize_or(Vec3::X);
                let sides: &[f32] = if tip {
                    &[0.0]
                } else if weep > 0.0 {
                    &[1.0]
                } else {
                    &[-1.0, 1.0]
                };
                for &side in sides {
                    let mut size = p.sprig_size * r.range(0.75, 1.15) * high;
                    // A fir's youngest branches, under the leader, are a year or two
                    // of shoot: their sprigs are no longer than that.
                    if fan > 0.0 {
                        size *= FAN_LIFE;
                        size = size.min((length * FAN_YOUNG).max(p.sprig_size * 0.3));
                    }
                    let mut dir = (along * 0.75 + across * side * 0.8
                        - Vec3::Y * 0.25 * droop.max(0.0)
                        + r.unit_vec3() * 0.15)
                        .normalize();
                    let mut normal = (Vec3::Y + r.unit_vec3() * 0.3).normalize();
                    // Hanging combs: the side shoots of a Norway spruce fall from the
                    // branch in a curtain that faces sideways, more of them lower down.
                    // Some shoots stay level along the top of the branch.
                    let hang = if tip || p.hang <= 0.0 {
                        0.0
                    } else {
                        p.hang * (1.0 - 0.6 * tn) * (r.f32() * 1.6 - 0.3).clamp(0.0, 1.0)
                    };
                    if hang > 0.0 && fan <= 0.0 {
                        dir = dir.lerp(Vec3::NEG_Y + along * 0.2, hang.min(1.0) * 0.85);
                        dir = dir.normalize();
                        let facing = dir.cross(along).normalize_or(across);
                        normal = normal.lerp(facing, hang.min(1.0)).normalize_or(facing);
                        size *= 1.0 + 0.35 * hang;
                    }
                    // Withered sprigs, more of them high in an old crown.
                    let withers = p.withered > 0.0
                        && fate(
                            seed,
                            WITHERED_SEED,
                            w * 256 + b,
                            k * 2 + u32::from(side > 0.0),
                        ) < p.withered.min(1.0) * dieback(tn);
                    let (part, material): (_, &dyn Fn() -> MaterialSpec) = if withers {
                        ("dead needles", &dry)
                    } else {
                        ("needles", &needles)
                    };
                    if weep > 0.0 {
                        // A larch's sprig is a piece of the curtain under a branch:
                        // branchlets side by side, hung from the wood. Its foot lies
                        // along `wood` through `from`, and it hangs `weep` of the way
                        // from level to straight down, to either side of its wood.
                        let card = p.sprig_size * grown * r.range(0.9, 1.1);
                        let curtain =
                            |out: &mut Builder, from: Vec3, wood: Vec3, turn: f32, r: &mut Rng| {
                                let limp = (weep * r.range(0.85, 1.15)).min(1.0);
                                let level = wood.cross(Vec3::Y).normalize_or(across) * turn;
                                let dir = (level * (1.0 - limp)
                                    + Vec3::NEG_Y * limp
                                    + r.unit_vec3() * 0.08)
                                    .normalize();
                                // Its branchlets leave twigs that stand off the wood to
                                // one side and the other by turns, as the barbs of a
                                // feather: the pieces show their faces from any side.
                                let barb = r.range(LIMP_BARB.0, LIMP_BARB.1).to_radians();
                                let wood = wood * barb.cos() + level * barb.sin();
                                let flip = r.chance(0.5);
                                out.part(part, material).leaf(&Leaf {
                                    base: from,
                                    dir,
                                    normal: wood.cross(dir).normalize_or(level),
                                    length: card,
                                    width: card * aspect,
                                    bend: 0.0,
                                    fold: 0.0,
                                    segments: 1,
                                    wind: Wind::new(sway, 0.5, phase),
                                    sway_gain: 0.12,
                                    u_range: if flip { (1.0, 0.0) } else { (0.0, 1.0) },
                                    puff: Some((origin, 0.4)),
                                    floor: Some(0.02),
                                    ..Leaf::default()
                                });
                            };
                        let end = LIMP_END * p.sprig_size;
                        if tip {
                            // The wood beyond the last curtain is young: it bears
                            // rosettes, as a whip does. That curtain hangs from the
                            // branch's last piece of wood, which is straight.
                            if !withers {
                                let (a, b) = (&path[steps as usize - 1], &path[steps as usize]);
                                let k = pairs as f32 / (pairs + 1) as f32 * steps as f32
                                    - (steps - 1) as f32;
                                let level = along.cross(Vec3::Y).normalize_or(Vec3::X);
                                shoot(
                                    out,
                                    &needles,
                                    (a.pos.lerp(b.pos, k), a.sway + (b.sway - a.sway) * k),
                                    (b.pos, b.sway),
                                    level.cross(along).normalize_or(Vec3::Y),
                                    p.sprig_size,
                                    aspect,
                                    phase,
                                    origin,
                                    &LIMP_WHIP,
                                    false,
                                    apart,
                                );
                            }
                            // The branch ends in a whip that reaches beyond its wood.
                            let along = (along + r.unit_vec3() * 0.06).normalize();
                            let reach = end * r.range(0.8, 1.2);
                            whip(
                                out,
                                part,
                                material,
                                (base, sway),
                                along,
                                Vec3::Y,
                                reach,
                                p.sprig_size,
                                aspect,
                                0.1,
                                phase,
                                origin,
                                true,
                            );
                            continue;
                        }
                        // The curtain under the branch itself.
                        if s > LIMP_BARE {
                            curtain(out, base, along, -side, &mut r);
                            curtain(out, base, along, side, &mut r);
                        }
                        // The side branch: a straight stick that moves as the wood
                        // it leaves does, with pieces of curtain along it.
                        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                        let reach = side_reach(s) * r.range(0.7, 1.1);
                        let cards = (reach / (card * aspect * LIMP_STEP)).round() as u32;
                        let fork = r.range(LIMP_FORK.0, LIMP_FORK.1).to_radians();
                        let mut lead = (along * fork.cos() + across * (side * fork.sin())
                            - Vec3::Y * LIMP_SAG * r.range(0.5, 1.5)
                            + r.unit_vec3() * 0.08)
                            .normalize();
                        if cards == 0 {
                            // Too near the branch's end for one: a side whip.
                            let reach = reach.max(0.3 * end) * r.range(0.8, 1.2);
                            whip(
                                out,
                                part,
                                material,
                                (base, sway),
                                lead,
                                Vec3::Y,
                                reach,
                                p.sprig_size,
                                aspect,
                                0.1,
                                phase,
                                origin,
                                false,
                            );
                            continue;
                        }
                        // One that reaches the ground lies on it.
                        let floor = p.sprig_size * 0.3;
                        if lead.y < 0.0 && base.y + lead.y * reach < floor {
                            lead.y = ((floor - base.y) / reach).clamp(lead.y, 0.0);
                            lead = lead.normalize_or(across * side);
                        }
                        let thick = (thick * LIMP_WOOD.0).clamp(0.003, LIMP_WOOD.1);
                        let [foot, top] =
                            [(0.0, thick), (reach, 0.0)].map(|(at, radius)| TubePoint {
                                pos: base + lead * at,
                                radius,
                                sway,
                                limb: Limb::ZERO,
                            });
                        out.part(wood_part, wood_material).spike(
                            foot,
                            top,
                            3,
                            Vec2::new(1.0, bark_v),
                            phase,
                        );
                        for c in 0..cards {
                            let at = (c as f32 + 0.35 + 0.3 * r.f32()) / cards as f32;
                            let turn = if c % 2 == 0 { side } else { -side };
                            curtain(out, base + lead * (reach * at), lead, turn, &mut r);
                        }
                        // Its end is a whip, turned up a little.
                        let on = (lead + Vec3::Y * 0.25 * r.f32()).normalize();
                        let reach_end = end * r.range(0.5, 1.0);
                        whip(
                            out,
                            part,
                            material,
                            (base + lead * (reach * 0.92), sway),
                            on,
                            Vec3::Y,
                            reach_end,
                            p.sprig_size,
                            aspect,
                            0.1,
                            phase,
                            origin,
                            false,
                        );
                        continue;
                    }
                    if !last && !tip {
                        continue;
                    }
                    if apart && !tip {
                        // Sprays that keep apart: a side branch bears one at its end,
                        // level with the plates of its branch, and is as long as
                        // leaves room for it. Where there is no room it bears none
                        // and is not grown.
                        let reach = (fan * FAN_GROWTH * (1.0 - s) * length).min(FAN_LONGEST);
                        let longest = (reach - size * FAN_STEP).max(0.0);
                        let sag = (FAN_SAG * r.range(FAN_SAG_SPREAD.0, APART_SAG))
                            .min(APART_DROP / longest.max(1e-3));
                        dir = (dir - Vec3::Y * sag).normalize();
                        let floor = p.sprig_size * 0.3;
                        if dir.y < 0.0 && base.y + dir.y * longest < floor {
                            dir.y = ((floor - base.y) / longest.max(1e-3)).clamp(dir.y, 0.0);
                            dir = dir.normalize_or(across * side);
                        }
                        let wood = (path[joint].radius * FAN_WOOD.0).clamp(0.003, FAN_WOOD.1);
                        sticks += 1;
                        let own = [2 * sticks, bough];
                        let lead = flat(dir);
                        let level = lead.cross(plate);
                        let spray = |at: f32, turn: f32, size: f32, r: &mut Rng| Leaf {
                            base: base + dir * at,
                            dir: lead * turn.cos() + level * turn.sin(),
                            normal: plate,
                            length: size,
                            width: size * aspect,
                            bend: -0.12 * r.range(0.5, 1.5),
                            fold: 0.0,
                            segments: 1,
                            wind: Wind::new(sway, 0.5, phase),
                            sway_gain: 0.1,
                            puff: Some((origin, 0.4)),
                            crest,
                            crests,
                            ..Leaf::default()
                        };
                        let ending = spray(0.0, 0.0, size, &mut r);
                        let found = APART_LENGTHS.iter().find_map(|&long| {
                            let end = longest * long;
                            if long < 1.0 && longest * (1.0 - long) < 0.02 {
                                return None;
                            }
                            let mut room = room.borrow_mut();
                            if end > 0.0 && !room.wood_free(base, base + dir * end, wood * 0.5, own)
                            {
                                return None;
                            }
                            let ending = Leaf {
                                base: base + dir * end,
                                ..ending
                            };
                            room.fit(&ending, own).map(|leaf| (end, leaf))
                        });
                        let Some((end, ending)) = found else {
                            continue;
                        };
                        if end > 0.0 {
                            room.borrow_mut()
                                .wood(base, base + dir * end, wood * 0.5, own[0]);
                            let [foot, top] =
                                [(0.0, wood), (end, wood * 0.4)].map(|(at, radius)| TubePoint {
                                    pos: base + dir * at,
                                    radius,
                                    sway,
                                    limb: Limb::ZERO,
                                });
                            out.part(wood_part, wood_material).spike(
                                foot,
                                TubePoint { radius: 0.0, ..top },
                                3,
                                Vec2::new(1.0, bark_v),
                                phase,
                            );
                        }
                        out.part(part, material).leaf(&ending);
                        // More lie along its wood behind that one, as along the
                        // branch: a young fir is needled to the trunk.
                        for back in 1.. {
                            let at = end - back as f32 * FAN_STEP * size;
                            if at < 0.2 * size {
                                break;
                            }
                            let leaf = spray(at, 0.0, size * 0.9, &mut r);
                            if let Some(leaf) = room.borrow_mut().fit(&leaf, own) {
                                out.part(part, material).leaf(&leaf);
                            }
                        }
                        if end > size * FAN_PAIR_STEP {
                            for turn in [-1.0f32, 1.0] {
                                let at = end - (0.3 + 0.4 * r.f32()) * FAN_PAIR_STEP * size;
                                let fork = r.range(FAN_FORK.0, FAN_FORK.1).to_radians() * turn;
                                let small = size * r.range(FAN_SIDE.0, FAN_SIDE.1);
                                let leaf = spray(at.max(0.0), fork, small, &mut r);
                                if let Some(leaf) = room.borrow_mut().fit(&leaf, own) {
                                    out.part(part, material).leaf(&leaf);
                                }
                            }
                        }
                        continue;
                    }
                    if fan > 0.0 && !tip {
                        // A flat spray: a side branch in the plane of its branch, a
                        // straight stick that moves as the joint it leaves does. A
                        // sprig is the end of a branch with its own twigs, so one
                        // closes the stick and carries on from it, and smaller ones
                        // fork from the wood behind it, all in the plane of the spray.
                        let cards = fanned(s, size);
                        let stride = size * FAN_STEP;
                        // A long one falls no further below its branch than a short one:
                        // it is stiff wood by then.
                        let run = stride * cards as f32;
                        let sag = (FAN_SAG * r.range(FAN_SAG_SPREAD.0, FAN_SAG_SPREAD.1))
                            .min(FAN_DROP / run);
                        dir = (dir - Vec3::Y * sag).normalize();
                        // One that reaches the ground lies on it.
                        let floor = p.sprig_size * 0.3;
                        if dir.y < 0.0 && base.y + dir.y * run < floor {
                            dir.y = ((floor - base.y) / run).clamp(dir.y, 0.0);
                            dir = dir.normalize_or(across * side);
                        }
                        let end = stride * (cards - 1) as f32;
                        if cards > 1 {
                            let thick = (path[joint].radius * FAN_WOOD.0).clamp(0.003, FAN_WOOD.1);
                            let [foot, end] =
                                [(0.0, thick), (end + 0.3 * stride, 0.0)].map(|(at, radius)| {
                                    TubePoint {
                                        pos: base + dir * at,
                                        radius,
                                        sway,
                                        limb: Limb::ZERO,
                                    }
                                });
                            out.part(wood_part, wood_material).spike(
                                foot,
                                end,
                                3,
                                Vec2::new(1.0, bark_v),
                                phase,
                            );
                        }
                        // The plate's own level: across it, and up from it.
                        let level = dir.cross(normal).normalize_or(across);
                        let up = level.cross(dir).normalize_or(normal);
                        let roll = FAN_ROLL + FAN_SUN_ROLL * sun;
                        let stick = dir;
                        let fringe = p.hang.clamp(0.0, 1.0) * (1.0 - FRINGE_TOP * tn);
                        let mut sprig = |at: f32, turn: f32, size: f32, r: &mut Rng| {
                            let dir = (dir * turn.cos() + level * turn.sin()
                                - Vec3::Y * FAN_FALL * turn.abs()
                                + r.unit_vec3() * 0.06)
                                .normalize();
                            let roll = r.signed() * roll;
                            let side = dir.cross(up).normalize_or(level);
                            let normal = (up * roll.cos() + side * roll.sin()).normalize_or(up);
                            // A hanging one turns down about its own width, as a hand
                            // at the wrist: its face still looks up and out.
                            let (dir, normal) = if fringe > 0.0 {
                                let fall = fringe
                                    * FRINGE_FALL.to_radians()
                                    * r.range(FRINGE_SPREAD.0, FRINGE_SPREAD.1)
                                    * if turn == 0.0 { 1.0 } else { FRINGE_SIDE };
                                let face = (normal - dir * normal.dot(dir)).normalize_or(up);
                                (
                                    dir * fall.cos() - face * fall.sin(),
                                    face * fall.cos() + dir * fall.sin(),
                                )
                            } else {
                                (dir, normal)
                            };
                            out.part(part, material).leaf(&Leaf {
                                base: base + stick * at,
                                dir,
                                normal,
                                length: size,
                                width: size * aspect,
                                bend: -0.12 * r.range(0.5, 1.5),
                                fold: 0.0,
                                segments: 1,
                                wind: Wind::new(sway, 0.5, phase),
                                sway_gain: 0.1,
                                puff: Some((origin, 0.4)),
                                floor: (fringe > 0.0).then_some(0.02),
                                crest,
                                crests,
                                ..Leaf::default()
                            });
                        };
                        sprig(end, 0.0, size, &mut r);
                        for pair in 0..(cards - 1).min(fan_pairs) {
                            for turn in [-1.0f32, 1.0] {
                                let at = end
                                    - (pair as f32 + 0.3 + 0.4 * r.f32()) * FAN_PAIR_STEP * size;
                                let fork = r.range(FAN_FORK.0, FAN_FORK.1).to_radians() * turn;
                                let small = size * r.range(FAN_SIDE.0, FAN_SIDE.1);
                                sprig(at.max(0.0), fork, small, &mut r);
                            }
                        }
                        continue;
                    }
                    let leaf = Leaf {
                        base,
                        dir: if apart { flat(along) } else { dir },
                        normal: if apart { plate } else { normal },
                        length: size,
                        width: size * aspect,
                        bend: -0.35 * r.range(0.5, 1.5) * droop.signum().max(0.0) - 0.1,
                        fold: 0.0,
                        segments: if apart { 1 } else { detailed(2.0, detail, 1) },
                        wind: Wind::new(sway, 0.5, phase),
                        sway_gain: 0.1,
                        puff: Some((origin, 0.4)),
                        floor: (hang > 0.0).then_some(0.02),
                        crest,
                        crests,
                        ..Leaf::default()
                    };
                    let leaf = if !apart {
                        Some(leaf)
                    } else if finds_wood {
                        None
                    } else if lays_plates {
                        let leaf = room.borrow_mut().fit(&leaf, [bough, bough]);
                        plates.push(leaf.map(|leaf| (leaf, bough)));
                        leaf
                    } else {
                        recalled += 1;
                        known
                            .and_then(|known| known.plates.as_ref()?[recalled - 1])
                            .map(|(leaf, _)| leaf)
                    };
                    if let Some(leaf) = leaf {
                        out.part(part, material).leaf(&leaf);
                    }
                    if fan > 0.0 {
                        // They sit at joints, as all a branch carries does.
                        let mut last = steps as usize;
                        // Where sprays keep apart they lie along all of the branch.
                        let axis = if apart { u32::MAX } else { FAN_AXIS };
                        for back in 1..=axis {
                            let behind = back as f32 * FAN_STEP * size;
                            let i = (((length - behind) / step).round().max(0.0) as usize)
                                .min(last.saturating_sub(1));
                            // The last of them at the first joint: a young fir is
                            // needled to the trunk.
                            let i = if apart && last > 1 { i.max(1) } else { i };
                            if i == 0 {
                                break;
                            }
                            last = i;
                            let roll = r.signed() * (FAN_ROLL + FAN_SUN_ROLL * sun);
                            let along = (dirs[i] + r.unit_vec3() * 0.05).normalize();
                            let level = along.cross(Vec3::Y).normalize_or(across);
                            let up = level.cross(along).normalize_or(Vec3::Y);
                            let leaf = Leaf {
                                base: path[i].pos,
                                dir: if apart { flat(along) } else { along },
                                normal: if apart {
                                    plate
                                } else {
                                    (up * roll.cos() + level * roll.sin()).normalize_or(up)
                                },
                                length: size * 0.9,
                                width: size * 0.9 * aspect,
                                bend: -0.12 * r.range(0.5, 1.5),
                                fold: 0.0,
                                segments: 1,
                                wind: Wind::new(path[i].sway, 0.5, phase),
                                sway_gain: 0.1,
                                puff: Some((origin, 0.4)),
                                crest,
                                crests,
                                ..Leaf::default()
                            };
                            let leaf = if !apart {
                                Some(leaf)
                            } else if finds_wood {
                                None
                            } else if lays_plates {
                                let leaf = room.borrow_mut().fit(&leaf, [bough, bough]);
                                plates.push(leaf.map(|leaf| (leaf, bough)));
                                leaf
                            } else {
                                recalled += 1;
                                known
                                    .and_then(|known| known.plates.as_ref()?[recalled - 1])
                                    .map(|(leaf, _)| leaf)
                            };
                            if let Some(leaf) = leaf {
                                out.part(part, material).leaf(&leaf);
                            }
                        }
                    }
                }
                let cone_ring = if p.cone_shape == ConeShape::Upright {
                    tn > CONE_TOP
                } else {
                    fan <= 0.0 || p.hang <= 0.0 || tn > FRINGE_CONES
                };
                // A fir's cones stand on the needled end of the branch, among the
                // shoots of its last years, and twice as often there.
                let cone_from = if fan > 0.0 {
                    FAN_CONES
                } else if matches!(p.cone_shape, ConeShape::Upright | ConeShape::Egg) {
                    0.15
                } else {
                    0.4
                };
                let cone_chance = if fan > 0.0 {
                    if bears { FAN_CONE_GROUP.0 } else { 0.0 }
                } else {
                    p.cone_density
                };
                if p.cones && !tip && s > cone_from && cone_ring && r.chance(cone_chance) {
                    let lean = if p.cone_shape == ConeShape::Upright {
                        0.08
                    } else {
                        0.2
                    };
                    // A larch's cone stands on its branch, more or less upright.
                    let lean = if p.cone_shape == ConeShape::Egg {
                        0.3
                    } else {
                        lean
                    };
                    // A fir's stand a few in a row on the branch, about the joint.
                    let group = if fan > 0.0 {
                        1 + (r.f32() * FAN_CONE_GROUP.1 as f32) as u32
                    } else {
                        1
                    };
                    for g in 0..group {
                        let size = p.cone_size * r.range(0.8, 1.15);
                        let axis = (Vec3::Y + r.unit_vec3() * lean).normalize();
                        let off =
                            (g as f32 - 0.5 * (group - 1) as f32) * FAN_CONE_GROUP.2 * p.cone_size;
                        cone(
                            out,
                            p,
                            base + along * off,
                            axis,
                            size,
                            detail,
                            Wind::new(sway, 0.0, phase),
                        );
                    }
                }
            }
            // A dressed tree's baubles and lights hang where its cones would.
            if p.festive.on() {
                // A branch that ends in a card has a twig under it; a shoot of the
                // top rings ends in its bud.
                let end = (!shoots).then(|| (dirs[steps as usize], sprig));
                festive::dress(
                    out,
                    &p.festive,
                    seed,
                    (w, b),
                    tn,
                    &path,
                    phase,
                    detail,
                    end,
                    &mut |out, foot, tip| {
                        out.part(wood_part, wood_material).spike(
                            foot,
                            tip,
                            3,
                            Vec2::new(1.0, bark_v),
                            phase,
                        );
                    },
                    &mut hangs,
                );
            }
            if dead || lost || carded || dies {
                out.mute(muted);
            }
            if cluster {
                out.end_cluster();
            }
        }
        if fan > 0.0 {
            let next = rings.get(w as usize + 1).map_or(1.0, |ring| ring.0);
            let high = 0.6 + 0.4 * (1.0 - tn) + fan * FAN_TOP * tn;
            // Where sprays keep apart there is room for more of them.
            // The young shoots under the leader are no sprays, and stay as they were.
            let between = if apart && !shoots {
                APART_BETWEEN
            } else {
                FAN_BETWEEN
            };
            for b in 0..between {
                let mut r = rng.fork();
                let kept = out.keeps_twig(false);
                // The lowest are lost to the shade as the crown opens.
                let lost = fate(seed, DEAD_SEED, w, 64 + b) < 2.0 * p.gaps * (1.0 - tn).powi(2);
                // Where cards or voxels draw the branches they are left out: they are
                // of no cluster, and too small to miss there.
                out.mute(lost || !kept || clustered(out));
                let at = t + (next - t) * (b as f32 + 0.3 + 0.4 * r.f32()) / between as f32;
                // Where sprays keep apart they stand in rows round the trunk
                // (`APART_ROWS`), each row turned part of a place from the one under it.
                let (row, place) = {
                    let (mut row, mut place) = (0, b);
                    while row + 1 < APART_ROWS.len() && place >= APART_ROWS[row].2 {
                        place -= APART_ROWS[row].2;
                        row += 1;
                    }
                    (row, place)
                };
                let (low, steep, places) = APART_ROWS[row];
                let at = if apart && !shoots {
                    t + (next - t) * (low + 0.04 * r.f32())
                } else {
                    at
                };
                let (foot, trunk_r) = trunk_at(at);
                let a = spin + (b as f32 + 0.5 + r.signed() * 0.3) / between as f32 * TAU;
                let a = if apart && !shoots {
                    let turn =
                        place as f32 + row as f32 / APART_ROWS.len() as f32 + r.signed() * 0.1;
                    spin + turn / places as f32 * TAU
                } else {
                    a
                };
                let outward = Vec3::new(a.cos(), 0.0, a.sin());
                let top = ((tn - (1.0 - NEST_SHARE)) / NEST_SHARE).clamp(0.0, 1.0);
                let angle = -droop * r.range(0.8, 1.2)
                    + fan * FAN_SPREAD * r.signed()
                    + (p.lift * tn.powf(1.5) + nest * NEST_RISE * top * top).to_radians()
                    + rise;
                let dir = (outward * angle.cos() + Vec3::Y * angle.sin() + r.unit_vec3() * 0.08)
                    .normalize();
                let size = p.sprig_size * r.range(0.75, 1.0) * high * FAN_LIFE;
                // There each is one small spray that stands on the trunk, as steeply as
                // its row does.
                let (dir, size) = if apart && !shoots {
                    let angle = steep + APART_RISE * r.signed();
                    let dir = (outward * angle.cos() + Vec3::Y * angle.sin()).normalize();
                    // None is longer than the room under the ring above lets it stand.
                    let room = ((next - at) * p.height - APART_HEADROOM).max(0.0) / angle.sin();
                    (dir, (size * APART_SMALL).min(room))
                } else {
                    (dir, size)
                };
                if shoots {
                    // Nothing stands on the leader but its needles. The trunk under
                    // it, a year older, has put out shoots of a year between its rings.
                    if years > 1 {
                        let from = foot + seat(outward, trunk_r);
                        let reach = (next - t) * p.height * r.range(0.25, 0.45);
                        let level = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                        let up = level.cross(dir).normalize_or(Vec3::Y);
                        let swing =
                            0.55 * (reach / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);
                        let phase = r.f32();
                        shoot(
                            out,
                            &needles,
                            (from, 0.0),
                            (from + dir * reach, swing),
                            up,
                            size,
                            aspect,
                            phase,
                            foot,
                            strip,
                            true,
                            apart,
                        );
                        // A Douglas fir's is drawn in several pieces, on a twig.
                        if p.hang > 0.0 {
                            let (part, material): (_, &dyn Fn() -> MaterialSpec) =
                                if youth < 1.0 && skin_youth(p, FRINGE_TWIG) > 0.5 {
                                    ("young bark", &skin)
                                } else {
                                    ("bark", &bark)
                                };
                            let [foot, tip] =
                                [(0.0, FRINGE_TWIG), (1.0, 0.0)].map(|(s, radius)| TubePoint {
                                    pos: from + dir * reach * s,
                                    radius,
                                    sway: swing * s,
                                    limb: Limb::ZERO,
                                });
                            out.part(part, material).spike(
                                foot,
                                tip,
                                3,
                                Vec2::new(1.0, bark_v),
                                phase,
                            );
                        }
                    }
                    continue;
                }
                let stride = size * FAN_STEP;
                let length = (reach * FAN_BETWEEN_REACH * r.range(0.7, 1.1)).max(stride);
                let length = if apart {
                    size * r.range(APART_STUB.0, APART_STUB.1)
                } else {
                    length
                };
                let places = ((length / stride).round() as u32).clamp(1, FAN_BETWEEN_NEEDLED);
                let swing = 0.55 * (length / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);
                let phase = r.f32();
                // Where sprays keep apart they stand on the bark: seated in the trunk,
                // as a ring's branches are, their twigs would crowd each other there.
                let seated = if apart {
                    outward * (trunk_r - APART_TWIG).max(0.0)
                } else {
                    seat(outward, trunk_r)
                };
                let joint = |s: f32, radius: f32| TubePoint {
                    pos: foot + seated + dir * length * s,
                    radius,
                    sway: swing * s,
                    limb: Limb::ZERO,
                };
                let thick = if apart {
                    APART_TWIG
                } else {
                    (trunk_r * 0.2).clamp(0.003, 0.02)
                };
                let (wood_part, wood_material): (_, &dyn Fn() -> MaterialSpec) =
                    if youth < 1.0 && skin_youth(p, thick) > 0.5 {
                        ("young bark", &skin)
                    } else {
                        ("bark", &bark)
                    };
                // Where sprays keep apart they are grown last, where there is room.
                if !last {
                    continue;
                }
                sticks += 1;
                let between = 2 * sticks;
                if apart {
                    let (from, to) = (joint(0.0, 0.0).pos, joint(1.0, 0.0).pos);
                    let mut room = room.borrow_mut();
                    // Its foot stands among the feet of other wood, so only the rest of
                    // it keeps clear of wood. All of it keeps clear of sprays.
                    if !room.spray_free(from, to, thick * 0.5)
                        || !room.wood_free(from.lerp(to, 0.15), to, thick * 0.5, [between, 0])
                    {
                        continue;
                    }
                }
                // As on a ring's side branch: a sprig closes the branch, and pairs
                // of smaller ones fork from it behind that one.
                let level = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                let up = level.cross(dir).normalize_or(Vec3::Y);
                let roll = FAN_ROLL + FAN_SUN_ROLL * sun_at(tn);
                let posed = |s: f32, turn: f32, size: f32, r: &mut Rng| {
                    let base = joint(s, 0.0);
                    let dir = (dir * turn.cos() + level * turn.sin()
                        - Vec3::Y * FAN_FALL * turn.abs()
                        + r.unit_vec3() * 0.06)
                        .normalize();
                    // A spray that stands against the trunk does not roll: see above.
                    let roll = if apart { 0.0 } else { r.signed() * roll };
                    let side = dir.cross(up).normalize_or(level);
                    let leaf = Leaf {
                        base: base.pos,
                        dir,
                        normal: (up * roll.cos() + side * roll.sin()).normalize_or(up),
                        length: size,
                        width: size * aspect,
                        bend: -0.12 * r.range(0.5, 1.5),
                        fold: 0.0,
                        segments: 1,
                        wind: Wind::new(base.sway, 0.5, phase),
                        sway_gain: 0.1,
                        puff: Some((foot, 0.4)),
                        crest,
                        crests,
                        ..Leaf::default()
                    };
                    // It grows from the trunk and lies against it at its foot.
                    if apart {
                        room.borrow_mut().fit(&leaf, [between, 0])
                    } else {
                        Some(leaf)
                    }
                };
                // The one at the end lies along the last of the wood, and more behind
                // it while there is wood: these branches are young, and needled to
                // the trunk.
                let end = (1.0 - 0.75 * size / length).max(0.05);
                let first = posed(end, 0.0, size, &mut r);
                // Where sprays keep apart, a shoot whose end finds no room for its
                // spray is not grown: it would stand bare.
                if apart {
                    if first.is_none() {
                        continue;
                    }
                    let (from, to) = (joint(0.0, 0.0).pos, joint(1.0, 0.0).pos);
                    room.borrow_mut().wood(from, to, thick * 0.5, between);
                }
                let mut root = joint(0.0, thick);
                if apart {
                    // The twig comes out of the trunk along its own line.
                    root.pos -= dir * (APART_ROOT * trunk_r / dir.dot(outward).max(0.15));
                }
                out.part(wood_part, wood_material).spike(
                    root,
                    joint(1.0, 0.0),
                    3,
                    Vec2::new(1.0, bark_v),
                    phase,
                );
                if let Some(leaf) = first {
                    out.part("needles", needles).leaf(&leaf);
                }
                let mut sprig = |s: f32, turn: f32, size: f32, r: &mut Rng| {
                    if let Some(leaf) = posed(s, turn, size, r) {
                        out.part("needles", needles).leaf(&leaf);
                    }
                };
                for back in 1..=FAN_AXIS {
                    let s = end - back as f32 * FAN_STEP * size / length;
                    if s < 0.05 {
                        break;
                    }
                    sprig(s, 0.0, size * 0.9, &mut r);
                }
                for pair in 0..(places - 1).min(FAN_PAIRS) {
                    for turn in [-1.0f32, 1.0] {
                        let back = (pair as f32 + 0.3 + 0.4 * r.f32()) * FAN_PAIR_STEP * size;
                        let fork = r.range(FAN_FORK.0, FAN_FORK.1).to_radians() * turn;
                        let small = size * r.range(FAN_SIDE.0, FAN_SIDE.1);
                        sprig((end - back / length).max(0.0), fork, small, &mut r);
                    }
                }
            }
        }
        if weep > 0.0 && shoots && years > 1 {
            // The trunk of a larch's top bears rosettes on its wood of earlier years,
            // and weak shoots between its rings: the top is a bushy spire.
            let next = rings.get(w as usize + 1).map_or(1.0, |ring| ring.0);
            let mut r = rng.fork();
            let kept = out.keeps_twig(false);
            out.mute(!kept || clustered(out));
            let (low, high) = (trunk_at(t).0, trunk_at(next).0);
            let a = r.f32() * TAU;
            shoot(
                out,
                &needles,
                (low, 0.0),
                (high, 0.0),
                Vec3::new(a.cos(), 0.0, a.sin()),
                p.sprig_size,
                aspect,
                r.f32(),
                low,
                &LIMP_WHIP,
                false,
                apart,
            );
            for b in 0..LIMP_BETWEEN.0 {
                let at = t + (next - t) * (b as f32 + 0.2 + 0.6 * r.f32()) / LIMP_BETWEEN.0 as f32;
                let (foot, trunk_r) = trunk_at(at);
                let a = spin + (b as f32 + 0.5 + r.signed() * 0.3) / LIMP_BETWEEN.0 as f32 * TAU;
                let outward = Vec3::new(a.cos(), 0.0, a.sin());
                let angle = -droop * r.range(0.8, 1.2)
                    + LIMP_SPREAD.to_radians() * r.signed()
                    + (p.lift * tn.powf(1.5)).to_radians()
                    + rise;
                let dir = (outward * angle.cos() + Vec3::Y * angle.sin()).normalize();
                let reach = reach * r.range(LIMP_BETWEEN.1, LIMP_BETWEEN.2);
                let level = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                let swing = 0.55 * (reach / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);
                whip(
                    out,
                    "needles",
                    &needles,
                    (foot + seat(outward, trunk_r), 0.0),
                    dir,
                    level.cross(dir).normalize_or(Vec3::Y),
                    reach,
                    p.sprig_size,
                    aspect,
                    swing,
                    r.f32(),
                    foot,
                    true,
                );
            }
        }
        if ring {
            out.end_cluster();
        }
    }

    out.mute(false);

    // The leader: a few sprigs standing on the very top. It is a cluster of its own on
    // the top of the trunk, so that the far levels draw it as they draw the branches:
    // left as it is, it is a dark spike standing out of the cards or voxels.
    let cluster = clustered(out);
    let carded = cluster && out.begin_cluster(&trunk[segments as usize - 1..], 0.0, crown);
    out.mute(carded);
    let (top, _) = trunk_at(1.0);
    let mut first = Vec3::X;
    // A fir's leader is last year's shoot, needled all round, from the top ring up.
    let sprigs = if yearly {
        let (foot, _) = trunk_at(rings.last().map_or(1.0, |ring| ring.0));
        let a = rng.f32() * TAU;
        shoot(
            out,
            &needles,
            (foot, 0.0),
            (top, 0.0),
            Vec3::new(a.cos(), 0.0, a.sin()),
            if weep > 0.0 {
                p.sprig_size
            } else {
                p.sprig_size * (0.6 + fan * FAN_TOP) * FAN_LIFE
            },
            aspect,
            rng.f32(),
            foot,
            strip,
            true,
            apart,
        );
        0
    } else {
        4
    };
    for k in 0..sprigs {
        let a = k as f32 / 4.0 * TAU + rng.f32();
        let out_of = Vec3::new(a.cos(), 0.0, a.sin());
        let dir = (Vec3::Y + out_of * 0.35).normalize();
        let size = p.sprig_size * 0.7;
        // A fir's sprig is a shoot with its side shoots: two of them stood upright
        // and crossed are the leader and the rings of its last years. The others
        // lie out from under it as the youngest ring.
        let (dir, normal) = match (fan > 0.0, k) {
            (false, _) => (dir, out_of),
            (true, 0) => {
                first = out_of;
                (Vec3::Y, out_of)
            }
            (true, 1) => (Vec3::Y, first.cross(Vec3::Y)),
            (true, _) => ((out_of + Vec3::Y * 0.7).normalize(), Vec3::Y),
        };
        out.part("needles", needles).leaf(&Leaf {
            base: top - Vec3::Y * size * 0.5,
            dir,
            normal,
            length: size,
            width: size * aspect,
            segments: 1,
            wind: Wind::new(0.0, 0.5, rng.f32()),
            ..Leaf::default()
        });
    }
    out.mute(false);
    if cluster {
        out.end_cluster();
    }
    // Dead stubs are a pixel or two where the branches are cards or voxels.
    out.mute(clustered(out));
    stubs(p, detail, &mut ragged, &trunk_at, out, bark);
    out.mute(false);
    if p.festive.on() {
        festive::garland(out, &p.festive, seed, &hangs);
        festive::star(out, &p.festive, seed, top);
    }
    let tilts = known.map_or(tilts, |known| known.tilts.clone());
    let grown = Sketch {
        room: room.into_inner(),
        tilts,
        plates: lays_plates.then_some(plates),
    };
    (wind(p), grown)
}

/// A fir's young shoot from `from` to `to` (where, and how far each sways), needled
/// all round: two crossed cards, one lying across `up` and one standing in it. They
/// show the one year of shoot on a sprig's card that is `card` metres long, piece
/// by piece (see `FAN_SHOOT_STRETCH`), and are as wide as that shoot is on the card.
/// The last piece ends in the bud, past `to`.
#[allow(clippy::too_many_arguments)]
fn shoot(
    out: &mut Builder,
    material: &dyn Fn() -> MaterialSpec,
    from: (Vec3, f32),
    to: (Vec3, f32),
    up: Vec3,
    card: f32,
    aspect: f32,
    phase: f32,
    centre: Vec3,
    strip: &Strip,
    ends: bool,
    chained: bool,
) {
    let length = (to.0 - from.0).length();
    if length < 1e-4 {
        return;
    }
    let dir = (to.0 - from.0) / length;
    let [foot, cut, bud, end] = strip.v;
    let piece = (foot - cut) * card * strip.stretch;
    let (last, pieces) = if ends {
        let last = (foot - bud) * card * strip.stretch;
        (last, ((length - last) / piece).round().max(0.0) as u32)
    } else {
        // A shoot that another follows is all pieces.
        (0.0, (length / piece).round().max(1.0) as u32 - 1)
    };
    // The pieces fill the shoot exactly: all are drawn a little longer or shorter.
    let fit = if ends {
        length / (pieces as f32 * piece + last)
    } else {
        length / ((pieces + 1) as f32 * piece)
    };
    let side = dir.cross(up).normalize_or(Vec3::X);
    // A shoot has no wood: each piece hangs on the one before it. Where `chained`, a
    // level of detail that keeps no card of a piece keeps none of the pieces after it:
    // one would hang in the air. Elsewhere a level keeps what it always kept.
    let mut held = true;
    for k in 0..=pieces {
        let closes = ends && k == pieces;
        let at = k as f32 * piece * fit;
        let (long, tip) = if closes {
            ((foot - end) * card * strip.stretch * fit, end)
        } else {
            (piece * fit, cut)
        };
        let sway = |x: f32| from.1 + (to.1 - from.1) * x / length;
        let mut kept = false;
        for normal in [up, side] {
            if !held {
                out.part("needles", material).pass_leaf();
                continue;
            }
            let built = out.part("needles", material).leaf(&Leaf {
                base: from.0 + dir * at,
                dir,
                normal,
                length: long,
                width: 2.0 * strip.u * aspect * card,
                bend: 0.0,
                fold: 0.0,
                segments: 1,
                // Only the last piece flutters: the others meet edge to edge.
                wind: Wind::new(sway(at), if closes { 0.5 } else { 0.0 }, phase),
                sway_gain: sway(at + long) - sway(at),
                u_range: (strip.centre - strip.u, strip.centre + strip.u),
                v_range: (foot, tip),
                puff: Some((centre, 0.4)),
                ..Leaf::default()
            });
            kept |= built.is_some();
        }
        held &= kept || !chained;
    }
}

/// A larch's whip of `length` from `from` (where, and how far it sways) along `dir`:
/// the end of its card's straight branchlet, as much of it as is that long, on a
/// card that lies across `up`; `crossed` adds one that stands in it. Its tip sways
/// `gain` more than its foot.
#[allow(clippy::too_many_arguments)]
fn whip(
    out: &mut Builder,
    part: &'static str,
    material: &dyn Fn() -> MaterialSpec,
    from: (Vec3, f32),
    dir: Vec3,
    up: Vec3,
    length: f32,
    card: f32,
    aspect: f32,
    gain: f32,
    phase: f32,
    centre: Vec3,
    crossed: bool,
) {
    let [foot, _, _, end] = LIMP_WHIP.v;
    let shown = (length / card).min(foot - end);
    let side = dir.cross(up).normalize_or(Vec3::X);
    let lying = side.cross(dir).normalize_or(Vec3::Y);
    for normal in [lying, side].into_iter().take(if crossed { 2 } else { 1 }) {
        out.part(part, material).leaf(&Leaf {
            base: from.0,
            dir,
            normal,
            length: shown * card,
            width: 2.0 * LIMP_WHIP.u * aspect * card,
            bend: 0.0,
            fold: 0.0,
            segments: 1,
            wind: Wind::new(from.1, 0.5, phase),
            sway_gain: gain,
            u_range: (
                LIMP_WHIP.centre - LIMP_WHIP.u,
                LIMP_WHIP.centre + LIMP_WHIP.u,
            ),
            v_range: (end + shown, end),
            puff: Some((centre, 0.4)),
            ..Leaf::default()
        });
    }
}

fn wind(p: &ConiferParams) -> WindResponse {
    let give = p.wood.wind_scale();
    WindResponse {
        bend: 0.03 * give,
        sway: 0.03 * give,
        flutter: 0.008,
        rate: 1.0,
        limbs: false,
    }
}

/// How thick a branch of `length` carrying `foliage` kilograms has to be, and what it
/// then weighs. `level_part` is how much of it reaches out sideways. It is at least as
/// thick as its load needs, and never thicker than `thickest`.
fn strong(
    p: &ConiferParams,
    length: f32,
    foliage: f32,
    level_part: f32,
    thinnest: f32,
    thickest: f32,
) -> (f32, f32) {
    let load = |radius: f32| {
        // Its cross-section shrinks evenly towards the tip, to half on average.
        let wood = std::f32::consts::PI * length * radius * radius * 0.5;
        foliage + wood * p.wood.density
    };
    let mut radius = thinnest;
    for _ in 0..3 {
        let moment = GRAVITY * load(radius) * 0.5 * length * level_part;
        radius = p.wood.radius_for(moment).clamp(thinnest, thickest);
    }
    (radius, load(radius))
}

/// Whether the branches off the trunk are drawn as cards or voxels at this level (or
/// noted for them): a conifer's only order of branches is its cluster.
fn clustered(out: &Builder) -> bool {
    out.cluster_level(2) == Some(1)
}

/// Whether each ring of branches is one cluster at this level (or noted as one): two
/// orders of cards, as a tree draws bigger branches as cards further away. Its cards
/// are fixed to the trunk, so nothing of its branches is drawn.
fn ringed(out: &Builder) -> bool {
    clustered(out) && out.ring_level()
}

/// The wind phase of a ring's cards: the rings sway out of step.
fn ring_phase(ring: u32) -> f32 {
    (ring as f32 * 0.618_034).fract()
}

/// What a far level keeps of a branch's wood under its cards: a stick from its foot
/// through the joints its cards are fixed to, which holds every card to the trunk. The
/// cards show the rest; with no cards (voxels) there is no stick.
fn coarse(path: &[TubePoint], anchors: &[Vec3]) -> Vec<TubePoint> {
    path.iter()
        .enumerate()
        .filter(|&(i, joint)| {
            i == 0
                || anchors
                    .iter()
                    .any(|a| a.distance_squared(joint.pos) < 1e-10)
        })
        .map(|(_, joint)| *joint)
        .collect()
}

/// The trunk as this level draws it. Where voxels draw the branches it stops a cell
/// and a half below the top, inside the voxels of the leader: drawn to the top it
/// stands out of them as a spike, and its thin top costs as much as the rest.
fn shown_trunk(
    out: &Builder,
    trunk: &[TubePoint],
    rough: &[f32],
    height: f32,
) -> (Vec<TubePoint>, Vec<f32>) {
    if !voxelled(out) {
        return (trunk.to_vec(), rough.to_vec());
    }
    let stop = height * (1.0 - 1.5 / voxels::CELLS);
    let (mut path, mut bumps) = (Vec::new(), Vec::new());
    for (i, pair) in trunk.windows(2).enumerate() {
        path.push(pair[0]);
        bumps.push(rough[i]);
        if pair[1].pos.y >= stop {
            let k = ((stop - pair[0].pos.y) / (pair[1].pos.y - pair[0].pos.y).max(1e-6))
                .clamp(0.0, 1.0);
            path.push(TubePoint {
                pos: pair[0].pos.lerp(pair[1].pos, k),
                radius: pair[0].radius + (pair[1].radius - pair[0].radius) * k,
                sway: pair[0].sway + (pair[1].sway - pair[0].sway) * k,
                limb: pair[0].limb,
            });
            bumps.push(rough[i] + (rough[i + 1] - rough[i]) * k);
            return (path, bumps);
        }
    }
    (trunk.to_vec(), rough.to_vec())
}

/// Whether voxels draw the branches off the trunk at this level. Voxels are made from
/// every branch of the full plant, so none may be thinned out: its voxels would float.
fn voxelled(out: &Builder) -> bool {
    clustered(out) && out.voxel_level()
}

/// The middle of the crown, which cards face away from.
fn crown_centre(p: &ConiferParams) -> Vec3 {
    Vec3::Y * p.height * (p.crown_start + 1.0) * 0.5
}

/// Dead branch stubs on the bare trunk below the crown, short and bare, pointing out
/// and a little down. The trunk does not sway, so neither do they.
fn stubs(
    p: &ConiferParams,
    detail: f32,
    r: &mut Rng,
    trunk_at: &dyn Fn(f32) -> (Vec3, f32),
    out: &mut Builder,
    bark: impl Fn() -> MaterialSpec + Copy,
) {
    let bark_v = 1.0 / (TAU * p.trunk_radius).max(0.05);
    for _ in 0..p.stubs {
        let t = r.range(0.12, 1.0) * p.crown_start.max(0.05);
        let a = r.f32() * TAU;
        let outward = Vec3::new(a.cos(), 0.0, a.sin());
        let (origin, trunk_r) = trunk_at(t);
        let length = trunk_r + p.height * r.range(0.012, 0.04);
        let dir = (outward - Vec3::Y * r.range(0.0, 0.35) + r.unit_vec3() * 0.1).normalize();
        let radius = (trunk_r * r.range(0.1, 0.2)).max(0.006);
        let path: Vec<TubePoint> = (0..=2)
            .map(|i| {
                let s = i as f32 / 2.0;
                TubePoint {
                    pos: origin + dir * length * s,
                    radius: radius * (1.0 - 0.6 * s),
                    sway: 0.0,
                    limb: Limb::ZERO,
                }
            })
            .collect();
        out.part("bark", bark).tube(
            &path,
            detailed(4.0, detail, 3),
            Vec2::new(1.0, bark_v),
            0.0,
            r.f32(),
        );
    }
}

/// An old pine: a long, slightly crooked bare trunk and a crown of few limbs. The limbs
/// leave in loose rings, many of them lost, rise and then spread, and fork into shoots
/// that turn up at their ends. Needles grow only on the outer parts, in tufts at the
/// shoot ends, so the crown is clumped, with sky between the clumps.
fn pine(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let bark = || bark_material(p.bark, p.bark_color, seed);
    let needles = || leaf_material(p.needle_shape, p.needle_color, p.needle_accent, 1);
    let (grey, dry) = old_age(p, seed);
    let aspect = p.needle_shape.aspect();
    let bark_v = 1.0 / (TAU * p.trunk_radius).max(0.05);
    let mut ragged = Rng::new(u64::from(seed) ^ RAGGED_SEED);
    // Single needles: drawn on the full level only, in place of the tufts, from a
    // generator of their own so the levels without them draw what they did.
    let real = p.real_needles && out.is_full();
    let single = || leaf_material(LeafShape::Needle, p.needle_color, p.needle_accent, 1);
    let shoot_part = if p.real_needles { "twigs" } else { "bark" };
    let shoot_bark = || {
        if p.real_needles {
            bark_material(BarkStyle::Scaly, TWIG_COLOR, seed)
        } else {
            bark()
        }
    };
    let mut nr = Rng::new(u64::from(seed) ^ NEEDLE_SEED);
    let brush = Brush {
        length: p.sprig_size * 0.56,
        count: detailed(20.0, detail, 6),
        withered: false,
    };
    // A withered shoot's single needles take the yellowing and dead shades.
    let dry_brush = Brush {
        withered: true,
        ..brush
    };
    // Shoots with single needles get more joints to hang them on, at every level, so
    // the levels stay one plant.
    let joints: usize = if p.real_needles { 9 } else { 3 };
    let last = joints - 1;
    let step_share = 2.0 / last as f32;
    // Twigs that carry single needles are seen up close, and show their thickness.
    let twig_floor = if p.real_needles { 0.006 } else { 0.004 };

    // The limbs: middle ones reach furthest, the top ones least.
    let whorls = p.whorls.max(1);
    let per_whorl = p.branches_per_whorl.max(1);
    let rings: Vec<(f32, f32)> = (0..whorls)
        .map(|w| {
            let tn = (w as f32 + 0.5 * rng.f32()) / whorls as f32;
            let shape =
                (1.0 - tn).powf(p.crown_shape.max(0.05)) * (0.75 + 0.25 * (tn * 3.0).min(1.0));
            (
                p.crown_start + (1.0 - p.crown_start) * tn * 0.95,
                p.height * p.branch_length * shape.max(0.08),
            )
        })
        .collect();
    let taper = Taper::forked(&rings, LEADER_SHARE).unwrap_or(Taper::even(0.0, LEADER_SHARE));
    let twig = Taper::even(0.0, TWIG_TIP_SHARE);

    // The trunk wanders a little, more towards the top.
    let segments = detailed(14.0, detail, 6);
    let lean = rng.unit_vec3() * 0.015;
    let wander: Vec<(f32, f32, f32)> = (0..2)
        .map(|_| {
            (
                rng.range(1.5, 4.0),
                rng.f32() * TAU,
                rng.range(0.006, 0.014),
            )
        })
        .collect();
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let bend = Vec3::new(
                wander[0].2 * (t * wander[0].0 + wander[0].1).sin(),
                0.0,
                wander[1].2 * (t * wander[1].0 + wander[1].1).sin(),
            ) * t;
            TubePoint {
                pos: Vec3::Y * p.height * t + (lean * t * t + bend) * p.height,
                radius: p.trunk_radius * (taper.radius(t) + 0.5 * (-t * 16.0).exp()),
                sway: 0.0,
                limb: Limb::ZERO,
            }
        })
        .collect();
    let rough = add_bark(&p.wood, &mut trunk, p.height);
    let (drawn, drawn_rough) = shown_trunk(out, &trunk, &rough, p.height);
    out.part("bark", bark).tube_sunk(
        &drawn,
        &drawn_rough,
        detailed(9.0, detail, 5),
        Vec2::new(2.0, bark_v),
        0.0,
        0.0,
        p.wood.sink,
    );
    let trunk_at = |t: f32| -> (Vec3, f32) {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        (
            trunk[i].pos.lerp(trunk[i + 1].pos, k),
            trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
        )
    };
    // The trunk where a ring leaves it: what the ring's cards are fixed to.
    let ring_joint = |t: f32| -> TubePoint {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        TubePoint {
            pos: trunk[i].pos.lerp(trunk[i + 1].pos, k),
            radius: trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
            sway: trunk[i].sway + (trunk[i + 1].sway - trunk[i].sway) * k,
            limb: trunk[i].limb,
        }
    };

    let rise = (-p.droop).to_radians();
    let tufts = detailed(6.0, detail, 3);
    let crown = crown_centre(p);
    let mut spin = rng.f32() * TAU;
    for w in 0..whorls {
        let tn = w as f32 / whorls as f32;
        let (t, reach) = rings[w as usize];
        let (origin, trunk_r) = trunk_at(t);
        let pipe = p.trunk_radius * taper.child(w as usize) / (per_whorl as f32).sqrt();
        spin += 2.4 + rng.signed() * 0.5;
        // Further away the whole ring is one cluster, as a spruce's is.
        let ring = ringed(out);
        out.mute(false);
        let ring_carded = ring && out.begin_cluster(&[ring_joint(t)], ring_phase(w), crown);
        for b in 0..per_whorl {
            let mut r = rng.fork();
            // Thinned out at a lower level of detail, unless voxels draw it.
            let kept = out.keeps_twig(false);
            let muted = ring_carded || (!kept && !voxelled(out));
            // Lost limbs, most of them low down: grown unseen to keep the numbers.
            let lost = r.chance(p.gaps * (0.4 + 0.6 * (1.0 - tn)));
            // An old crown's lowest limbs die, shaded by those above: the limb keeps
            // its wood and shoots, grey and bare.
            let dies = p.dead > 0.0
                && !lost
                && fate(seed, DEAD_SEED, w, b) < p.dead.min(1.0) * conifer_dieback(tn);
            out.mute(muted || lost);
            let a = spin + (b as f32 + r.signed() * 0.35) / per_whorl as f32 * TAU;
            let outward = Vec3::new(a.cos(), 0.0, a.sin());
            let length = reach * r.range(0.75, 1.15);
            let phase = r.f32();
            // Low limbs grow out level, high ones rise steeply.
            let angle = rise * (0.3 + 0.7 * tn) * r.range(0.7, 1.2);
            let steps = detailed(7.0, detail, 4);
            let step = length / steps as f32;
            let swing = 0.55 * (length / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);
            let shoots =
                ((length * p.sprig_density * detail.clamp(0.5, 1.5)).round() as u32).max(1);

            let tuft_kg = tufts as f32 * p.sprig_size * p.sprig_size * aspect * NEEDLE_KG_PER_M2;
            let foliage = (2 * shoots + 2) as f32 * tuft_kg;
            let thinnest = pipe.max(0.008);
            let (radius, mass) = strong(
                p,
                length,
                foliage,
                angle.cos().abs(),
                thinnest,
                (trunk_r * 0.6).max(thinnest),
            );

            let mut dir = outward * angle.cos() + Vec3::Y * angle.sin();
            let mut pos = origin + outward * trunk_r * 0.5;
            let mut path = Vec::with_capacity(steps as usize + 1);
            let mut dirs = Vec::with_capacity(steps as usize + 1);
            for i in 0..=steps {
                let s = i as f32 / steps as f32;
                path.push(TubePoint {
                    pos,
                    radius: radius * twig.radius(s * 0.8),
                    sway: swing * s,
                    limb: Limb::ZERO,
                });
                dirs.push(dir);
                // Out, crooked, and up again at the end, as a pine limb reaches for light.
                let lift = if s > 0.6 { 0.5 } else { -0.1 };
                dir = (dir
                    + outward * 0.35 / steps as f32
                    + Vec3::Y * lift / steps as f32
                    + r.unit_vec3() * 0.18)
                    .normalize();
                let moment = GRAVITY
                    * mass
                    * 0.5
                    * length
                    * Vec2::new(dir.x, dir.z).length()
                    * (1.0 - s).powi(3);
                dir = p.wood.sag(dir, moment, radius * twig.radius(s), step);
                let floor = p.sprig_size * 0.3;
                if dir.y < 0.0 && pos.y + dir.y * step < floor {
                    dir.y = ((floor - pos.y) / step).clamp(dir.y, 0.0);
                    dir = dir.normalize_or(outward);
                }
                pos += dir * step;
            }
            // Each limb is a cluster, as a spruce's branch is.
            let cluster = clustered(out) && !ring;
            let carded = cluster && out.begin_cluster(&path, phase, crown);
            let (wood, sides) = if carded {
                (coarse(&path, &out.cluster_anchors()), 3)
            } else {
                (path.clone(), detailed(5.0, detail, 3))
            };
            let (wood_part, wood_material): (_, &dyn Fn() -> MaterialSpec) = if dies {
                ("dead wood", &grey)
            } else {
                ("bark", &bark)
            };
            out.part(wood_part, wood_material).tube(
                &wood,
                sides,
                Vec2::new(1.0, bark_v),
                phase,
                r.f32(),
            );
            // Unseen: thinned out, lost, or drawn by cards or voxels. Bare: that, or
            // dead.
            let unseen = muted || lost || carded;
            let bare = unseen || dies;
            out.mute(unseen);

            // Shoots fork off the outer part of the limb, to alternate sides.
            for k in 0..shoots {
                let s = 0.35 + 0.6 * (k as f32 + r.f32()) / shoots as f32;
                let joint = ((s * steps as f32).round() as usize).clamp(1, steps as usize - 1);
                let base = path[joint];
                let along = dirs[joint];
                let across = along.cross(Vec3::Y).normalize_or(Vec3::X);
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let mut sdir =
                    (along * 0.55 + across * side * 0.75 + Vec3::Y * 0.35 + r.unit_vec3() * 0.25)
                        .normalize();
                let slen = length * r.range(0.16, 0.3) * (1.25 - 0.5 * s);
                let sway_gain = swing * 0.4 * slen / length.max(1e-3);
                let mut spos = base.pos;
                let mut shoot = Vec::with_capacity(joints);
                let mut shoot_dirs = Vec::with_capacity(joints);
                for i in 0..joints {
                    let u = i as f32 / last as f32;
                    shoot.push(TubePoint {
                        pos: spos,
                        radius: (base.radius * 0.6).max(twig_floor) * twig.radius(u),
                        sway: base.sway + sway_gain * u,
                        limb: Limb::ZERO,
                    });
                    shoot_dirs.push(sdir);
                    spos += sdir * slen / last as f32;
                    // Each year's growth sets off a little askew from the last.
                    let kink = if p.real_needles && YEAR_JOINTS.contains(&(i + 1)) {
                        0.3
                    } else {
                        0.0
                    };
                    sdir = (sdir
                        + Vec3::Y * (0.35 * step_share)
                        + r.unit_vec3() * (0.15 * step_share.sqrt() + kink))
                        .normalize();
                }
                // A dead limb's needles were muted after the last shoot; its shoots show.
                out.mute(unseen);
                let (twig_part, twig_material): (_, &dyn Fn() -> MaterialSpec) = if dies {
                    ("dead wood", &grey)
                } else {
                    (shoot_part, &shoot_bark)
                };
                out.part(twig_part, twig_material).tube(
                    &shoot,
                    detailed(3.0, detail, 3),
                    Vec2::new(1.0, bark_v),
                    phase,
                    r.f32(),
                );
                let size = p.sprig_size * r.range(0.8, 1.15);
                let mid = last / 2;
                // Withered shoots, more of them high in an old crown.
                let withers = p.withered > 0.0
                    && fate(seed, WITHERED_SEED, w * 256 + b, k)
                        < p.withered.min(1.0) * dieback(tn);
                let (tufted, tuft_material): (_, &dyn Fn() -> MaterialSpec) = if withers {
                    ("dead needles", &dry)
                } else {
                    ("needles", &needles)
                };
                let shoot_brush = if withers { &dry_brush } else { &brush };
                if real || dies {
                    out.mute(true);
                }
                tuft(
                    out,
                    (tufted, tuft_material),
                    aspect,
                    &shoot[last],
                    shoot_dirs[last],
                    size,
                    tufts,
                    phase,
                    &mut r,
                );
                tuft(
                    out,
                    (tufted, tuft_material),
                    aspect,
                    &shoot[mid],
                    shoot_dirs[mid],
                    size * 0.8,
                    tufts - 1,
                    phase,
                    &mut r,
                );
                if real || dies {
                    out.mute(bare);
                }
                if real && !(muted || lost) {
                    // The last years' growth forks, a candelabra of twigs.
                    for (y, &j) in YEAR_JOINTS.iter().enumerate() {
                        let forks = if y == 0 {
                            u32::from(nr.chance(0.35))
                        } else {
                            2
                        };
                        for f in 0..forks {
                            fork(
                                out,
                                (shoot_part, shoot_bark),
                                single,
                                shoot_brush,
                                &Fork {
                                    at: shoot[j],
                                    heading: shoot_dirs[j],
                                    // Out from the shoot, on either side.
                                    turn: (f as f32 + nr.f32() * 0.5) * PI
                                        + if y == 0 { nr.f32() * TAU } else { 0.0 },
                                    length: slen * (last - j) as f32 / last as f32
                                        * nr.range(0.7, 1.0),
                                    sway_gain: sway_gain / last as f32,
                                    amount: 0.5 * size / p.sprig_size.max(1e-3),
                                    bark_v,
                                    phase,
                                },
                                &mut nr,
                            );
                        }
                    }
                    // A bottle brush over the last two years of the shoot, bare
                    // below, longest in the middle, drawn to a point at the tip.
                    let first = YEAR_JOINTS[0];
                    for j in first..=last {
                        let along = (j - first) as f32 / (last - first) as f32;
                        shoot_brush.whorl(
                            out,
                            single,
                            &shoot[j],
                            shoot_dirs[j],
                            along,
                            size / p.sprig_size.max(1e-3),
                            phase,
                            &mut nr,
                        );
                    }
                }
                if p.cones && r.chance(p.cone_density) {
                    let size = p.cone_size * r.range(0.8, 1.15);
                    let axis = (Vec3::Y + r.unit_vec3() * 0.3).normalize();
                    cone(
                        out,
                        p,
                        shoot[mid].pos,
                        axis,
                        size,
                        detail,
                        Wind::new(shoot[mid].sway, 0.0, phase),
                    );
                }
            }
            // The limb's own end carries the largest tufts, and the joint before it one more.
            let end = steps as usize;
            let size = p.sprig_size * r.range(0.95, 1.25);
            let withers = p.withered > 0.0
                && fate(seed, WITHERED_SEED, w * 256 + b, shoots)
                    < p.withered.min(1.0) * dieback(tn);
            let (tufted, tuft_material): (_, &dyn Fn() -> MaterialSpec) = if withers {
                ("dead needles", &dry)
            } else {
                ("needles", &needles)
            };
            let end_brush = if withers { &dry_brush } else { &brush };
            if real || dies {
                out.mute(true);
            }
            tuft(
                out,
                (tufted, tuft_material),
                aspect,
                &path[end],
                dirs[end],
                size,
                tufts + 1,
                phase,
                &mut r,
            );
            tuft(
                out,
                (tufted, tuft_material),
                aspect,
                &path[end - 1],
                dirs[end - 1],
                size * 0.85,
                tufts,
                phase,
                &mut r,
            );
            if real || dies {
                out.mute(bare);
            }
            if real && !(muted || lost) {
                for (j, along) in [(end - 1, 0.6), (end, 1.0)] {
                    end_brush.whorl(
                        out,
                        single,
                        &path[j],
                        dirs[j],
                        along,
                        1.6 * size / p.sprig_size.max(1e-3),
                        phase,
                        &mut nr,
                    );
                }
            }
            if cluster {
                out.end_cluster();
            }
        }
        if ring {
            out.end_cluster();
        }
    }
    out.mute(false);

    // The leader ends in a clump of its own, a cluster on the top of the trunk as the
    // spruce's leader is.
    let top = trunk[segments as usize];
    let size = p.sprig_size * 1.1;
    let phase = rng.f32();
    let cluster = clustered(out);
    let carded = cluster && out.begin_cluster(&trunk[segments as usize - 1..], 0.0, crown);
    out.mute(real || carded);
    tuft(
        out,
        ("needles", needles),
        aspect,
        &top,
        Vec3::Y,
        size,
        tufts + 1,
        phase,
        rng,
    );
    out.mute(carded);
    if real {
        brush.whorl(out, single, &top, Vec3::Y, 1.0, 2.5, phase, &mut nr);
    }
    out.mute(false);
    if cluster {
        out.end_cluster();
    }

    // Dead stubs are a pixel or two where the branches are cards or voxels.
    out.mute(clustered(out));
    stubs(p, detail, &mut ragged, &trunk_at, out, bark);
    out.mute(false);
    wind(p)
}

/// A juniper's limb (`ConiferHabit::Ascending`) turns up along its length: it ends
/// this many degrees off upright, whatever angle it left the stem at.
const ASCEND_END: f32 = 12.0;
/// No limb's wood reaches higher than this share of the way from its foot to the top
/// of the plant, and no sprig than this share of the way from its own foot: the
/// crown narrows to its leader, which stands clear of the shoots beside it.
const ASCEND_UNDER: (f32, f32) = (0.5, 0.6);
/// The stem is this thick where the leader's sprig stands on it, in metres across:
/// the wood of a shoot three or four years old.
const ASCEND_TIP: f32 = 0.004;
/// The lowest limbs leave the stem at this share of the angle above level that the
/// others leave at, and are this share of their length; from this far up the crown
/// all are alike.
const ASCEND_SKIRT: (f32, f32, f32) = (0.15, 0.5, 0.2);
/// A stem of its own: the angle above level it leaves the main stem at, the share of
/// its length after which it is upright, and the share of the plant's height it
/// reaches, the shortest and the tallest.
const ASCEND_STEM: (f32, f32, (f32, f32)) = (58.0, 0.3, (0.5, 0.84));
/// The first sprig of a limb stands this share of the way along it, less on a limb
/// shorter than this many sprig lengths: nearer the stem a limb is bare, in the
/// shade of the column.
const ASCEND_BARE: (f32, f32) = (0.35, 3.0);
/// A twig leaves its limb within this many degrees of the side that faces out of the
/// column, and this many degrees off the limb's heading, the least and the most.
const ASCEND_OUT: f32 = 110.0;
const ASCEND_FORK: (f32, f32) = (22.0, 42.0);
/// A twig's wood in sprig lengths, the shortest and the longest; this share of the
/// sprigs have none and stand on the limb itself, short side branches that fill
/// the column behind the others. No twig heads lower than this many degrees above
/// level, and the sprig that ends it tilts up to this many radians about its own
/// length from facing out of the column.
const ASCEND_TWIG: (f32, f32) = (0.3, 0.7);
const ASCEND_SESSILE: f32 = 0.9;
const ASCEND_UPTURN: f32 = 35.0;
const ASCEND_ROLL: f32 = 0.9;
/// No sprig is longer than this share of the plant's height.
const ASCEND_SMALL: f32 = 0.5;
/// Within this share of the plant's height of its top the limbs and the twigs stand
/// steeper, up to this many degrees above level at the top itself: the shoots round
/// the leader stand beside it, and the crown ends in a point.
const ASCEND_APEX: (f32, f32) = (0.25, 74.0);
/// How far a sprig's shading follows the round of the column, 0 to 1: the sprigs of
/// a juniper are one mass, lit as a column and not card by card.
const ASCEND_PUFF: f32 = 0.8;
/// A twig is this thick at its foot at most, in metres. Its wood runs this share of
/// the sprig's length into the sprig, whose leading shoot carries on from it.
const ASCEND_WOOD: (f32, f32) = (0.005, 0.2);
/// Short side branches line the stem between the limbs, each a sprig that stands on
/// the stem itself: this many to the metre of stem, this many degrees above level,
/// and this size against a limb's sprigs, the smallest and the largest. They hide
/// the stem, as the twigs and dead needles inside a juniper do.
const ASCEND_LINING: (f32, f32, (f32, f32)) = (40.0, 62.0, (0.65, 0.95));
/// Berries on a twig that bears any, the fewest and the most. A juniper's berry
/// takes two or three years to ripen, so a twig has green ones beside the blue:
/// this share of them.
const ASCEND_BERRIES: (u32, u32) = (2, 4);
const ASCEND_UNRIPE: f32 = 0.45;
/// An unripe juniper berry.
const BERRY_GREEN: [f32; 3] = [0.42, 0.56, 0.36];

/// A common juniper: a column of foliage on one stem or a few, branched from the
/// ground. Its limbs leave the stem singly all the way up, rise steeply and turn
/// upright, so they stand beside the stem and beside each other. A limb bears
/// sprigs along its length on the sides that face out of the column, and ends in
/// one. A sprig is the end of a branch with its own twigs, set on the wood as one:
/// most stand on the limb itself, a few on a twig, and those bear the berries.
/// Short sprigs line the stem between the limbs. The lowest limbs spread, the
/// column's skirt; near the top limbs and sprigs stand steeper and are shorter, so
/// the crown ends in a point under the leader. The lowest limbs may be stems of
/// their own (`ConiferParams::stems`): they reach most of the way up and end in a
/// spire beside the leader's.
fn ascending(
    p: &ConiferParams,
    detail: f32,
    seed: u32,
    rng: &mut Rng,
    out: &mut Builder,
) -> WindResponse {
    let youth = skin_youth(p, p.trunk_radius);
    let bark = || skin_material(p.bark, p.bark_color, seed, youth);
    let skin = || skin_material(p.bark, p.bark_color, seed, 1.0);
    let needles = || leaf_material(p.needle_shape, p.needle_color, p.needle_accent, 1);
    let (grey, dry) = old_age(p, seed);
    let aspect = p.needle_shape.aspect();
    let card_kg = aspect * NEEDLE_KG_PER_M2 * p.needle_shape.weight();
    let bark_v = 1.0 / (TAU * p.trunk_radius).max(0.05);
    let mut ragged = Rng::new(u64::from(seed) ^ RAGGED_SEED);
    let sprig = p.sprig_size;
    // A sprig is the end of a branch, the card whole. A plant too small to carry one
    // that long carries the card's tip: the last years of the shoot at the size they
    // are, and not the whole of it drawn small. How long a sprig of a size is, and
    // how much of the card it shows.
    // The same near the top of the plant: the shoots beside the leader are short.
    let cap = p.height * ASCEND_SMALL;
    let shown = |size: f32, foot: f32| {
        let room = (p.height - foot) * ASCEND_UNDER.1;
        let long = size.min(cap).min(room.max(1e-3));
        (long, (long / size.max(1e-4), 0.0))
    };
    // The stem ends where the leader's sprig begins: the plant is as tall as asked.
    let (leader, leader_shown) = {
        let long = sprig.min(cap);
        (long, (long / sprig.max(1e-4), 0.0))
    };
    let tall = p.height - leader * (1.0 - ASCEND_WOOD.1);

    // Where the limbs leave the stem and how far each reaches. A ring is a stretch
    // of the stem: its limbs leave one by one along it.
    let whorls = p.whorls.max(1);
    let per_whorl = p.branches_per_whorl.max(1);
    let span = (1.0 - p.crown_start) * 0.95 / whorls as f32;
    let rings: Vec<(f32, f32)> = (0..whorls)
        .map(|w| {
            let tn = w as f32 / whorls as f32;
            (
                p.crown_start + span * (w as f32 + 0.5),
                p.height * p.branch_length * (1.0 - tn).powf(p.crown_shape.max(0.05)).max(0.08),
            )
        })
        .collect();
    let taper = Taper::forked(&rings, LEADER_SHARE).unwrap_or(Taper::even(0.0, LEADER_SHARE));
    let twig = Taper::even(0.0, TWIG_TIP_SHARE);

    // The stem wanders a little.
    let segments = detailed(12.0, detail, 6);
    let lean = rng.unit_vec3() * 0.015;
    let wander: Vec<(f32, f32, f32)> = (0..2)
        .map(|_| (rng.range(1.5, 4.0), rng.f32() * TAU, rng.range(0.004, 0.01)))
        .collect();
    let mut trunk: Vec<TubePoint> = (0..=segments)
        .map(|i| {
            let t = i as f32 / segments as f32;
            let bend = Vec3::new(
                wander[0].2 * (t * wander[0].0 + wander[0].1).sin(),
                0.0,
                wander[1].2 * (t * wander[1].0 + wander[1].1).sin(),
            ) * t;
            // The last stretch of the stem is the leader's own shoot, a few years old.
            let radius = p.trunk_radius * (taper.radius(t) + 0.5 * (-t * 16.0).exp());
            let young = (tall * (1.0 - t) / (2.0 * sprig).max(1e-3)).min(1.0);
            TubePoint {
                pos: Vec3::Y * tall * t + (lean * t * t + bend) * tall,
                radius: radius.min(0.5 * ASCEND_TIP + (radius - 0.5 * ASCEND_TIP).max(0.0) * young),
                sway: 0.0,
                limb: Limb::ZERO,
            }
        })
        .collect();
    let rough = add_bark(&p.wood, &mut trunk, p.height);
    let (drawn, drawn_rough) = shown_trunk(out, &trunk, &rough, tall);
    out.part("bark", bark).tube_sunk(
        &drawn,
        &drawn_rough,
        detailed(8.0, detail, 5),
        Vec2::new(2.0, bark_v),
        0.0,
        0.0,
        p.wood.sink,
    );
    let ring_joint = |t: f32| -> TubePoint {
        let f = t.clamp(0.0, 1.0) * segments as f32;
        let i = (f as usize).min(segments as usize - 1);
        let k = f - i as f32;
        TubePoint {
            pos: trunk[i].pos.lerp(trunk[i + 1].pos, k),
            radius: trunk[i].radius + (trunk[i + 1].radius - trunk[i].radius) * k,
            sway: trunk[i].sway + (trunk[i + 1].sway - trunk[i].sway) * k,
            limb: trunk[i].limb,
        }
    };
    let trunk_at = |t: f32| -> (Vec3, f32) {
        let joint = ring_joint(t);
        (joint.pos, joint.radius)
    };
    // The stem's axis at a height: what the sprigs face away from. The way out of the
    // column from a point, level.
    let axis_at = |y: f32| trunk_at(y / tall.max(1e-3)).0;
    let out_of = |at: Vec3, or: Vec3| {
        let away = at - axis_at(at.y);
        Vec3::new(away.x, 0.0, away.z).normalize_or(or)
    };

    let rise = (-p.droop).to_radians().clamp(0.0, 1.45);
    // An angle above level, steeper near the top of the plant.
    let steepened = |angle: f32, y: f32| {
        let apex = (1.0 - (p.height - y) / (ASCEND_APEX.0 * p.height).max(1e-3)).clamp(0.0, 1.0);
        angle + (ASCEND_APEX.1.to_radians() - angle).max(0.0) * apex
    };
    let crown = crown_centre(p);
    let own_stems = p.stems.min(whorls * per_whorl);
    let berry = |ripe: bool| {
        let color = if ripe { p.cone_color } else { BERRY_GREEN };
        MaterialSpec {
            texture: TextureSpec::Fruit {
                color,
                // A ripe berry's waxy bloom, pale blue over its dark skin.
                blush: mix3(color, BERRY_BLOOM, if ripe { 0.55 } else { 0.25 }),
            },
            roughness: 0.55,
            thin: false,
            glow: Glow::default(),
            look: Look::default(),
        }
    };
    let mut spin = rng.f32() * TAU;
    for w in 0..whorls {
        let tn = w as f32 / whorls as f32;
        let (t_ring, reach) = rings[w as usize];
        let pipe = p.trunk_radius * taper.child(w as usize) / (per_whorl as f32).sqrt();
        // Further away the limbs of a ring are one cluster, as a spruce's ring is.
        let ring = ringed(out);
        out.mute(false);
        let ring_carded = ring && out.begin_cluster(&[ring_joint(t_ring)], ring_phase(w), crown);
        for b in 0..per_whorl {
            let mut r = rng.fork();
            // Thinned out at a lower level of detail, unless voxels draw it.
            let kept = out.keeps_twig(false);
            let muted = ring_carded || (!kept && !voxelled(out));
            let own = w * per_whorl + b < own_stems;
            // Lost limbs: grown unseen to keep the numbers. A juniper stands in the
            // open, its lowest limbs in the light: an old one loses a limb here and
            // there all the way up its column, and its skirt the least. It browns
            // the same way, a limb at a time.
            let spared = 0.3 + 0.7 * (tn / ASCEND_SKIRT.2).min(1.0);
            let lost = !own && r.chance(p.gaps * spared);
            let dies = p.dead > 0.0
                && !lost
                && !own
                && fate(seed, DEAD_SEED, w, b) < p.dead.min(1.0) * spared;
            let withers =
                p.withered > 0.0 && fate(seed, WITHERED_SEED, w, b) < p.withered.min(1.0) * spared;
            out.mute(muted || lost);
            // They leave singly, each round the stem from the last by the golden angle.
            spin += 2.4 + r.signed() * 0.45;
            let t = t_ring + span * ((b as f32 + r.range(0.2, 0.8)) / per_whorl as f32 - 0.5);
            let (origin, trunk_r) = trunk_at(t);
            let outward = Vec3::new(spin.cos(), 0.0, spin.sin());
            let phase = r.f32();
            // A limb leaves at the angle asked for and turns upright along its
            // length; a stem of its own is upright before long, and far taller.
            let skirt = if own {
                1.0
            } else {
                (tn / ASCEND_SKIRT.2).min(1.0)
            };
            let (length, start, upright, last) = if own {
                let share = r.range(ASCEND_STEM.2.0, ASCEND_STEM.2.1);
                (
                    (p.height * share - origin.y).max(reach),
                    ASCEND_STEM.0.to_radians().max(rise),
                    ASCEND_STEM.1,
                    (90.0 - 0.3 * ASCEND_END).to_radians(),
                )
            } else {
                let room = (p.height - origin.y) * ASCEND_UNDER.0;
                (
                    // The lowest limbs leave nearer level, the column's skirt, and are
                    // shorter by as much as that takes them out of it.
                    (reach
                        * (ASCEND_SKIRT.1 + (1.0 - ASCEND_SKIRT.1) * skirt)
                        * r.range(0.8, 1.15))
                    .max(sprig * 0.25)
                    .min(room),
                    steepened(
                        rise * (ASCEND_SKIRT.0 + (1.0 - ASCEND_SKIRT.0) * skirt)
                            * r.range(0.85, 1.15),
                        origin.y,
                    ),
                    1.0,
                    (90.0 - ASCEND_END).to_radians(),
                )
            };
            let last = last.max(start);
            // A joint to every sprig length and a half of a limb: the short ones up
            // the plant are a stick or two.
            let steps = if own {
                detailed(10.0, detail, 6)
            } else {
                detailed(
                    (length / (1.5 * sprig).max(1e-3)).clamp(2.0, 4.0),
                    detail,
                    2,
                )
            };
            let step = length / steps as f32;
            let swing = 0.55 * (length / (p.height * FULL_SWAY_LENGTH).max(1e-3)).min(1.0);
            // The skirt is in the light, and so is a stem of its own: they bear sprigs
            // from near the foot.
            let lit = if own { 0.0 } else { skirt };
            let shaded = ASCEND_BARE.0
                * (length / (ASCEND_BARE.1 * sprig).max(1e-3)).min(1.0)
                * (0.3 + 0.7 * lit);
            let twigs = ((length * (1.0 - shaded) * p.sprig_density * detail.clamp(0.5, 1.5))
                .round() as u32)
                .max(1);
            let foliage = (twigs + 1) as f32 * sprig * sprig * card_kg;
            let (thinnest, thickest) = if own {
                (trunk_r * 0.45, trunk_r * 0.8)
            } else {
                let thinnest = pipe.max(0.004);
                (thinnest, (trunk_r * 0.6).max(thinnest))
            };
            let (radius, mass) = strong(p, length, foliage, 0.5, thinnest, thickest);

            let mut pos = origin + outward * trunk_r * 0.5;
            let mut path = Vec::with_capacity(steps as usize + 1);
            for i in 0..=steps {
                let s = i as f32 / steps as f32;
                path.push(TubePoint {
                    pos,
                    radius: radius * twig.radius(s * 0.8),
                    sway: swing * s,
                    limb: Limb::ZERO,
                });
                // It turns up early, to stand beside the stem. A limb of the skirt
                // runs out over the ground first and turns up late.
                let k = ((s + 0.5 / steps as f32) / upright).min(1.0);
                let turned = k * (2.0 - k) * skirt + k * k * (1.0 - skirt);
                let angle = start + (last - start) * turned;
                let dir = (outward * angle.cos() + Vec3::Y * angle.sin() + r.unit_vec3() * 0.07)
                    .normalize();
                let moment = GRAVITY
                    * mass
                    * 0.5
                    * length
                    * Vec2::new(dir.x, dir.z).length()
                    * (1.0 - s).powi(3);
                pos += p.wood.sag(dir, moment, radius * twig.radius(s), step) * step;
            }
            // Each limb is a cluster, as a spruce's branch is.
            let cluster = clustered(out) && !ring;
            let carded = cluster && out.begin_cluster(&path, phase, crown);
            let (wood, sides) = if carded {
                (coarse(&path, &out.cluster_anchors()), 3)
            } else {
                (
                    path.clone(),
                    detailed(if own { 5.0 } else { 3.0 }, detail, 3),
                )
            };
            // A limb thin enough still wears its young skin, and so does every twig.
            let young = p.young_bark > 0.0;
            let (wood_part, wood_material): (_, &dyn Fn() -> MaterialSpec) = if dies {
                ("dead wood", &grey)
            } else if young && radius < 2.0 * p.young_bark {
                ("young bark", &skin)
            } else {
                ("bark", &bark)
            };
            let (twig_part, twig_material): (_, &dyn Fn() -> MaterialSpec) = if dies {
                ("dead wood", &grey)
            } else if young {
                ("young bark", &skin)
            } else {
                ("bark", &bark)
            };
            out.part(wood_part, wood_material).tube(
                &wood,
                sides,
                Vec2::new(1.0, bark_v),
                phase,
                r.f32(),
            );
            // Unseen: thinned out, lost, or drawn by cards or voxels. Bare: that, or
            // dead.
            let unseen = muted || lost || carded;
            let bare = unseen || dies;
            // The sprigs are smaller up the plant.
            let high = 0.8 + 0.2 * (1.0 - tn);
            // The limb's end sprig is the same however many sprigs stand along it.
            let (end_size, end_flip) = (r.range(1.0, 1.25), r.chance(0.5));
            let mut turn = r.f32();
            for k in 0..twigs {
                let s = shaded + (1.0 - shaded) * (k as f32 + r.range(0.15, 0.85)) / twigs as f32;
                let f = (s * steps as f32).min(steps as f32 - 1e-3);
                let i = f as usize;
                let u = f - i as f32;
                let (a, c) = (path[i], path[i + 1]);
                let at = a.pos.lerp(c.pos, u);
                let at_sway = a.sway + (c.sway - a.sway) * u;
                let at_radius = a.radius + (c.radius - a.radius) * u;
                let along = (c.pos - a.pos).normalize_or(Vec3::Y);
                // The sides of the limb that face out of the column bear its twigs, and
                // on a limb of the skirt the side that faces up.
                let away = out_of(at, outward);
                let lit = away + Vec3::Y * (1.0 - skirt);
                let facing = (lit - along * lit.dot(along)).normalize_or(outward);
                turn = (turn + 0.618_034).fract();
                let around = ((turn * 2.0 - 1.0) * ASCEND_OUT).to_radians();
                let side = facing * around.cos() + along.cross(facing) * around.sin();
                let fork = r.range(ASCEND_FORK.0, ASCEND_FORK.1).to_radians();
                let size = sprig * high * r.range(0.85, 1.15);
                let (long, v_range) = shown(size, at.y);
                let wood_len = long * r.range(ASCEND_TWIG.0, ASCEND_TWIG.1);
                let sessile = r.chance(ASCEND_SESSILE);
                let wood_len = if sessile { 0.0 } else { wood_len };
                let mut heading =
                    (along * fork.cos() + side * fork.sin() + r.unit_vec3() * 0.08).normalize();
                // The twigs of a juniper ascend; those of the skirt spread, down to
                // the ground.
                let least = steepened(ASCEND_UPTURN.to_radians() * skirt, at.y).sin();
                if heading.y < least {
                    let level = Vec3::new(heading.x, 0.0, heading.z).normalize_or(away);
                    heading = level * (1.0 - least * least).sqrt() + Vec3::Y * least;
                }
                // One that would reach into the ground lies along it.
                let run = wood_len + long;
                let floor = 0.03;
                if heading.y < 0.0 && at.y + heading.y * run < floor {
                    heading.y = ((floor - at.y) / run).clamp(heading.y, 0.0);
                    heading = heading.normalize_or(away);
                }
                let tip = at + heading * wood_len;
                let sway = at_sway + swing * 0.3 * wood_len / length.max(1e-3);
                let facing = out_of(tip, away);
                let facing = (facing - heading * facing.dot(heading)).normalize_or(side);
                let roll = r.signed() * ASCEND_ROLL;
                let normal =
                    (facing * roll.cos() + heading.cross(facing) * roll.sin()).normalize_or(facing);
                let flip = r.chance(0.5);
                let (part, material): (_, &dyn Fn() -> MaterialSpec) = if withers {
                    ("dead needles", &dry)
                } else {
                    ("needles", &needles)
                };
                out.mute(unseen || sessile);
                let reach = wood_len + long * ASCEND_WOOD.1;
                let thick = (at_radius * 0.6).clamp(0.002, ASCEND_WOOD.0);
                let [foot, end] =
                    [(0.0, thick, at_sway), (reach, 0.0, sway)].map(|(along, radius, sway)| {
                        TubePoint {
                            pos: at + heading * along,
                            radius,
                            sway,
                            limb: Limb::ZERO,
                        }
                    });
                out.part(twig_part, twig_material).spike(
                    foot,
                    end,
                    3,
                    Vec2::new(1.0, bark_v),
                    phase,
                );
                out.mute(bare);
                out.part(part, material).leaf(&Leaf {
                    base: tip,
                    dir: heading,
                    normal,
                    length: long,
                    width: size * aspect,
                    bend: 0.0,
                    fold: 0.0,
                    segments: 1,
                    wind: Wind::new(sway, 0.5, phase),
                    sway_gain: 0.1,
                    u_range: if flip { (1.0, 0.0) } else { (0.0, 1.0) },
                    v_range,
                    puff: Some((axis_at(tip.y), ASCEND_PUFF)),
                    ..Leaf::default()
                });
                // Berries sit along the twig, among the needles of its last years.
                if p.cones && !sessile && r.chance(p.cone_density) {
                    let count = ASCEND_BERRIES.0 + r.below(ASCEND_BERRIES.1 - ASCEND_BERRIES.0 + 1);
                    for _ in 0..count {
                        let along = reach * r.range(0.3, 0.9);
                        let size = p.cone_size * r.range(0.8, 1.1);
                        let ripe = !r.chance(ASCEND_UNRIPE);
                        let off = r.unit_vec3();
                        let off = (off - heading * off.dot(heading)).normalize_or(facing);
                        let whole = out.keeps_whole();
                        if !whole {
                            continue;
                        }
                        let name = if ripe { "cones" } else { "unripe cones" };
                        // A berry reaches over the twig it sits on. It is 8 mm across:
                        // a diamond is ball enough.
                        out.part(name, || berry(ripe)).diamond(
                            at + heading * along + off * size * 0.3,
                            size * if ripe { 0.5 } else { 0.42 },
                            heading,
                            Wind::new(at_sway + (sway - at_sway) * along / reach, 0.0, phase),
                        );
                    }
                }
            }
            // The limb's own end is a sprig, the largest it carries: its leading
            // shoot.
            let end = path[steps as usize];
            let heading = (end.pos - path[steps as usize - 1].pos).normalize_or(Vec3::Y);
            let size = sprig * high * end_size;
            let (long, v_range) = shown(size, end.pos.y);
            let facing = out_of(end.pos, outward);
            let facing = (facing - heading * facing.dot(heading)).normalize_or(outward);
            let (part, material): (_, &dyn Fn() -> MaterialSpec) = if withers {
                ("dead needles", &dry)
            } else {
                ("needles", &needles)
            };
            let flip = end_flip;
            out.mute(bare);
            for normal in [facing, heading.cross(facing)] {
                out.part(part, material).leaf(&Leaf {
                    base: end.pos - heading * (long * ASCEND_WOOD.1).min(0.8 * step),
                    dir: heading,
                    normal,
                    length: long,
                    width: size * aspect,
                    bend: 0.0,
                    fold: 0.0,
                    segments: 1,
                    wind: Wind::new(end.sway, 0.5, phase),
                    sway_gain: 0.1,
                    u_range: if flip { (1.0, 0.0) } else { (0.0, 1.0) },
                    v_range,
                    puff: Some((axis_at(end.pos.y), ASCEND_PUFF)),
                    ..Leaf::default()
                });
            }
            if cluster {
                out.end_cluster();
            }
        }
        if ring {
            out.end_cluster();
        }
    }
    out.mute(false);

    // The leader ends in a sprig that stands on the top of the stem, and a second
    // across it: a spire from every side. A cluster of its own, as a spruce's is.
    let top = trunk[segments as usize];
    let up = (top.pos - trunk[segments as usize - 1].pos).normalize_or(Vec3::Y);
    let phase = rng.f32();
    let turn = rng.f32() * TAU;
    let cluster = clustered(out);
    let carded = cluster && out.begin_cluster(&trunk[segments as usize - 1..], 0.0, crown);
    out.mute(carded);
    for k in 0..2 {
        let a = turn + k as f32 * PI * 0.5;
        let level = Vec3::new(a.cos(), 0.0, a.sin());
        out.part("needles", needles).leaf(&Leaf {
            base: top.pos - up * leader * ASCEND_WOOD.1,
            dir: up,
            normal: (level - up * level.dot(up)).normalize_or(Vec3::X),
            length: leader,
            width: sprig * aspect,
            bend: 0.0,
            fold: 0.0,
            segments: 1,
            wind: Wind::new(top.sway, 0.5, phase),
            sway_gain: 0.1,
            v_range: leader_shown,
            ..Leaf::default()
        });
    }
    out.mute(false);
    if cluster {
        out.end_cluster();
    }

    // The stem's own sprigs, and dead stubs, are a pixel or two where the branches are
    // cards or voxels.
    out.mute(clustered(out));
    let lining =
        (tall * (1.0 - p.crown_start) * ASCEND_LINING.0 * detail.clamp(0.5, 1.5)).round() as u32;
    let mut spin = rng.f32() * TAU;
    for k in 0..lining {
        // More of them low down, where no limb from below stands in front of the stem.
        let along = ((k as f32 + rng.range(0.2, 0.8)) / lining as f32).powf(1.5);
        let t = p.crown_start + (1.0 - p.crown_start) * 0.95 * along;
        let (at, trunk_r) = trunk_at(t);
        // Half of those at the foot spread, as the skirt's limbs do; the others
        // stand against the stem.
        let low = if k % 2 == 0 {
            1.0
        } else {
            ((t - p.crown_start) / 0.15).clamp(0.0, 1.0)
        };
        let steep = (ASCEND_LINING.1 * (0.1 + 0.9 * low)).to_radians();
        spin += 2.4 + rng.signed() * 0.45;
        let outward = Vec3::new(spin.cos(), 0.0, spin.sin());
        let heading =
            (outward * steep.cos() + Vec3::Y * steep.sin() + rng.unit_vec3() * 0.1).normalize();
        let size =
            sprig * (0.7 + 0.3 * (1.0 - t)) * rng.range(ASCEND_LINING.2.0, ASCEND_LINING.2.1);
        let (long, v_range) = shown(size, at.y);
        let facing = (outward - heading * outward.dot(heading)).normalize_or(outward);
        let roll = rng.signed() * ASCEND_ROLL;
        let normal =
            (facing * roll.cos() + heading.cross(facing) * roll.sin()).normalize_or(facing);
        let phase = rng.f32();
        let flip = rng.chance(0.5);
        out.part("needles", needles).leaf(&Leaf {
            base: at + outward * trunk_r * 0.5,
            dir: heading,
            normal,
            length: long,
            width: size * aspect,
            bend: 0.0,
            fold: 0.0,
            segments: 1,
            wind: Wind::new(0.0, 0.5, phase),
            sway_gain: 0.1,
            u_range: if flip { (1.0, 0.0) } else { (0.0, 1.0) },
            v_range,
            puff: Some((at, ASCEND_PUFF)),
            ..Leaf::default()
        });
    }
    stubs(p, detail, &mut ragged, &trunk_at, out, bark);
    out.mute(false);
    wind(p)
}

/// Single needles round the joints of a shoot.
struct Brush {
    /// The longest needle, in metres.
    length: f32,
    /// Needles round one joint of a shoot.
    count: u32,
    /// The needles of a withered shoot: yellowing and dead, whatever their age.
    withered: bool,
}

impl Brush {
    /// One whorl of needles round the joint `at` of a shoot heading `heading`. `along`
    /// runs from 0 at the first joint that has needles to 1 at the tip, where they
    /// lean in closer; `amount` scales how many there are.
    #[allow(clippy::too_many_arguments)]
    fn whorl(
        &self,
        out: &mut Builder,
        needles: impl Fn() -> MaterialSpec + Copy,
        at: &TubePoint,
        heading: Vec3,
        along: f32,
        amount: f32,
        phase: f32,
        r: &mut Rng,
    ) {
        let axis = heading.normalize_or(Vec3::Y);
        let side = axis.any_orthonormal_vector();
        let other = axis.cross(side);
        let count = ((self.count as f32 * amount).round() as u32).max(1);
        let spin = r.f32() * TAU;
        // Longest a little short of the tip, short ones at the very end.
        let reach = self.length * (0.75 + 0.5 * along - 0.45 * along.powi(6));
        let lean = 0.78 - 0.4 * along.powi(3);
        for i in 0..count {
            // The golden angle, so needles of one joint fill the gaps of the last.
            let a = spin + i as f32 * 2.399_963 + r.signed() * 0.25;
            let radial = side * a.cos() + other * a.sin();
            let tilt = lean * r.range(0.75, 1.2);
            let dir =
                (axis * tilt.cos() + radial * tilt.sin() + Vec3::Y * 0.15 + r.unit_vec3() * 0.08)
                    .normalize();
            let normal = (radial - dir * radial.dot(dir)).normalize_or(Vec3::Y);
            let length = reach * r.range(0.75, 1.1);
            let roll = r.f32();
            let shade = if self.withered {
                if roll < 0.35 { 4 } else { 5 }
            } else {
                needle_shade(along, roll)
            };
            out.part("needles", needles).leaf(&Leaf {
                base: at.pos,
                dir,
                normal,
                length,
                width: length * LeafShape::Needle.aspect(),
                // Curving up and out, as the needles of a shoot do.
                bend: r.range(0.05, 0.2),
                fold: 0.0,
                segments: 3,
                wind: Wind::new(at.sway, 0.5, phase),
                sway_gain: 0.04,
                puff: Some((at.pos, 0.35)),
                u_range: needle_shade_u(shade),
                ..Leaf::default()
            });
        }
    }
}

/// A twig forking off a shoot with single needles, see [`fork`].
struct Fork {
    /// The joint of the shoot it forks from, and the shoot's heading there.
    at: TubePoint,
    heading: Vec3,
    /// Its angle around the shoot.
    turn: f32,
    length: f32,
    /// How much further it sways than the joint, per metre.
    sway_gain: f32,
    /// The needles of each of its joints, as a share of [`Brush::count`].
    amount: f32,
    bark_v: f32,
    phase: f32,
}

/// Grows the twig `f` with a bottle brush of single needles over all but its foot.
fn fork(
    out: &mut Builder,
    (part, bark): (&'static str, impl Fn() -> MaterialSpec + Copy),
    needles: impl Fn() -> MaterialSpec + Copy,
    brush: &Brush,
    f: &Fork,
    r: &mut Rng,
) {
    const JOINTS: usize = 4;
    let axis = f.heading.normalize_or(Vec3::Y);
    let side = axis.any_orthonormal_vector();
    let radial = side * f.turn.cos() + axis.cross(side) * f.turn.sin();
    let mut dir = (axis * 0.75 + radial * 0.65 + Vec3::Y * 0.1).normalize();
    let mut pos = f.at.pos;
    let mut twig = Vec::with_capacity(JOINTS);
    let mut dirs = Vec::with_capacity(JOINTS);
    for i in 0..JOINTS {
        let u = i as f32 / (JOINTS - 1) as f32;
        twig.push(TubePoint {
            pos,
            radius: f.at.radius * (0.75 - 0.45 * u),
            sway: f.at.sway + f.sway_gain * f.length * u,
            limb: f.at.limb,
        });
        dirs.push(dir);
        pos += dir * f.length / (JOINTS - 1) as f32;
        // Bending back towards the way the shoot grows, and up.
        dir = (dir + axis * 0.25 + Vec3::Y * 0.15 + r.unit_vec3() * 0.12).normalize();
    }
    out.part(part, bark)
        .tube(&twig, 3, Vec2::new(1.0, f.bark_v), f.phase, r.f32());
    for j in 1..JOINTS {
        let along = j as f32 / (JOINTS - 1) as f32;
        brush.whorl(out, needles, &twig[j], dirs[j], along, f.amount, f.phase, r);
    }
}

/// The share of a shoot, at its end, whose needles are this year's.
const NEEDLE_NEW: f32 = 0.4;

/// Which of the shades of [`NEEDLE_SHADES`] a needle `along` its shoot (0 at the
/// oldest joint) takes, for a draw `roll` in 0..1. This year's needles at the end of
/// the shoot are mostly fresh, a brighter green, and never yellowing or dead: those
/// grow on the older part of the shoot only, most of them on the oldest wood.
fn needle_shade(along: f32, roll: f32) -> u32 {
    let along = along.clamp(0.0, 1.0);
    let old = 1.0 - along;
    // 1 at the oldest joint, 0 over the newest NEEDLE_NEW of the shoot.
    let worn = (1.0 - along / (1.0 - NEEDLE_NEW)).max(0.0);
    // Fresh, silvery, pale, dark, yellowing, dead.
    let weights = [
        0.06 + 0.6 * along * along,
        0.24,
        0.16,
        0.08 + 0.22 * old,
        0.1 * worn,
        0.08 * worn * worn,
    ];
    let mut left = roll * weights.iter().sum::<f32>();
    for (i, w) in weights.iter().enumerate() {
        if left < *w {
            return i as u32;
        }
        left -= w;
    }
    NEEDLE_SHADES - 1
}

/// The materials of an old conifer's dead wood (its bark worn smooth and weathered
/// grey) and withered needles (rusty brown).
fn old_age(
    p: &ConiferParams,
    seed: u32,
) -> (
    impl Fn() -> MaterialSpec + Copy + '_,
    impl Fn() -> MaterialSpec + Copy + '_,
) {
    (
        move || bark_material(BarkStyle::Smooth, mix3(p.bark_color, WEATHERED, 0.85), seed),
        move || {
            leaf_material(
                p.needle_shape,
                mix3(p.needle_color, RUST, RUST_SHARE),
                mix3(p.needle_accent, RUST_EDGE, RUST_SHARE),
                1,
            )
        },
    )
}

/// A tuft of `count` needle cards fanning up and out from the joint `at` of a shoot
/// heading `heading`, shaded as a ball so the clump reads as one mass.
#[allow(clippy::too_many_arguments)]
fn tuft(
    out: &mut Builder,
    (part, needles): (&'static str, impl Fn() -> MaterialSpec + Copy),
    aspect: f32,
    at: &TubePoint,
    heading: Vec3,
    size: f32,
    count: u32,
    phase: f32,
    r: &mut Rng,
) {
    let axis = (heading.normalize_or(Vec3::Y) + Vec3::Y * 0.7).normalize();
    let side = axis.any_orthonormal_vector();
    let other = axis.cross(side);
    let spin = r.f32() * TAU;
    for i in 0..count.max(1) {
        let a = spin + (i as f32 + r.signed() * 0.3) / count.max(1) as f32 * TAU;
        let radial = side * a.cos() + other * a.sin();
        let dir = (axis * 0.75 + radial * 0.7 + r.unit_vec3() * 0.15).normalize();
        let normal = radial.cross(dir).normalize_or(Vec3::Y).lerp(Vec3::Y, 0.25);
        let length = size * r.range(0.8, 1.1);
        out.part(part, needles).leaf(&Leaf {
            base: at.pos,
            dir,
            normal: normal.normalize_or(Vec3::Y),
            length,
            width: length * aspect,
            bend: r.range(0.05, 0.3),
            fold: 0.0,
            segments: 2,
            wind: Wind::new(at.sway, 0.5, phase),
            sway_gain: 0.08,
            puff: Some((at.pos - axis * size * 0.3, 0.55)),
            ..Leaf::default()
        });
    }
}

/// A cone of `size` hanging from the joint at `top`, along `axis`: a woody cone of
/// scales whose top reaches into the branch, or a round berry sitting on the joint.
fn cone(
    out: &mut Builder,
    p: &ConiferParams,
    top: Vec3,
    axis: Vec3,
    size: f32,
    detail: f32,
    wind: Wind,
) {
    match p.cone_shape {
        ConeShape::Cone => {
            out.part("cones", || bark_material(BarkStyle::Scaly, p.cone_color, 7))
                .ellipsoid(
                    // The top of the cone reaches into the branch it hangs from.
                    top - axis * size * 0.42,
                    Vec3::new(size * 0.3, size * 0.5, size * 0.3),
                    axis,
                    detailed(4.0, detail, 3),
                    detailed(6.0, detail, 4),
                    wind,
                );
        }
        ConeShape::Upright => {
            out.part("cones", || bark_material(BarkStyle::Scaly, p.cone_color, 7))
                .ellipsoid(
                    // The foot of the cone reaches into the branch it stands on.
                    top + axis * size * 0.46,
                    Vec3::new(size * 0.17, size * 0.5, size * 0.17),
                    axis,
                    detailed(4.0, detail, 3),
                    detailed(4.0, detail, 3),
                    wind,
                );
        }
        ConeShape::Egg => {
            out.part("cones", || bark_material(BarkStyle::Scaly, p.cone_color, 7))
                .ellipsoid(
                    // The foot of the cone reaches into the branch it stands on.
                    top + axis * size * 0.4,
                    Vec3::new(size * 0.33, size * 0.5, size * 0.33),
                    axis,
                    // Two rings make a diamond of it, three an egg.
                    detailed(3.0, detail, 2),
                    detailed(4.0, detail, 3),
                    wind,
                );
        }
        ConeShape::Berry => {
            out.part("cones", || MaterialSpec {
                texture: TextureSpec::Fruit {
                    color: p.cone_color,
                    // A juniper berry's waxy bloom, pale blue over its dark skin.
                    blush: mix3(p.cone_color, BERRY_BLOOM, 0.55),
                },
                roughness: 0.55,
                thin: false,
                glow: Glow::default(),
                look: Look::default(),
            })
            .ellipsoid(
                // The berry's top reaches over the joint it sits on.
                top - Vec3::Y * size * 0.38,
                Vec3::splat(size * 0.5),
                Vec3::Y,
                detailed(3.0, detail, 2),
                detailed(6.0, detail, 4),
                wind,
            );
        }
    }
}

/// The bloom on a juniper berry.
const BERRY_BLOOM: [f32; 3] = [0.62, 0.68, 0.8];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair of sprays and every spray with every stretch of wood is tried here,
    /// without the grids that the builder looks things up in.
    #[test]
    fn the_sprays_of_a_brushed_fir_cut_through_nothing() {
        use crate::plant::{PlantKind, PlantParams};
        let kind = PlantKind::Conifer;
        let index = kind
            .presets()
            .iter()
            .position(|name| *name == "Christmas tree");
        let PlantParams::Conifer(p) = kind.preset(index.unwrap()) else {
            panic!("a conifer");
        };
        assert!(p.brush > 0.0);
        for seed in 1..=6u32 {
            let mut out = Builder::default();
            out.mute(true);
            let mut rng = Rng::new(seed as u64);
            let (_, grown) = kept_apart(&p, 1.0, seed, &mut rng, &mut out);
            let (sprays, cuts, pierced) = grown.room.crossings();
            assert!(sprays > 500, "seed {seed}: {sprays} sprays");
            assert_eq!(
                (cuts, pierced),
                (0, 0),
                "seed {seed}: sprays through sprays, wood through sprays"
            );
        }
    }

    #[test]
    fn new_needles_are_never_yellow_or_brown() {
        for a in 0..=100 {
            let along = a as f32 / 100.0;
            for r in 0..1000 {
                let shade = needle_shade(along, r as f32 / 1000.0);
                assert!(
                    along < 1.0 - NEEDLE_NEW || shade < 4,
                    "shade {shade} at {along}"
                );
            }
        }
        // The old wood still yellows.
        assert!((0..1000).any(|r| needle_shade(0.0, r as f32 / 1000.0) >= 4));
    }
}
