//! Procedural textures: bark, leaves, grass blades, petals, blossoms and fruit skins,
//! each with a matching normal map. Pure CPU, no engine types, so the exporter and the
//! viewer share them.

use std::sync::OnceLock;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::meshdata::{Crest, perpendicular};
use crate::{
    plant::{Below, CardAtlas, VoxelPalette},
    rng::{Rng, fbm, noise, noise_corner},
};

/// Colour as sRGB components in `[0, 1]`.
pub type Rgb = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafShape {
    Ovate,
    Lanceolate,
    Round,
    Oak,
    Maple,
    /// A sprig of conifer needles.
    Needles,
    /// A feather-shaped palm frond with long narrow leaflets.
    PalmFrond,
    /// A fern frond: wide at the base, tapering to the tip.
    FernFrond,
    /// A spruce or fir shoot: many short, fine needles close along a thin twig.
    Shoot,
    /// A pine tuft: long needles fanning out from the end of a shoot like a brush.
    Tuft,
    /// One needle: a narrow strip with a pale line down its middle, for needles drawn
    /// one by one.
    Needle,
    /// A beech leaf: an ellipse drawn to a point, with straight side
    /// veins and a tooth where each of them meets the edge. A spray of them is a
    /// zigzag shoot with the leaves set apart on two sides.
    Toothed,
    /// A hornbeam leaf: egg-shaped, widest below the middle and drawn out to a tip,
    /// with a dozen close, straight side veins, the blade folded between them like a
    /// fan, and a saw edge with a large tooth at each vein and small ones between.
    /// Its sprays are zigzag shoots like those of [`LeafShape::Toothed`].
    Pleated,
    /// A linden leaf: a heart about as wide as long, notched at the stalk, with a
    /// short drawn-out tip, a fine saw edge and its main veins spreading from the
    /// stalk like fingers. Its sprays are zigzag shoots too.
    Heart,
    /// An alder leaf: a racquet, widest above the middle, on a wedge-shaped base. Its
    /// broad end is blunt, with a small notch where other leaves have a tip. Straight
    /// side veins run to a wavy edge with a lobe at each vein's end and small teeth
    /// between. Its sprays are shoots with the leaves out on stalks.
    Notched,
    /// A black poplar's leaf: a rhombus with rounded corners, widest a third of
    /// the way along, on a broad wedge of a base and drawn out to a long tip, with
    /// a fine edge of blunt teeth that curve towards the tip. Its sprays are shoots
    /// with the leaves hanging on stalks over half as long as their blades.
    Rhombic,
    /// A wych elm's leaf: broadest above the middle and ending in a short drawn-out
    /// point, on a lopsided base. The half towards the tip of the shoot starts lower
    /// and rounds out over the stalk; the other starts higher, as a wedge. Straight,
    /// close side veins run to a coarse saw edge, a large tooth at each vein and
    /// small ones between. Its sprays are zigzag shoots whose leaves lie close along
    /// the twig, over one another, and grow larger towards its tip.
    Oblique,
    /// The end of a fir's side branch, seen from above: a shoot of four years with a
    /// pair of side shoots at each year's joint, which have grown and forked every
    /// year since. Every shoot is a comb: blunt needles parted to its two sides in
    /// one plane, each drawn on its own, 70 degrees to their twig, with a rank of
    /// short ones lying forward over it. The card is measured from a shoot laid by
    /// a ruler, see `comb_card`.
    Comb,
    /// A piece of the curtain under a larch's branch: six limp branchlets side by
    /// side, hanging from the edge of the card that lies along the branch, each a
    /// thin twig of three to five years with a few side twigs that hang beside it.
    /// On the wood of earlier years stand short shoots, each a knob with a rosette of
    /// thirty-odd soft needles; this year's growth at every tip is a long shoot with
    /// single needles. Every needle is drawn on its own, see `rosette_card`.
    Rosettes,
    /// The end of a Douglas fir's side branch, seen from above: a slender shoot of
    /// four years with a pair of side shoots at each year's joint and single ones
    /// along the growth between, each grown on and forked every year since. Soft,
    /// narrow needles stand all round every twig: those to its sides spread from it,
    /// and those over it point at the eye and show short. Every tip ends in a
    /// pointed red-brown bud. See `brush_card`.
    Brush,
    /// The end of a juniper's branch: a slender shoot of five years with side shoots
    /// along it, to one side and the other by turns, each grown on and forked since.
    /// Stiff needles stand in whorls of three, a whorl every 6 mm, at a wide angle to
    /// their twig: of a whorl one or two spread to the sides, and the rest point at
    /// the eye or away from it and show short. A needle is widest near its foot and
    /// drawn out to a spine, with a pale band of wax down the face it turns to the
    /// tip of the shoot. The oldest wood has lost most of its needles, and the ones
    /// left on it are brown. See `whorl_card`.
    Whorls,
    /// A hawthorn's leaf: a wedge from the stalk, cut more than halfway to the midrib
    /// into three, five or seven blunt lobes that spread wide, entire along their
    /// sides and coarsely toothed round their ends. Its card is a shoot of two years:
    /// last year's grey wood carries spur shoots, each a tuft of leaves that grow
    /// larger towards its middle, and this year's red-brown growth carries single
    /// leaves on long stalks and ends in the youngest one. A thorn stands on the wood
    /// of each year. See `cleft_spray`.
    Cleft,
    /// A dog rose's leaf: three pairs of toothed leaflets and one at the end on a stalk
    /// with two pointed stipules along its foot. Its card is a flowering shoot of the
    /// year, green, with such a leaf at every turn and hooked prickles. See `rose_card`.
    Pinnate,
    /// A box's leaf: a small leathery oval, blunt or a little notched at its tip, with a
    /// pale midrib. Its card is the end of a branch of three years: shoots with leaves
    /// in pairs, all twisted into one plane, and side shoots in pairs from the wood of
    /// the years before. See `box_card`.
    Paired,
    /// A holly's leaf: thick, egg-shaped and glossy, with a pale midrib and a hard
    /// yellowish rim drawn out into spines. The rim waves, so that the spines point up
    /// and down by turns. Its card is the end of a branch of two years with side shoots,
    /// the leaves set all round every shoot. A young plant's card has few leaves, every
    /// one of them spiny; on a card with more, many have a spine or two near the tip or
    /// none, as high in an old crown. See `holly_card`.
    Spined,
    /// A currant's leaf: three blunt lobes and two small ones at its foot, spread from the
    /// end of a long stalk like fingers, with a toothed edge and a notch where the stalk
    /// joins. Its card is a shoot of the year on a piece of older wood, whose spurs carry
    /// leaves in tufts. See `currant_card`.
    Palmate,
    /// A bramble's compound leaf, one to a card: five toothed leaflets on stalks of their
    /// own, spread from the end of the leaf's stalk like the fingers of a hand, with gaps
    /// between them. See `bramble_single`.
    Digitate,
    /// A spindle's leaf, one to a card: broadest in the middle, a wedge at its foot and drawn
    /// out to a point, with a fine edge of small blunt teeth and about eight side veins that
    /// bend towards the tip and join before they reach the edge. See `spindle_single`.
    Crenate,
    /// Pinnate: pairs of pointed, finely toothed leaflets along a stalk and one at its
    /// end (ash).
    PinnatePointed,
    /// Pinnate with more, narrower leaflets, toothed towards their ends (rowan).
    PinnateNarrow,
    /// Pinnate with oval leaflets, rounded at their ends and not toothed (robinia).
    PinnateRound,
    /// Palmate: seven toothed leaflets spreading like fingers from the end of a long
    /// stalk, the middle one longest (horse chestnut).
    PalmateCompound,
    /// A pedunculate oak's leaf, one to a card: broadest past its middle, with four or
    /// five rounded lobes a side, a pale vein to each of them, a small ear on both sides
    /// of its foot and next to no stalk. The leaves of a shoot are crowded in a tuft
    /// around its end, see [`LeafShape::tufted`] and `lobed_single`.
    Lobed,
    /// A silver birch's leaf: a triangle on a long thin stalk, broadest a quarter of the
    /// way up, its foot cut nearly straight across and its sides drawn in to a long point.
    /// A coarse tooth stands at the end of each of the six side veins and small ones
    /// between. Its sprays are pieces of the thin red-brown shoots that hang from an old
    /// tree.
    Deltoid,
    /// A weeping willow's leaf: a narrow blade, six to seven times as long as wide, finely
    /// toothed, drawn out to a long point that curves aside like a sickle, on a short
    /// stalk. Its card is a piece of the curtain: golden shoots that hang side by side,
    /// with leaves all round them that hang along the shoot over one another, a third of
    /// them turned so that they show their blue-grey underside. See `willow_card`.
    Trailing,
    /// An apple's leaf, one to a card: an ellipse, rounded at its foot and drawn to a short
    /// point, with a fine sawtooth edge, six side veins a half that arch towards the tip,
    /// and a downy stalk a third as long as the blade. The leaves of a spur stand in a
    /// rosette, see [`LeafShape::tufted`] and `apple_single`.
    Serrate,
    /// A sugar maple's leaf, one to a card: five lobes drawn out to long points, the sides
    /// of the middle one parallel, round bays between them, a few large teeth and a stalk
    /// half as long as the blade. The leaves of a shoot stand in pairs, each turned a
    /// quarter from the last, see [`LeafShape::tufted`] and `maple_single`.
    FiveLobed,
    /// A Yoshino cherry's leaf, one to a card: broad and egg-shaped, drawn out to a long
    /// point, with large teeth that carry small ones, nine straight side veins a half and a
    /// reddish stalk a quarter as long as the blade. A few of them hang from each spur, see
    /// [`LeafShape::tufted`] and `cherry_single`.
    DoubleSerrate,
}

impl LeafShape {
    pub const BROAD: [LeafShape; 20] = [
        LeafShape::Ovate,
        LeafShape::Lanceolate,
        LeafShape::Round,
        LeafShape::Oak,
        LeafShape::Maple,
        LeafShape::Toothed,
        LeafShape::Pleated,
        LeafShape::Heart,
        LeafShape::Notched,
        LeafShape::Rhombic,
        LeafShape::Oblique,
        LeafShape::Cleft,
        LeafShape::Pinnate,
        LeafShape::Paired,
        LeafShape::Spined,
        LeafShape::Palmate,
        LeafShape::Digitate,
        LeafShape::Crenate,
        LeafShape::Deltoid,
        LeafShape::Trailing,
    ];

    /// Whether a spray of these leaves is a zigzag shoot with the leaves set apart on
    /// two sides, the oldest at its base and the newest at its tip.
    pub fn zigzag(self) -> bool {
        matches!(
            self,
            LeafShape::Toothed
                | LeafShape::Pleated
                | LeafShape::Heart
                | LeafShape::Notched
                | LeafShape::Rhombic
                | LeafShape::Oblique
                | LeafShape::Cleft
                | LeafShape::Pinnate
                | LeafShape::Paired
                | LeafShape::Spined
                | LeafShape::Palmate
                | LeafShape::Deltoid
        )
    }

    /// Leaves made of leaflets, each drawn whole: one to a card, or with `spray` above
    /// 1 several on a twig end.
    pub const COMPOUND: [LeafShape; 4] = [
        LeafShape::PinnatePointed,
        LeafShape::PinnateNarrow,
        LeafShape::PinnateRound,
        LeafShape::PalmateCompound,
    ];

    /// Every leaf a broad-leaved plant can carry, for the panel's lists: the shapes of
    /// [`LeafShape::BROAD`] and then [`LeafShape::COMPOUND`]. Random recipes still pick
    /// from the first five of `BROAD` only, so they draw what they did.
    pub const LEAVES: [LeafShape; 28] = [
        LeafShape::Ovate,
        LeafShape::Lanceolate,
        LeafShape::Round,
        LeafShape::Oak,
        LeafShape::Maple,
        LeafShape::Toothed,
        LeafShape::Pleated,
        LeafShape::Heart,
        LeafShape::Notched,
        LeafShape::Rhombic,
        LeafShape::Oblique,
        LeafShape::Cleft,
        LeafShape::Pinnate,
        LeafShape::Paired,
        LeafShape::Spined,
        LeafShape::Palmate,
        LeafShape::Digitate,
        LeafShape::Crenate,
        LeafShape::PinnatePointed,
        LeafShape::PinnateNarrow,
        LeafShape::PinnateRound,
        LeafShape::PalmateCompound,
        LeafShape::Lobed,
        LeafShape::Deltoid,
        LeafShape::Trailing,
        LeafShape::Serrate,
        LeafShape::FiveLobed,
        LeafShape::DoubleSerrate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LeafShape::Ovate => "Ovate",
            LeafShape::Lanceolate => "Lanceolate",
            LeafShape::Round => "Round",
            LeafShape::Oak => "Oak (lobed)",
            LeafShape::Maple => "Maple",
            LeafShape::Toothed => "Toothed (beech)",
            LeafShape::Pleated => "Pleated (hornbeam)",
            LeafShape::Heart => "Heart (linden)",
            LeafShape::Notched => "Notched (alder)",
            LeafShape::Rhombic => "Rhombic (poplar)",
            LeafShape::Oblique => "Oblique (elm)",
            LeafShape::Needles => "Needles",
            LeafShape::PalmFrond => "Palm frond",
            LeafShape::FernFrond => "Fern frond",
            LeafShape::Shoot => "Fine shoot",
            LeafShape::Tuft => "Needle tuft",
            LeafShape::Needle => "Single needle",
            LeafShape::Comb => "Flat shoot (fir)",
            LeafShape::Rosettes => "Rosette twig (larch)",
            LeafShape::Brush => "Soft shoot (Douglas fir)",
            LeafShape::Whorls => "Prickly shoot (juniper)",
            LeafShape::Cleft => "Cleft (hawthorn)",
            LeafShape::Pinnate => "Pinnate (dog rose)",
            LeafShape::Paired => "Paired (box)",
            LeafShape::Spined => "Spined (holly)",
            LeafShape::Palmate => "Palmate (currant)",
            LeafShape::Digitate => "Digitate (bramble)",
            LeafShape::Crenate => "Crenate (spindle)",
            LeafShape::PinnatePointed => "Pinnate (ash)",
            LeafShape::PinnateNarrow => "Pinnate, narrow (rowan)",
            LeafShape::PinnateRound => "Pinnate, rounded (robinia)",
            LeafShape::PalmateCompound => "Palmate (horse chestnut)",
            LeafShape::Lobed => "Lobed, in tufts (oak)",
            LeafShape::Deltoid => "Deltoid (birch)",
            LeafShape::Trailing => "Trailing (weeping willow)",
            LeafShape::Serrate => "Serrate, on spurs (apple)",
            LeafShape::FiveLobed => "Five-lobed, in pairs (sugar maple)",
            LeafShape::DoubleSerrate => "Double serrate, on spurs (cherry)",
        }
    }

    /// Half the width of a single leaf on its card, as a share of half the card's, at
    /// heights from 0, the card's foot, to 1. The blade lies within it.
    pub fn outline(self) -> &'static [(f32, f32)] {
        match self {
            LeafShape::Palmate => &[
                (0.0, 0.34),
                (0.1, 0.61),
                (0.25, 0.68),
                (0.35, 0.88),
                (0.45, 0.94),
                (0.66, 0.94),
                (0.71, 0.46),
                (0.8, 0.35),
                (0.87, 0.2),
                (0.96, 0.02),
            ],
            LeafShape::Digitate => &BRAMBLE_OUTLINE,
            LeafShape::Crenate => &SPINDLE_OUTLINE,
            LeafShape::PinnatePointed => &ASH_OUTLINE,
            LeafShape::PinnateNarrow => &ROWAN_OUTLINE,
            LeafShape::PinnateRound => &LOCUST_OUTLINE,
            LeafShape::PalmateCompound => &PALM_OUTLINE,
            LeafShape::Lobed => &LOBED_OUTLINE,
            LeafShape::Serrate => &APPLE_OUTLINE,
            LeafShape::FiveLobed => &MAPLE_OUTLINE,
            LeafShape::DoubleSerrate => &CHERRY_OUTLINE,
            _ => &[(0.0, 1.0), (1.0, 1.0)],
        }
    }

    /// [`LeafShape::outline`] of a leaf without the leaflets at its foot, see
    /// [`crate::relief::Relief::of_three`].
    pub fn outline_three(self) -> &'static [(f32, f32)] {
        match self {
            LeafShape::Digitate => &BRAMBLE_OUTLINE_THREE,
            _ => self.outline(),
        }
    }

    /// Whether `leaf_spray` counts the leaves of a tuft around the end of a shoot, each a
    /// folded blade with a card of its own, where the other shapes draw a spray of them
    /// on one card.
    pub fn tufted(self) -> bool {
        matches!(
            self,
            LeafShape::Lobed | LeafShape::Serrate | LeafShape::FiveLobed | LeafShape::DoubleSerrate
        )
    }

    /// Whether the card of a single leaf shows most of its stalk: that of a pinnate leaf
    /// runs on between the leaflets, and what stands between the card and the twig is
    /// short next to it.
    pub fn stalk_drawn(self) -> bool {
        matches!(
            self,
            LeafShape::PinnatePointed | LeafShape::PinnateNarrow | LeafShape::PinnateRound
        )
    }

    /// How far up a single leaf's card its stalk ends and its veins start.
    pub fn joint(self) -> f32 {
        match self {
            LeafShape::Palmate => CURRANT_FOOT,
            LeafShape::Digitate => BRAMBLE_FOOT,
            LeafShape::Crenate
            | LeafShape::Lobed
            | LeafShape::Serrate
            | LeafShape::FiveLobed
            | LeafShape::DoubleSerrate => 0.0,
            LeafShape::PalmateCompound => PALM_HUB,
            _ => 0.05,
        }
    }

    /// Where on the midline of a single leaf's card a stalk of its own takes its colour
    /// from, at its foot and at the blade, as texture coordinates from the top. A
    /// currant's takes it from the main vein: with a stalk painted below the blade, the
    /// lobes beside it, which are folded up, carried slivers of the paint.
    pub fn stalk_paint(self) -> (f32, f32) {
        match self {
            LeafShape::Palmate => (0.42, 1.0 - CURRANT_FOOT - 0.05),
            // A bramble's from the stalk of its end leaflet.
            LeafShape::Digitate => (0.85 - BRAMBLE_FOOT, 0.95 - BRAMBLE_FOOT),
            LeafShape::Crenate
            | LeafShape::Lobed
            | LeafShape::Serrate
            | LeafShape::FiveLobed
            | LeafShape::DoubleSerrate => (0.8, 0.97),
            // A horse chestnut's from the stalk drawn between the two leaflets at its foot.
            LeafShape::PalmateCompound => (0.97, 1.0 - 0.8 * PALM_HUB),
            _ => (1.0, 1.0 - 0.5 * self.joint()),
        }
    }

    /// Width of the leaf card divided by its length.
    pub fn aspect(self) -> f32 {
        match self {
            LeafShape::Ovate => 0.62,
            LeafShape::Lanceolate => 0.3,
            LeafShape::Round => 0.95,
            LeafShape::Oak => 0.62,
            LeafShape::Maple => 1.0,
            LeafShape::Toothed => 0.64,
            LeafShape::Pleated => 0.58,
            LeafShape::Heart => 0.92,
            LeafShape::Notched => 0.84,
            LeafShape::Rhombic => 0.94,
            LeafShape::Oblique => 0.56,
            LeafShape::Needles => 0.55,
            LeafShape::PalmFrond => 0.42,
            LeafShape::FernFrond => 0.42,
            LeafShape::Shoot => 0.5,
            LeafShape::Tuft => 0.9,
            LeafShape::Needle => 0.045,
            LeafShape::Comb => 0.72,
            LeafShape::Rosettes => 0.9,
            LeafShape::Brush => 0.66,
            LeafShape::Whorls => 0.62,
            LeafShape::Cleft => 0.94,
            LeafShape::Pinnate => 0.74,
            LeafShape::Paired => 0.5,
            LeafShape::Spined => 0.68,
            LeafShape::Palmate => 1.04,
            LeafShape::Digitate => 1.0,
            LeafShape::Crenate => SPINDLE_ASPECT,
            LeafShape::PinnatePointed => 0.52,
            LeafShape::PinnateNarrow => 0.56,
            LeafShape::PinnateRound => 0.38,
            LeafShape::PalmateCompound => PALM_ASPECT,
            LeafShape::Lobed => LOBED_ASPECT,
            LeafShape::Serrate => APPLE_ASPECT,
            LeafShape::FiveLobed => MAPLE_ASPECT,
            LeafShape::DoubleSerrate => CHERRY_ASPECT,
            LeafShape::Deltoid => 0.82,
            LeafShape::Trailing => WILLOW_ASPECT,
        }
    }

    /// What a square metre of the card weighs against a card of needles all round
    /// their twig ([`crate::plant::NEEDLE_KG_PER_M2`]). A fir's flat shoot shows its
    /// top layer of needles on a quarter of its card: 0.3 kg of needles to the square
    /// metre of needle, and half as much again for those under the ones drawn.
    /// A larch's branchlet is mostly air, see `ROSETTE_WEIGHT`.
    pub fn weight(self) -> f32 {
        match self {
            LeafShape::Comb => 0.3,
            LeafShape::Rosettes => ROSETTE_WEIGHT,
            LeafShape::Brush => BRUSH_WEIGHT,
            LeafShape::Whorls => WHORL_WEIGHT,
            _ => 1.0,
        }
    }

    /// Whether a card of this shape is drawn stroke by stroke, each far narrower
    /// than the card: a fir's is 55 cm of shoot with needles under 2 mm wide, a
    /// larch's 50 cm of branchlets with needles of 1 mm. Such a card is drawn
    /// [`LeafShape::detail`] times finer than asked for, and again at each smaller
    /// size ([`TextureData::levels`]).
    pub fn fine(self) -> bool {
        matches!(
            self,
            LeafShape::Comb | LeafShape::Rosettes | LeafShape::Brush | LeafShape::Whorls
        )
    }

    /// How many times finer than the size asked for a card of this shape is drawn. At
    /// the usual 512 texels a fir's needle is two texels wide and the needles run
    /// together; at 1024 each stands apart as on the shoot. A texture is never over
    /// 2048 texels.
    pub fn detail(self) -> u32 {
        if self.fine() { 2 } else { 1 }
    }

    /// How pale the underside of the leaf is against its top, 0 (the same) to 1: the
    /// viewer shows a face seen from behind this much whiter. A fir's needles are dark
    /// and glossy above and have two white bands of wax below, so a branch seen from
    /// under it is silver-green. A glTF file has no colour for the back of a face, so
    /// an exported plant does not carry this.
    ///
    /// A leaf with an underside of its own ([`TextureSpec::veined_below`]) takes this as
    /// the share of its colour in the light off it.
    pub fn pale_below(self) -> f32 {
        match self {
            LeafShape::Comb => 0.3,
            LeafShape::Brush => 0.2,
            // A hawthorn's leaf is grey-green beneath, with a bloom of wax.
            LeafShape::Cleft => 0.15,
            LeafShape::Pinnate => 0.15,
            // A box's leaf is yellowish green beneath.
            LeafShape::Paired => 0.12,
            // A holly's is light green and matt beneath.
            LeafShape::Spined => 0.14,
            // A currant's is a matt grey-green beneath.
            LeafShape::Palmate | LeafShape::Digitate | LeafShape::Crenate => 0.9,
            // An ash's is a whitish green beneath, matt, its midribs pale.
            LeafShape::PinnatePointed => 0.9,
            // A rowan's is grey-green beneath, downy while it is young.
            LeafShape::PinnateNarrow => 0.9,
            // A horse chestnut's is a pale green beneath, matt, with pale raised veins.
            LeafShape::PalmateCompound => 0.9,
            // A black locust's is a pale grey-green beneath, matt.
            LeafShape::PinnateRound => 0.9,
            // An oak's is a pale, greyish green beneath, matt.
            LeafShape::Lobed => 0.55,
            // An apple's is grey-green beneath with a thin down, matt.
            LeafShape::Serrate => 0.9,
            // A sugar maple's is a pale grey-green beneath, matt.
            LeafShape::FiveLobed => 0.7,
            // A cherry's is a little paler beneath, its veins downy.
            LeafShape::DoubleSerrate => 0.5,
            // A birch's is a paler green beneath, and shines a little.
            LeafShape::Deltoid => 0.12,
            // A willow's is blue-grey beneath, with a bloom of wax.
            LeafShape::Trailing => 0.14,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarkStyle {
    /// Deep vertical furrows (oak, most broadleaf trees).
    Furrowed,
    /// Smooth, slightly mottled (young stems, bushes, flower stalks).
    Smooth,
    /// White skin with thin dark lines across it, black marks like moustaches where a
    /// limb left the stem, and patches of black cork.
    Birch,
    /// [`BarkStyle::Birch`] at the foot of an old stem, where dark cleft cork has taken the
    /// place of the skin. One tile of it stands on the ground and turns white at its top, so
    /// a stem wears it under `Birch` and never alone; it is not in [`BarkStyle::ALL`].
    BirchFoot,
    /// Horizontal leaf-scar rings (palms).
    Ringed,
    /// Flaky plates (pines).
    Scaly,
    /// Overlapping scales in rows, like a reptile's skin or a pine cone.
    Scales,
    /// Stripes running the length of the stem.
    Striped,
    /// Flat facets with seams between them.
    Crystal,
    /// Ridges winding around the stem.
    Spiral,
    /// Smooth grey skin over broad, rounded ridges that wander and twist up the stem
    /// like sinews (hornbeam).
    Fluted,
    /// Smooth pale skin creased by fine wrinkles across the stem, with a few longer
    /// folds and the odd dark scar (beech).
    Wrinkled,
    /// Narrow ridges up the stem between deep fissures, cut across by cracks into
    /// small plates of uneven length (alder).
    Plated,
    /// Thick ridges that lean across the stem, part and run into each other in a
    /// net, with deep lens-shaped furrows left between them (black poplar).
    Netted,
    /// Long, narrow, flat-topped ridges that run up the stem side by side, between
    /// fissures that pinch shut and open again. A ridge's top is thin scales, each
    /// lifting at its upper end (wych elm).
    Ridged,
    /// A pale skin cracked into small flat plates, a little taller than wide, some
    /// parted by a hairline and some by an open crack that shows red-brown inside.
    /// Its young skin is silver grey, with resin blisters (silver fir).
    Checked,
    /// Thick grey-brown plates between deep fissures that wander up the stem and run
    /// into each other. A plate is thin flakes lying over one another, each lifting
    /// at its rim; where one has come off the bark under it is pinkish brown, and
    /// the fissures show red-brown inside (larch).
    Flaked,
    /// Broad ridges of cork up the stem that lean into each other, between deep
    /// furrows shaped like long lenses. A ridge's top is broken across into blocks,
    /// and the walls of a furrow show the orange-brown of the cork. Its young skin is
    /// ash grey, with resin blisters (Douglas fir).
    Corky,
    /// Thin strips of fibre up the stem, side by side, each a few hands long. A
    /// strip's ends have come loose and stand off the stem, and where one has peeled
    /// away the bark under it shows smooth and red-brown, as the seams between the
    /// strips do. Its young skin is red-brown and smooth (juniper).
    Stringy,
    /// Broad sinews wander up the stem and twist a little round it. Over them a
    /// grey-brown skin has cracked into small thin scales, taller than wide, each
    /// lifting at its lower end. Where a scale has fallen the bark under it is
    /// orange-brown, and the cracks show the same colour. Its young skin is smooth,
    /// yellowish grey, with narrow lenticels across the stem (hawthorn).
    Sinewy,
    /// Small blocks of cork set like cobbles, some square and some a little taller than
    /// wide, with narrow grooves between them that part and join. Their tops are pale
    /// and even, and nothing redder shows under them (box).
    Cobbled,
    /// Smooth pale grey skin with fine creases across the stem, studded with small brown
    /// warts: lens-shaped pores that stand proud of it, a little wider than tall and
    /// gathered in loose flocks (holly).
    Warted,
    /// A thin papery skin, grey-brown and streaked along the stem, that splits into long
    /// slits and peels: between its curled rims the smooth dark brown bark shows
    /// (currants).
    Papery,
    /// The skin of a cane with five blunt edges up it and a shallow furrow between each two:
    /// `bark_color` along the edges, where the sun reddens it first, and greener in the
    /// furrows (bramble).
    Angled,
    /// Broken lines of brown cork up the stem, with the green or grey-green skin between them
    /// still whole. Its young skin is green, with four thin lines of cork along the edges of
    /// the square twig (spindle).
    Winged,
    /// A smooth skin with short lines of cork across the stem (rowan).
    Lenticelled,
    /// Thick ridges that run up the stem, meet, run on as one and part again like the
    /// strands of a rope, with deep furrows between them; a ridge is flat on top and
    /// cracked across into long blocks (black locust).
    Roped,
    /// Deep fissures up the stem, with narrow ridges between them that are cracked
    /// across into short plates. Its young skin is smooth and silver grey (oak).
    Cleft,
    /// Long narrow ridges that lean to either side, run into one another at sharp angles
    /// and part again round deep lens-shaped furrows. They are broken across into ragged
    /// flakes; where one has fallen the bark under it is orange-brown (willow).
    Braided,
    /// Thin ragged flakes of grey crust, each lifting at its rim, that come off in patches
    /// and leave smooth pale skin with a pinkish or a buff tone. Its young skin is smooth
    /// and silver grey (apple).
    Crusted,
    /// Long thick plates of uneven width, several times as tall as wide, with deep dark
    /// furrows between them; one long edge of a plate curls off the stem. Its young skin is
    /// smooth and grey, with fine cracks up the stem (sugar maple).
    Shaggy,
    /// Lens-shaped welts of rust-brown cork that lie across the stem in belts, on grey-brown
    /// skin that has gone rough in places and wears pale crusts of lichen, wider than high.
    /// Its young skin is smooth and red-brown (cherry).
    Welted,
}

impl BarkStyle {
    pub const ALL: [BarkStyle; 31] = [
        BarkStyle::Furrowed,
        BarkStyle::Smooth,
        BarkStyle::Birch,
        BarkStyle::Ringed,
        BarkStyle::Scaly,
        BarkStyle::Scales,
        BarkStyle::Striped,
        BarkStyle::Crystal,
        BarkStyle::Spiral,
        BarkStyle::Fluted,
        BarkStyle::Wrinkled,
        BarkStyle::Plated,
        BarkStyle::Netted,
        BarkStyle::Ridged,
        BarkStyle::Checked,
        BarkStyle::Flaked,
        BarkStyle::Corky,
        BarkStyle::Stringy,
        BarkStyle::Sinewy,
        BarkStyle::Cobbled,
        BarkStyle::Warted,
        BarkStyle::Papery,
        BarkStyle::Angled,
        BarkStyle::Winged,
        BarkStyle::Lenticelled,
        BarkStyle::Roped,
        BarkStyle::Cleft,
        BarkStyle::Braided,
        BarkStyle::Crusted,
        BarkStyle::Shaggy,
        BarkStyle::Welted,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BarkStyle::Furrowed => "Furrowed",
            BarkStyle::Smooth => "Smooth",
            BarkStyle::Birch => "Birch",
            BarkStyle::BirchFoot => "Birch, old foot",
            BarkStyle::Ringed => "Ringed",
            BarkStyle::Scaly => "Scaly",
            BarkStyle::Scales => "Scales",
            BarkStyle::Striped => "Striped",
            BarkStyle::Crystal => "Crystal",
            BarkStyle::Spiral => "Spiral ridges",
            BarkStyle::Fluted => "Fluted",
            BarkStyle::Wrinkled => "Wrinkled",
            BarkStyle::Plated => "Plated",
            BarkStyle::Netted => "Netted",
            BarkStyle::Ridged => "Ridged",
            BarkStyle::Checked => "Checked",
            BarkStyle::Flaked => "Flaked",
            BarkStyle::Corky => "Corky",
            BarkStyle::Stringy => "Stringy",
            BarkStyle::Sinewy => "Sinewy (hawthorn)",
            BarkStyle::Cobbled => "Cobbled (box)",
            BarkStyle::Warted => "Warted (holly)",
            BarkStyle::Papery => "Papery (currant)",
            BarkStyle::Angled => "Angled (bramble)",
            BarkStyle::Winged => "Winged (spindle)",
            BarkStyle::Lenticelled => "Lenticelled (rowan)",
            BarkStyle::Roped => "Roped (black locust)",
            BarkStyle::Braided => "Braided (willow)",
            BarkStyle::Crusted => "Crusted (apple)",
            BarkStyle::Shaggy => "Long plates (sugar maple)",
            BarkStyle::Welted => "Welted (cherry)",
            BarkStyle::Cleft => "Cleft (oak)",
        }
    }

    /// How rough the surface is, 0 (a mirror) to 1: bark is dull, crystal shines.
    pub fn roughness(self) -> f32 {
        match self {
            BarkStyle::Crystal => 0.28,
            BarkStyle::Scales => 0.6,
            BarkStyle::Striped => 0.75,
            _ => 0.92,
        }
    }
}

/// Everything needed to draw one texture. Two equal specs give identical images, which
/// is what the viewer's texture cache relies on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TextureSpec {
    Bark {
        style: BarkStyle,
        color: Rgb,
        seed: u32,
        /// How much of the stem still wears its smooth young skin, see [`young_skin`]:
        /// 0 none, the bark as it is; 1 all of it.
        #[serde(default)]
        youth: f32,
    },
    /// `spray` > 1 draws that many leaves on a twig instead of a single leaf.
    Leaf {
        shape: LeafShape,
        color: Rgb,
        accent: Rgb,
        spray: u32,
    },
    /// Left half: a fresh blade; right half: a dry one.
    Blade {
        base: Rgb,
        tip: Rgb,
        dry: Rgb,
    },
    Petal {
        color: Rgb,
        inner: Rgb,
        pointed: f32,
    },
    /// A cluster of `count` ripe berries round a twig, seen from one side.
    Berries {
        color: Rgb,
        blush: Rgb,
        count: u32,
    },
    /// A currant's hanging string: `count` berries along a thin stalk, the largest at its
    /// top, or flowers of `petals` petals when that is above 0. `color` is then the petals'
    /// and `blush` their cup's.
    Strig {
        color: Rgb,
        blush: Rgb,
        count: u32,
        /// The length of the string in widths of one berry or flower.
        long: f32,
        petals: u32,
    },
    /// A black locust's hanging raceme: `count` pea flowers along a thin stalk, `long`
    /// flowers in length, a blotch of `blotch` at the foot of each one's upper petal.
    Raceme {
        color: Rgb,
        blotch: Rgb,
        count: u32,
        long: f32,
    },
    /// A horse chestnut's upright panicle: `count` flowers round a stalk, `long`
    /// flowers in height, widest low down, each with a blotch that turns from yellow
    /// to `blotch` as the flower ages.
    Candle {
        color: Rgb,
        blotch: Rgb,
        count: u32,
        long: f32,
    },
    /// The blossom of three neighbouring spurs of a cherry, a bunch seen from the side:
    /// `count` open flowers and buds in umbels, each on a stalk of its own that leaves its
    /// spur. The flowers are cups of `petals` petals with a heart of `centre`. `notch`
    /// says how deep the end of a petal is cut in, `blush` how pink the petals get.
    Umbel {
        color: Rgb,
        centre: Rgb,
        petals: u32,
        count: u32,
        notch: f32,
        blush: f32,
    },
    /// A bunch of `count` flat pods that hang from one stalk, each `long` times as long
    /// as it is wide, with a seam of `blush` along one edge.
    Pods {
        color: Rgb,
        blush: Rgb,
        count: u32,
        long: f32,
    },
    Blossom {
        color: Rgb,
        centre: Rgb,
        petals: u32,
        /// Blossoms in the picture: 1, or a whole head of them seen from above, with a
        /// few buds and the stalks under them (a corymb, as a hawthorn's).
        florets: u32,
        /// How deep the end of each petal is notched, 0 to 1. Above 0 a single blossom
        /// is an open one, drawn petal by petal with a ring of stamens, as a wild
        /// rose's. In a head it is how deep the gaps between the petals are: the
        /// blossoms are then stars with a stamen in each gap and blushing buds among
        /// them, as a holly's.
        notch: f32,
        /// How pink a head's buds and the rims of its open flowers are, 0 to 1. Above 0 the
        /// flowers are an apple's: petals that part from each other, yellow anthers. `notch`
        /// then has no say.
        blush: f32,
    },
    Fruit {
        color: Rgb,
        blush: Rgb,
    },
    /// One smooth colour with nothing drawn on it: the blown glass or lacquer of a
    /// tree's decorations.
    Lacquer {
        color: Rgb,
    },
    /// A length of tinsel: strands of foil across a string that runs down the middle
    /// of the picture, each strand of its own length, and here and there one that
    /// glints. Nothing is drawn between the strands.
    Tinsel {
        color: Rgb,
    },
    /// Blown glass of one colour, wrapped round a ball from its top (the top of the
    /// picture) to its bottom, with the room it hangs in drawn on it as a ball shows
    /// it: the light sky above, a dark line where the sky meets the ground, and a
    /// window as a small bright patch. A viewer without reflections shows a ball of
    /// plain colour as a matt egg.
    Glass {
        color: Rgb,
    },
    /// Snow lying on a spray of needles, seen from above: white along the shoots
    /// that the leaf picture of `shape` and `spray` draws and a little wider than
    /// they are, in patches, and in blue shade where it thins out. Nothing is drawn
    /// where the spray has nothing, nor on the patches the snow has left bare.
    Snow {
        color: Rgb,
        shape: LeafShape,
        spray: u32,
    },
    /// The skin of an apple, wrapped round it from its stalk (the top of the picture) to its
    /// eye: `blush` on the side in the shade, flushed and streaked with `color` on the side
    /// in the sun, the middle of the picture. The top [`POME_STALK`] of it is the stalk.
    Pome {
        color: Rgb,
        blush: Rgb,
    },
    /// The skin of a blackberry, wrapped round it from its stalk (the top of the picture) to
    /// its far end, a ball of drupelets. The picture holds [`RIPENESS`] berries side by
    /// side, from a hard green one to a ripe one: `blush` is the colour on the way, `color`
    /// that of the ripe berry.
    Drupes {
        color: Rgb,
        blush: Rgb,
    },
    /// The skin of a spindle's capsule, wrapped round it from its stalk (the top of the
    /// picture) to its far end. The picture holds [`CAPSULES`] of them side by side, from a
    /// pale closed one to one that has split between its four lobes and shows its seeds,
    /// and at the right the skin of a seed that has come out: `color` is that of a ripe capsule, `blush` that of the seeds.
    Capsules {
        color: Rgb,
        blush: Rgb,
    },
    /// A spindle's flower from above: four narrow petals of `color` set apart like a cross, and
    /// four stamens on a square disc of `centre`.
    Cross {
        color: Rgb,
        centre: Rgb,
    },
    Centre {
        color: Rgb,
    },
    /// The face where a trunk or limb was cut or broke: the growth rings of `wood`,
    /// cracks running out from the middle, and a rim of `bark`. The middle of the face is
    /// at the middle of the picture, the bark at its edge.
    /// `years` after the cut, the face greys, cracks open further, and from about two
    /// years on rots from the middle out and grows moss.
    EndGrain {
        wood: Rgb,
        bark: Rgb,
        seed: u32,
        #[serde(default)]
        years: f32,
    },
    /// The bark of wood dead `years` years: greyed, peeled off in patches down to the
    /// bare wood, mossy and, from about six years on, rotting.
    Deadwood {
        style: BarkStyle,
        color: Rgb,
        seed: u32,
        years: f32,
    },
    /// The picture on the cards of a lower level of detail, drawn from the full plant:
    /// see [`CardAtlas`]. It is made while the plant grows and never stored.
    #[serde(skip)]
    Cards(CardAtlas),
    /// The colours of the voxels of a far level of detail: see [`VoxelPalette`]. Made
    /// while the plant grows and never stored.
    #[serde(skip)]
    Voxels(VoxelPalette),
}

impl TextureSpec {
    /// How many times finer than asked for the texture is drawn, see
    /// [`LeafShape::detail`].
    pub fn detail(&self) -> u32 {
        match self {
            TextureSpec::Leaf { shape, spray, .. } if *spray <= 1 => shape.detail(),
            _ => 1,
        }
    }

    /// Whether the alpha channel cuts out a silhouette.
    pub fn masked(&self) -> bool {
        matches!(
            self,
            TextureSpec::Leaf { .. }
                | TextureSpec::Petal { .. }
                | TextureSpec::Blossom { .. }
                | TextureSpec::Cross { .. }
                | TextureSpec::Berries { .. }
                | TextureSpec::Strig { .. }
                | TextureSpec::Raceme { .. }
                | TextureSpec::Candle { .. }
                | TextureSpec::Umbel { .. }
                | TextureSpec::Pods { .. }
                | TextureSpec::Tinsel { .. }
                | TextureSpec::Snow { .. }
                | TextureSpec::Cards(_)
        )
    }

    /// Whether the picture has an underside of its own: the alpha of its normal map then
    /// says where the veins are as they show from below, see [`currant_below`]. Only a
    /// leaf alone on its card has one; on a card of many, leaves show either face.
    ///
    /// The far levels have one where the leaves they stand for do: their normal maps say
    /// how much of each pixel is such leaves and shows an underside, see
    /// [`CardAtlas::below`] and [`VoxelPalette::below`].
    pub fn veined_below(&self) -> bool {
        self.far_below().is_some()
            || matches!(
                self,
                TextureSpec::Leaf {
                    shape: LeafShape::Palmate
                        | LeafShape::PalmateCompound
                        | LeafShape::PinnatePointed
                        | LeafShape::PinnateNarrow
                        | LeafShape::PinnateRound,
                    spray: 0..=1,
                    ..
                } | TextureSpec::Leaf {
                    shape: LeafShape::Digitate
                        | LeafShape::Crenate
                        | LeafShape::Lobed
                        | LeafShape::Serrate
                        | LeafShape::FiveLobed
                        | LeafShape::DoubleSerrate,
                    ..
                }
            )
    }

    /// How white the down on the underside is, 0 (next to none) to 1: a bramble's leaf is
    /// covered with a felt of short hairs below.
    pub fn felted_below(&self) -> f32 {
        if let Some(below) = self.far_below() {
            return below.felted;
        }
        match self {
            TextureSpec::Leaf {
                shape: LeafShape::Digitate,
                ..
            } => 1.0,
            _ => 0.0,
        }
    }

    /// The normal map of `picture`, drawn with this texture, as a renderer other than this
    /// project's reads one: without what its alpha, and on branch cards its blue channel,
    /// tell the plant shader.
    pub fn plain_normal(&self, picture: &TextureData) -> Vec<u8> {
        let mut normal = picture.normal.clone();
        let cards = matches!(self, TextureSpec::Cards(_)) && self.far_below().is_some();
        for texel in normal.as_chunks_mut::<4>().0 {
            if cards {
                let [x, y] = [texel[0], texel[1]].map(|v| v as f32 / 127.5 - 1.0);
                let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                texel[2] = ((z * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
            texel[3] = 255;
        }
        normal
    }

    /// The undersides of the leaves a far level's cards or voxels stand for.
    pub fn far_below(&self) -> Option<Below> {
        match self {
            TextureSpec::Cards(atlas) => atlas.below(),
            TextureSpec::Voxels(palette) => palette.below(),
            _ => None,
        }
    }

    /// How pale the leaf is from below, see [`LeafShape::pale_below`].
    pub fn pale_below(&self) -> f32 {
        if let Some(below) = self.far_below() {
            return below.pale;
        }
        match self {
            // Cards of many leaves show no veins of an underside, a currant's or a compound
            // leaf's, and white alone would make them look frosted.
            TextureSpec::Leaf {
                shape:
                    LeafShape::Palmate
                    | LeafShape::PalmateCompound
                    | LeafShape::PinnatePointed
                    | LeafShape::PinnateNarrow
                    | LeafShape::PinnateRound,
                spray: 2..,
                ..
            } => 0.16,
            TextureSpec::Leaf { shape, .. } => shape.pale_below(),
            _ => 0.0,
        }
    }

    /// The colour of the part before any detail is drawn on it.
    pub fn main_color(&self) -> Rgb {
        match *self {
            TextureSpec::Bark { color, .. }
            | TextureSpec::Leaf { color, .. }
            | TextureSpec::Petal { color, .. }
            | TextureSpec::Blossom { color, .. }
            | TextureSpec::Berries { color, .. }
            | TextureSpec::Strig { color, .. }
            | TextureSpec::Raceme { color, .. }
            | TextureSpec::Candle { color, .. }
            | TextureSpec::Umbel { color, .. }
            | TextureSpec::Pods { color, .. }
            | TextureSpec::Fruit { color, .. }
            | TextureSpec::Lacquer { color }
            | TextureSpec::Tinsel { color }
            | TextureSpec::Glass { color }
            | TextureSpec::Snow { color, .. }
            | TextureSpec::Pome { color, .. }
            | TextureSpec::Drupes { color, .. }
            | TextureSpec::Capsules { color, .. }
            | TextureSpec::Cross { color, .. }
            | TextureSpec::Centre { color } => color,
            TextureSpec::EndGrain { wood, .. } => wood,
            TextureSpec::Deadwood { color, years, .. } => weathered(color, years),
            TextureSpec::Blade { base, tip, .. } => mix3(base, tip, 0.5),
            TextureSpec::Cards(ref atlas) => atlas.main_color(),
            TextureSpec::Voxels(ref palette) => palette.main_color(),
        }
    }

    /// Whether the image repeats seamlessly.
    pub fn tiles(&self) -> bool {
        matches!(
            self,
            TextureSpec::Bark { .. }
                | TextureSpec::Deadwood { .. }
                | TextureSpec::Fruit { .. }
                | TextureSpec::Lacquer { .. }
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            TextureSpec::Bark { .. } => "bark",
            TextureSpec::Leaf { .. } => "leaf",
            TextureSpec::Blade { .. } => "blade",
            TextureSpec::Petal { .. } => "petal",
            TextureSpec::Blossom { .. } => "blossom",
            TextureSpec::Fruit { .. } => "fruit",
            TextureSpec::Lacquer { .. } => "lacquer",
            TextureSpec::Tinsel { .. } => "tinsel",
            TextureSpec::Glass { .. } => "glass",
            TextureSpec::Snow { .. } => "snow",
            TextureSpec::Pome { .. } => "pome",
            TextureSpec::Berries { .. } => "berries",
            TextureSpec::Strig { .. } => "strig",
            TextureSpec::Raceme { .. } => "raceme",
            TextureSpec::Candle { .. } => "candle",
            TextureSpec::Umbel { .. } => "umbel",
            TextureSpec::Pods { .. } => "pods",
            TextureSpec::Drupes { .. } => "drupes",
            TextureSpec::Capsules { .. } => "capsules",
            TextureSpec::Cross { .. } => "cross",
            TextureSpec::Centre { .. } => "centre",
            TextureSpec::EndGrain { .. } => "end-grain",
            TextureSpec::Deadwood { .. } => "deadwood",
            TextureSpec::Cards(_) => "cards",
            TextureSpec::Voxels(_) => "voxels",
        }
    }
}

/// What the look of a part adds to its picture, over what the [`TextureSpec`] draws.
/// The default adds nothing: the picture is then exactly the one [`render`] gives,
/// which is what keeps plants from before this existed as they were.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// The colour the part turns to towards its far end: the tip of a leaf, blade or
    /// petal, the rim of a blossom or flower centre, the far end of a fruit. Bark has
    /// no far end in its picture; it changes colour along the plant instead.
    pub tint: Rgb,
    /// How much of `tint` the far end takes, 0 to 1.
    pub amount: f32,
    /// The share of the part the change runs over, counted back from the far end.
    pub reach: f32,
    /// Cells between the veins of a leaf, about this many along its length; 0 draws
    /// none.
    pub cells: f32,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            tint: [1.0, 1.0, 1.0],
            amount: 0.0,
            reach: 0.7,
            cells: 0.0,
        }
    }
}

impl Paint {
    /// Whether it leaves the picture as the spec draws it.
    pub fn is_plain(&self) -> bool {
        self.amount <= 0.0 && self.cells <= 0.0
    }
}

/// A rendered texture: sRGB colour with alpha, and a tangent-space normal map
/// (OpenGL / glTF convention, green up). The alpha of the normal map is 255, or the veins
/// of a leaf's underside, see [`TextureSpec::veined_below`].
#[derive(Clone, Debug)]
pub struct TextureData {
    pub size: u32,
    pub rgba: Vec<u8>,
    pub normal: Vec<u8>,
    pub masked: bool,
    pub tiles: bool,
    /// The picture drawn again at half the size, a quarter and so on, for one drawn
    /// in strokes finer than the texels of those sizes ([`LeafShape::fine`]). The
    /// average of a fir's needles and the gaps between them is a grey that the
    /// cut-off turns into speckle; drawn small, a shoot is the band its needles
    /// fill. Empty for every other picture, whose levels are averaged
    /// ([`mip_chain`]).
    pub levels: Vec<TextureLevel>,
}

/// One smaller level of a [`TextureData`].
#[derive(Clone, Debug)]
pub struct TextureLevel {
    pub size: u32,
    pub rgba: Vec<u8>,
    pub normal: Vec<u8>,
}

/// The smallest level that is drawn; those under it are averaged.
const DRAWN_LEVEL: u32 = 32;

struct Texel {
    color: Rgb,
    alpha: f32,
    height: f32,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(crate) fn mix3(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

fn scale3(a: Rgb, s: f32) -> Rgb {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance from `p` to the segment `a b`, and how far along it the closest point is.
fn segment(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((p - (a + ab * t)).length(), t)
}

pub fn render(spec: &TextureSpec, size: u32) -> TextureData {
    render_with(spec, &Paint::default(), size)
}

/// The texture of `spec` with `paint` over it.
pub fn render_with(spec: &TextureSpec, paint: &Paint, size: u32) -> TextureData {
    // An atlas holds many pictures, so it is drawn larger than a single one.
    if let TextureSpec::Cards(atlas) = spec {
        return atlas.render((size.min(512) * 4).max(512));
    }
    // A palette is a square of each colour, as large as they need.
    if let TextureSpec::Voxels(palette) = spec {
        return palette.render();
    }
    let size = (size.clamp(16, 2048) * spec.detail()).min(2048);
    let (rgba, normal) = draw(spec, paint, size);
    let mut levels = Vec::new();
    if spec.detail() > 1 {
        let mut size = size / 2;
        while size >= DRAWN_LEVEL {
            let (rgba, normal) = draw(spec, paint, size);
            levels.push(TextureLevel { size, rgba, normal });
            size /= 2;
        }
    }
    TextureData {
        size,
        rgba,
        normal,
        masked: spec.masked(),
        tiles: spec.tiles(),
        levels,
    }
}

/// The colour and the normal map of `spec` at exactly `size` texels.
fn draw(spec: &TextureSpec, paint: &Paint, size: u32) -> (Vec<u8>, Vec<u8>) {
    let n = (size * size) as usize;
    let inv = 1.0 / size as f32;
    let mut texels = vec![([0u8; 4], 0f32); n];
    each_texel(&mut texels, size, |uv| {
        let texel = shade(spec, paint, uv, inv);
        let [r, g, b] = texel.color;
        let color = [r, g, b, texel.alpha].map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        (color, texel.height)
    });
    let rgba = texels.iter().flat_map(|t| t.0).collect();
    let heights: Vec<f32> = texels.iter().map(|t| t.1).collect();
    let tiles = spec.tiles();
    let strength = match spec {
        TextureSpec::Bark { .. } | TextureSpec::Deadwood { .. } => 5.0,
        TextureSpec::Centre { .. } => 3.0,
        TextureSpec::Drupes { .. } | TextureSpec::Capsules { .. } => 1.2,
        _ => 1.6,
    };
    let mut normal = normal_map(&heights, size, tiles, strength);
    if spec.veined_below() {
        let below = match spec {
            TextureSpec::Leaf {
                shape: LeafShape::Digitate,
                ..
            } => bramble_below,
            TextureSpec::Leaf {
                shape: LeafShape::Crenate,
                ..
            } => spindle_below,
            TextureSpec::Leaf {
                shape: LeafShape::Lobed,
                ..
            } => lobed_below,
            TextureSpec::Leaf {
                shape: LeafShape::Serrate,
                ..
            } => apple_below,
            TextureSpec::Leaf {
                shape: LeafShape::FiveLobed,
                ..
            } => maple_below,
            TextureSpec::Leaf {
                shape: LeafShape::DoubleSerrate,
                ..
            } => cherry_below,
            TextureSpec::Leaf {
                shape: LeafShape::PinnatePointed,
                ..
            } => ash_below,
            TextureSpec::Leaf {
                shape: LeafShape::PinnateNarrow,
                ..
            } => rowan_below,
            TextureSpec::Leaf {
                shape: LeafShape::PinnateRound,
                ..
            } => locust_below,
            TextureSpec::Leaf {
                shape: LeafShape::PalmateCompound,
                ..
            } => palm_below,
            _ => currant_below,
        };
        let mut veins = vec![0u8; n];
        each_texel(&mut veins, size, |uv| {
            (below(uv).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        });
        for (alpha, vein) in normal.iter_mut().skip(3).step_by(4).zip(veins) {
            *alpha = vein;
        }
    }
    (rgba, normal)
}

/// How many rows of a picture a thread draws at a time.
const ROWS: usize = 8;
/// Pictures up to this size are drawn on one thread: starting others would take longer.
const ALONE: u32 = 32;

thread_local! {
    /// The most threads a picture asked for on this thread is drawn on, see [`on_threads`].
    static THREADS: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}

/// Runs `work` with every picture it draws on this thread drawn on at most `threads`
/// threads, the calling one among them. Without it a picture takes every core, which
/// suits a tool that has nothing else to do. A program that already grows plants on
/// several threads, or draws frames meanwhile, passes 1. Growing a plant's voxel level
/// draws pictures too, so call [`generate`](crate::plant::generate) inside `work` as
/// well. The pictures are the same on any number of threads.
///
/// ```
/// use verdant_plants::{
///     plant::{PlantKind, PlantSpec, generate},
///     texture::{on_threads, render_with},
/// };
///
/// let spec = PlantSpec::preset(PlantKind::Grass, 0, 1);
/// let pictures: Vec<_> = on_threads(1, || {
///     let plant = generate(&spec);
///     let materials = plant.parts.iter().map(|part| &part.material);
///     materials
///         .map(|m| render_with(&m.texture, &m.paint(), 64))
///         .collect()
/// });
/// # assert!(!pictures.is_empty());
/// ```
pub fn on_threads<R>(threads: usize, work: impl FnOnce() -> R) -> R {
    /// Puts the number back, also when `work` panics.
    struct Before(usize);
    impl Drop for Before {
        fn drop(&mut self) {
            THREADS.set(self.0);
        }
    }
    let _before = Before(THREADS.replace(threads.max(1)));
    work()
}

/// Sets every texel of a picture of `size` to what `draw` gives for the middle of it, on
/// as many threads as the machine has cores or [`on_threads`] allows. No texel depends on
/// another, so the picture is the same on any number of them. Where there are no threads
/// (in a browser) the calling one draws it all.
fn each_texel<T: Send>(out: &mut [T], size: u32, draw: impl Fn(Vec2) -> T + Sync) {
    let inv = 1.0 / size as f32;
    let rows = std::sync::Mutex::new(out.chunks_mut(ROWS * size as usize).enumerate());
    let work = || {
        loop {
            let next = rows.lock().map(|mut rows| rows.next());
            let Ok(Some((block, texels))) = next else {
                break;
            };
            for (i, texel) in texels.iter_mut().enumerate() {
                let (x, y) = (i % size as usize, block * ROWS + i / size as usize);
                *texel = draw(Vec2::new((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv));
            }
        }
    };
    let most = THREADS.get();
    let others = if size <= ALONE || most == 1 {
        0
    } else {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let blocks = (size as usize).div_ceil(ROWS);
        cores.min(blocks).min(most) - 1
    };
    std::thread::scope(|scope| {
        for _ in 0..others {
            // One that does not start leaves its rows to the rest.
            let _ = std::thread::Builder::new().spawn_scoped(scope, work);
        }
        work();
    });
}

fn normal_map(heights: &[f32], size: u32, wrap: bool, strength: f32) -> Vec<u8> {
    let s = size as i32;
    let at = |x: i32, y: i32| -> f32 {
        let (x, y) = if wrap {
            (x.rem_euclid(s), y.rem_euclid(s))
        } else {
            (x.clamp(0, s - 1), y.clamp(0, s - 1))
        };
        heights[(y * s + x) as usize]
    };
    // Slopes are measured per texture, not per texel, so the result looks the same at
    // every resolution.
    let scale = strength * size as f32 / 256.0;
    let mut out = vec![0u8; heights.len() * 4];
    for y in 0..s {
        for x in 0..s {
            let dx = (at(x + 1, y) - at(x - 1, y)) * scale;
            let dy = (at(x, y + 1) - at(x, y - 1)) * scale;
            let len = (dx * dx + dy * dy + 1.0).sqrt();
            let n = [-dx / len, dy / len, 1.0 / len];
            let i = ((y * s + x) * 4) as usize;
            for c in 0..3 {
                out[i + c] = ((n[c] * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            }
            out[i + 3] = 255;
        }
    }
    out
}

fn shade(spec: &TextureSpec, paint: &Paint, uv: Vec2, texel: f32) -> Texel {
    let mut out = shade_plain(spec, paint.cells, uv, texel);
    if paint.amount > 0.0
        && let Some((along, plain)) = far_end(spec, uv)
    {
        let reach = paint.reach.clamp(0.05, 1.0);
        let k = paint.amount.min(1.0) * smoothstep(1.0 - reach, 1.0, along);
        // The new colour keeps the light and dark of what it covers: veins, streaks
        // and mottling stay readable.
        let light = (luma(out.color) / luma(plain).max(0.02)).clamp(0.55, 1.5);
        out.color = mix3(out.color, scale3(paint.tint, light), k);
    }
    out
}

fn luma(c: Rgb) -> f32 {
    0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2]
}

/// How far `uv` is towards the far end of the part `spec` draws, 0 to 1, and the
/// colour the spec gives that place before any detail. `None` for bark, which tiles.
fn far_end(spec: &TextureSpec, uv: Vec2) -> Option<(f32, Rgb)> {
    let rim = |reach: f32| ((uv - Vec2::splat(0.5)).length() / reach).min(1.0);
    match *spec {
        // The cards' picture has its gradients drawn in already.
        TextureSpec::Bark { .. }
        | TextureSpec::Deadwood { .. }
        | TextureSpec::EndGrain { .. }
        | TextureSpec::Lacquer { .. }
        | TextureSpec::Tinsel { .. }
        | TextureSpec::Glass { .. }
        | TextureSpec::Snow { .. }
        | TextureSpec::Cards(_)
        | TextureSpec::Voxels(_) => None,
        TextureSpec::Leaf { color, .. } => Some((1.0 - uv.y, color)),
        TextureSpec::Blade { base, tip, .. } => {
            let t = 1.0 - uv.y;
            Some((t, mix3(base, tip, smoothstep(0.0, 1.0, t))))
        }
        TextureSpec::Petal { color, .. } => Some((1.0 - uv.y, color)),
        TextureSpec::Blossom { color, .. }
        | TextureSpec::Cross { color, .. }
        | TextureSpec::Umbel { color, .. }
        | TextureSpec::Berries { color, .. } => Some((rim(0.47), color)),
        TextureSpec::Fruit { color, .. }
        | TextureSpec::Pome { color, .. }
        | TextureSpec::Strig { color, .. }
        | TextureSpec::Raceme { color, .. }
        | TextureSpec::Candle { color, .. }
        | TextureSpec::Pods { color, .. }
        | TextureSpec::Drupes { color, .. }
        | TextureSpec::Capsules { color, .. } => Some((uv.y, color)),
        TextureSpec::Centre { color } => Some((rim(0.5), color)),
    }
}

fn shade_plain(spec: &TextureSpec, cells: f32, uv: Vec2, texel: f32) -> Texel {
    match *spec {
        TextureSpec::Bark {
            style,
            color,
            seed,
            youth,
        } => bark(style, color, seed, youth, uv),
        TextureSpec::EndGrain {
            wood,
            bark,
            seed,
            years,
        } => end_grain(wood, bark, seed, years, uv),
        TextureSpec::Deadwood {
            style,
            color,
            seed,
            years,
        } => deadwood(style, color, seed, years, uv),
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Needle && spray <= 1 => needle(color, accent, cells, uv, texel),
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Tuft && spray <= 1 => tuft_texel(color, accent, cells, uv, texel),
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Comb && spray <= 1 => comb_texel(color, accent, cells, uv, texel),
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Rosettes && spray <= 1 => {
            rosette_texel(color, accent, cells, uv, texel)
        }
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Brush && spray <= 1 => {
            brush_texel(color, accent, cells, uv, texel)
        }
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } if shape == LeafShape::Whorls && spray <= 1 => {
            whorl_texel(color, accent, cells, uv, texel)
        }
        TextureSpec::Leaf {
            shape,
            color,
            accent,
            spray,
        } => leaf(shape, color, accent, spray, cells, uv, texel),
        TextureSpec::Blade { base, tip, dry } => blade(base, tip, dry, uv),
        TextureSpec::Petal {
            color,
            inner,
            pointed,
        } => petal(color, inner, pointed, uv, texel),
        TextureSpec::Blossom {
            color,
            centre,
            petals,
            florets,
            notch,
            blush,
        } if florets > 1 => corymb(color, centre, petals, florets, (notch, blush), uv, texel),
        TextureSpec::Blossom {
            color,
            centre,
            petals,
            notch,
            ..
        } if notch > 0.0 => open_rose(color, centre, petals, notch, uv, texel),
        TextureSpec::Blossom {
            color,
            centre,
            petals,
            ..
        } => blossom(color, centre, petals, uv, texel),
        TextureSpec::Fruit { color, blush } => fruit(color, blush, uv),
        TextureSpec::Lacquer { color } => Texel {
            color,
            alpha: 1.0,
            height: 0.5,
        },
        TextureSpec::Tinsel { color } => tinsel(color, uv, texel),
        TextureSpec::Glass { color } => glass_ball(color, uv),
        TextureSpec::Snow {
            color,
            shape,
            spray,
        } => {
            // The needles are looked at out of focus: a heap has the outline of the
            // spray, not of each needle in it.
            let blur = texel.max(SNOW_BLUR);
            let needles = |at: Vec2| leaf(shape, color, color, spray, cells, at, blur).alpha;
            snow(color, snow_cover(needles, uv, texel), uv)
        }
        TextureSpec::Pome { color, blush } => pome(color, blush, uv),
        TextureSpec::Drupes { color, blush } => drupes(color, blush, uv),
        TextureSpec::Capsules { color, blush } => capsules(color, blush, uv),
        TextureSpec::Cross { color, centre } => cross(color, centre, uv, texel),
        TextureSpec::Berries {
            color,
            blush,
            count,
        } => berries(color, blush, count, uv, texel),
        TextureSpec::Strig {
            color,
            blush,
            count,
            long,
            petals,
        } => strig(color, blush, (count, long, petals), uv, texel),
        TextureSpec::Raceme {
            color,
            blotch,
            count,
            long,
        } => raceme(color, blotch, (count, long), uv, texel),
        TextureSpec::Candle {
            color,
            blotch,
            count,
            long,
        } => candle(color, blotch, (count, long), uv, texel),
        TextureSpec::Umbel {
            color,
            centre,
            petals,
            count,
            notch,
            blush,
        } => umbel(color, centre, (petals, count), (notch, blush), uv, texel),
        TextureSpec::Pods {
            color,
            blush,
            count,
            long,
        } => pods(color, blush, (count, long), uv, texel),
        TextureSpec::Centre { color } => centre(color, uv),
        // Drawn by `CardAtlas::render`; this is only its colour.
        TextureSpec::Cards(ref atlas) => Texel {
            color: atlas.main_color(),
            alpha: 1.0,
            height: 0.5,
        },
        TextureSpec::Voxels(ref palette) => Texel {
            color: palette.main_color(),
            alpha: 1.0,
            height: 0.5,
        },
    }
}

/// How much wood dead `years` years has greyed in sun and rain, 0 to 1: most of the
/// way within the first year.
fn greyed(years: f32) -> f32 {
    1.0 - (-years.max(0.0) / 0.8).exp()
}

/// How far wood dead `years` years has rotted, 0 to 1: it starts after two years and
/// is far gone after twelve.
fn rotted(years: f32) -> f32 {
    smoothstep(2.0, 12.0, years)
}

/// The colour `color` turns to as wood weathers for `years` years: towards silver
/// grey, keeping a little of what it was.
fn weathered(color: Rgb, years: f32) -> Rgb {
    let silver = scale3([0.6, 0.58, 0.54], 0.55 + 0.9 * luma(color));
    mix3(color, silver, greyed(years) * 0.75)
}

/// Moss on wood: its colour at `fine`, a noise from 0 to 1.
fn moss(fine: f32) -> Rgb {
    mix3([0.2, 0.3, 0.08], [0.42, 0.52, 0.16], fine)
}

/// Rotten wood: its colour at `fine`, a noise from 0 to 1.
fn rot(fine: f32) -> Rgb {
    mix3([0.16, 0.11, 0.07], [0.36, 0.25, 0.15], fine)
}

/// The cut face of a trunk, see [`TextureSpec::EndGrain`].
fn end_grain(wood: Rgb, bark_color: Rgb, seed: u32, years: f32, uv: Vec2) -> Texel {
    let from = (uv - Vec2::splat(0.5)) * 2.0;
    let angle = from.y.atan2(from.x) / std::f32::consts::TAU + 0.5;
    // Rings are not quite round: they wander a little around the face.
    let wobble = noise(Vec2::new(angle, 0.0), (7, 1), seed) - 0.5;
    let r = from.length() * (1.0 + 0.06 * wobble);
    let (grey, rotten) = (greyed(years), rotted(years));
    let mossy = smoothstep(2.0, 8.0, years) * smoothstep(0.55, 0.7, fbm(uv, (6, 6), 3, seed + 61));
    let fine = fbm(Vec2::new(angle, r), (48, 3), 3, seed + 5);
    if r > 0.88 {
        // The bark, rough, and the pale cambium just inside it.
        let edge = smoothstep(0.88, 0.92, r);
        let h = 0.6 + 0.4 * fine * edge;
        let color = mix3(
            mix3(wood, [1.0, 0.95, 0.85], 0.25),
            scale3(bark_color, 0.55 + 0.6 * fine),
            edge,
        );
        let color = mix3(weathered(color, years), moss(fine), mossy);
        return Texel {
            color,
            alpha: 1.0,
            height: h + 0.2 * mossy,
        };
    }
    // Wider rings near the middle, where the tree grew fastest.
    const RINGS: f32 = 22.0;
    let year = (1.0 - (1.0 - r / 0.88).powf(1.3)) * RINGS;
    let late = smoothstep(0.7, 0.95, year.fract());
    // The heartwood is darker than the sapwood around it.
    let heart = 1.0 - smoothstep(0.5, 0.62, r);
    let mut color = mix3(wood, scale3(wood, 0.78), heart * 0.8);
    color = mix3(color, scale3(color, 0.62), late * 0.8);
    let fibre = fbm(uv, (64, 64), 2, seed + 11);
    color = scale3(color, 0.92 + 0.16 * fibre);
    color = weathered(color, years);
    // A few checks run out from the middle, as the wood dried: more, wider and longer
    // the longer it lies.
    let checks = 4 + (years.max(0.0) * 1.5).min(6.0) as usize;
    let mut crack = 0.0f32;
    for k in 0..checks {
        let at = noise(Vec2::new(k as f32 * 0.1, 0.5), (10, 1), seed + 17);
        let reach =
            0.35 + 0.5 * noise(Vec2::new(k as f32 * 0.1, 0.25), (10, 1), seed + 23) + 0.3 * grey;
        let off = ((angle - at + 0.5).rem_euclid(1.0) - 0.5).abs() * std::f32::consts::TAU * r;
        let width = 0.012 * (1.0 + 1.5 * grey) * (1.0 - r / reach).max(0.0);
        crack = crack.max(1.0 - smoothstep(width * 0.3, width, off));
    }
    color = mix3(color, scale3(color, 0.3), crack);
    let mut height = 0.5 - 0.15 * late - 0.4 * crack + 0.05 * fibre;
    // The heart rots first, soft and dark, its edge ragged.
    let ragged = fbm(uv, (9, 9), 3, seed + 67);
    let soft = 1.0 - smoothstep(-0.05, 0.05, r - (0.1 + 0.6 * rotten) * (0.7 + 0.6 * ragged));
    let soft = soft * smoothstep(0.0, 0.15, rotten);
    color = mix3(color, rot(fibre), soft);
    height -= 0.35 * soft;
    color = mix3(
        color,
        moss(fine),
        mossy * smoothstep(0.5, 0.8, r + 0.4 * soft),
    );
    Texel {
        color,
        alpha: 1.0,
        height,
    }
}

/// Bark dead `years` years, see [`TextureSpec::Deadwood`].
fn deadwood(style: BarkStyle, color: Rgb, seed: u32, years: f32, uv: Vec2) -> Texel {
    let living = bark(style, color, seed, 0.0, uv);
    let mut color = weathered(living.color, years);
    let mut height = living.height;
    // The bark comes away in patches, more of them every year, down to grey wood
    // streaked along its grain.
    let peeled = smoothstep(0.8, 8.0, years);
    let patches = fbm(uv, (3, 5), 3, seed + 41);
    let bare = smoothstep(0.78 - 0.45 * peeled, 0.82 - 0.45 * peeled, patches)
        * smoothstep(0.0, 0.1, peeled);
    let grain = fbm(uv, (40, 2), 2, seed + 43);
    let wood = weathered(scale3([0.62, 0.52, 0.4], 0.8 + 0.35 * grain), years);
    color = mix3(color, wood, bare);
    height = mix(height, 0.15 + 0.15 * grain, bare);
    // Moss on what holds water.
    let fine = fbm(uv, (20, 20), 2, seed + 47);
    let mossy = smoothstep(2.0, 10.0, years)
        * smoothstep(
            0.52,
            0.68,
            fbm(uv, (4, 4), 3, seed + 59) + 0.15 * (1.0 - height),
        );
    color = mix3(color, moss(fine), mossy);
    height = mix(height, 0.7 + 0.2 * fine, mossy);
    // Rot darkens it in soft patches.
    let soft = smoothstep(6.0, 20.0, years) * smoothstep(0.55, 0.75, fbm(uv, (5, 3), 3, seed + 71));
    color = mix3(color, rot(fine), soft * 0.8);
    Texel {
        color,
        alpha: 1.0,
        height: height - 0.2 * soft,
    }
}

/// What a bark's own colour is mixed towards on a stem's smooth young skin: the
/// olive brown of a young alder, cherry or poplar.
const SKIN_OLIVE: Rgb = [0.46, 0.42, 0.25];
/// The grey of a young elm's skin.
const SKIN_GREY: Rgb = [0.4, 0.4, 0.36];
/// The silver grey of a young fir's skin, and the red-brown inside the cracks of its
/// old bark.
const SKIN_SILVER: Rgb = [0.5, 0.52, 0.5];
/// A young larch's: grey-brown.
const SKIN_BROWN: Rgb = [0.37, 0.33, 0.28];
const CHECK_RED: Rgb = [0.34, 0.2, 0.14];
/// Inside the fissures of a larch's bark, and the bark under a flake that has
/// just come off.
const FLAKE_RED: Rgb = [0.33, 0.17, 0.12];
const FLAKE_FRESH: Rgb = [0.56, 0.36, 0.28];
/// A young Douglas fir's skin, ash grey, and the cork that shows in the walls of
/// its old bark's furrows.
const SKIN_ASH: Rgb = [0.4, 0.4, 0.36];
const CORK: Rgb = [0.5, 0.31, 0.16];
/// A juniper's strips where they have weathered, the bark under a strip that has
/// peeled away, and its young skin.
const STRING_GREY: Rgb = [0.5, 0.47, 0.43];
const STRING_RED: Rgb = [0.44, 0.27, 0.19];
const SKIN_RED: Rgb = [0.31, 0.22, 0.17];
/// A hawthorn's young skin, yellowish grey, and the orange-brown bark under a scale
/// that has fallen.
const SKIN_HAW: Rgb = [0.46, 0.44, 0.34];
const HAW_ORANGE: Rgb = [0.56, 0.32, 0.18];
/// An apple's bark where the crust has come off, long ago and just now, and its young skin.
const APPLE_SKIN: Rgb = [0.56, 0.49, 0.44];
const APPLE_BUFF: Rgb = [0.6, 0.45, 0.31];
const SKIN_APPLE: Rgb = [0.37, 0.33, 0.3];
/// The smooth young skin of a cherry.
const SKIN_CHERRY: Rgb = [0.3, 0.22, 0.19];
/// The cork of a cherry's welts.
const CHERRY_RUST: Rgb = [0.4, 0.2, 0.1];
/// The lichen on an old cherry's bark.
const CHERRY_LICHEN: Rgb = [0.52, 0.53, 0.47];
/// A sugar maple's, smooth and grey-brown.
const SKIN_MAPLE: Rgb = [0.4, 0.37, 0.33];
/// The bark of a currant under its papery skin.
const PAPER_BROWN: Rgb = [0.33, 0.22, 0.15];
/// The pale cork of a lenticel.
const LENTICEL: Rgb = [0.78, 0.66, 0.46];
/// Lenticels across a tile and along it: two in five cells of this net have none.
const LENTICELS: (i32, i32) = (10, 26);

/// A stem's smooth young skin before its bark forms: its height, its shade, and how
/// much of the texel is a lenticel. The skin is glossy and nearly even, with faint
/// streaks along the stem. Lenticels are short pale dashes across it, raised a
/// little, each somewhere in its own cell of a net.
fn young_skin(seed: u32, uv: Vec2) -> (f32, f32, f32) {
    let mottle = fbm(uv, (4, 3), 3, seed + 61);
    let streak = fbm(uv, (30, 3), 2, seed + 62);
    let at = Vec2::new(uv.x * LENTICELS.0 as f32, uv.y * LENTICELS.1 as f32);
    let cell = at.floor();
    let own = |k: u32| noise(cell, LENTICELS, seed + 63 + k);
    let centre = Vec2::new(0.25 + 0.5 * own(0), 0.25 + 0.5 * own(1));
    let half = Vec2::new(0.14 + 0.2 * own(2), 0.08 + 0.05 * own(3));
    let d = (at - cell - centre) / half;
    let present = if own(4) > 0.4 { 1.0 } else { 0.0 };
    let lenticel = present * (1.0 - smoothstep(0.55, 1.0, d.length()));
    (
        0.5 + 0.1 * mottle + 0.06 * streak + 0.34 * lenticel,
        0.86 + 0.2 * mottle + 0.1 * streak,
        lenticel,
    )
}

/// The skin of a spindle's twig, as [`young_skin`]: smooth and green, with a thin broken line
/// of cork along each of the four edges of the twig in place of lenticels.
fn square_skin(seed: u32, uv: Vec2) -> (f32, f32, f32) {
    let mottle = fbm(uv, (4, 3), 3, seed + 61);
    let speck = fbm(uv, (40, 40), 2, seed + 62);
    let edge = (uv.x * 4.0 - (uv.x * 4.0).round()).abs();
    let whole = fbm(
        Vec2::new((uv.x * 4.0).round() * 0.25, uv.y),
        (4, 5),
        2,
        seed + 63,
    );
    let wide = 0.07 * smoothstep(0.3, 0.5, whole) * (0.7 + 0.6 * speck);
    let cork = 1.0 - smoothstep(wide * 0.6, wide + 0.02, edge);
    (
        0.4 + 0.08 * mottle + 0.45 * cork,
        0.84 + 0.2 * mottle + 0.12 * speck,
        cork,
    )
}

/// The black marks a birch's limbs leave on its stem: two in three cells of this net have
/// one. A tile of bark is three times as high on the stem as it is wide.
const CHEVRONS: (i32, i32) = (2, 3);

/// How far `uv` lies on such a mark: two arms that fall away from the scar of the limb, as
/// a moustache does, thick in the middle and drawn out to points.
fn chevron(uv: Vec2, seed: u32) -> f32 {
    let at = Vec2::new(uv.x * CHEVRONS.0 as f32, uv.y * CHEVRONS.1 as f32);
    let cell = at.floor();
    let own = |k: u32| noise(cell, CHEVRONS, seed + 41 + k);
    if own(0) < 0.36 {
        return 0.0;
    }
    let half = 0.2 + 0.2 * own(1);
    let centre = Vec2::new(
        0.5 + (0.48 - half) * (2.0 * own(2) - 1.0),
        0.45 + 0.25 * own(3),
    );
    let ragged = 0.03 * (fbm(uv, (16, 40), 2, seed + 45) - 0.5);
    let d = at - cell - centre;
    let out = d.x.abs() / half;
    // The arms fall by a third to a half of their length on the stem.
    let arm = d.y + half * (0.24 + 0.14 * own(4)) * out.powf(1.3) + ragged;
    let thick = 0.05 * (1.0 - out).max(0.0).powf(0.7);
    let arms = smoothstep(0.012, -0.012, arm.abs() - thick) * smoothstep(1.0, 0.94, out);
    let scar = Vec2::new(d.x / 0.1, (d.y + ragged) / 0.055).length();
    arms.max(smoothstep(1.1, 0.9, scar))
}

/// The foot of an old birch's stem, `old` of the way to all cork: dark, cleft cork from the
/// ground up, which ends in tongues and islands under the white. The top of the tile is
/// white bark and goes on into the tile of [`BarkStyle::Birch`] above it.
fn birch_foot(white: Rgb, height: f32, seed: u32, old: f32, uv: Vec2) -> Texel {
    let cork = bark(BarkStyle::Cleft, BIRCH_CORK, seed + 71, 0.0, uv);
    let tongues = fbm(uv, (5, 3), 3, seed + 72);
    let ragged = fbm(uv, (18, 30), 2, seed + 73);
    let up = uv.y + 1.3 * (tongues - 0.5) + 0.16 * (ragged - 0.5);
    let line = 0.75 * old;
    // Scraps of the white skin stay on the cork, fewer towards the ground.
    let scraps = fbm(uv, (9, 5), 3, seed + 74) + 0.2 * (ragged - 0.5) + 0.12 * uv.y;
    let share = smoothstep(line + 0.04, line - 0.04, up)
        * smoothstep(0.69, 0.66, scraps)
        * smoothstep(0.93, 0.86, uv.y + 0.1 * (ragged - 0.5));
    Texel {
        color: mix3(white, cork.color, share),
        alpha: 1.0,
        height: mix(height, 0.75 * cork.height, share),
    }
}

fn bark(style: BarkStyle, color: Rgb, seed: u32, youth: f32, uv: Vec2) -> Texel {
    let fine = fbm(uv, (24, 24), 3, seed + 7);
    // How far the texel is bark that a flake has just come off (`BarkStyle::Flaked`), or a
    // welt of cork (`BarkStyle::Welted`).
    let mut fresh = 0.0;
    // How far it is the wall of a furrow in cork (`BarkStyle::Corky`).
    let mut cork = 0.0;
    // How green it has stayed, in a furrow of a cane (`BarkStyle::Angled`), how buff the
    // skin is that lost its crust (`BarkStyle::Crusted`), or how thick the lichen lies
    // (`BarkStyle::Welted`).
    let mut green = 0.0;
    // How far it is a line of cork (`BarkStyle::Winged`).
    let mut wing = 0.0;
    let (height, shade) = match style {
        BarkStyle::Furrowed => {
            let n = fbm(uv, (7, 2), 4, seed);
            let ridge = 1.0 - (2.0 * n - 1.0).abs();
            let h = ridge.powf(1.6) * 0.85 + fine * 0.15;
            (h, 0.35 + 0.9 * h)
        }
        BarkStyle::Smooth => {
            let n = fbm(uv, (5, 3), 3, seed);
            (n * 0.3 + fine * 0.1, 0.8 + 0.35 * n)
        }
        BarkStyle::Lenticelled => {
            // The smooth skin, and where a field drawn out across the stem is high a
            // short line of cork: a low welt, darker than the skin, with a pale lip.
            let n = fbm(uv, (5, 3), 3, seed);
            let field = fbm(uv, (11, 320), 2, seed + 181);
            let mark = smoothstep(0.685, 0.725, field);
            let lip = mark * (1.0 - smoothstep(0.725, 0.775, field));
            (
                (n * 0.3 + fine * 0.1 + 0.07 * mark).clamp(0.0, 1.0),
                (0.86 + 0.3 * n) * (1.0 - 0.24 * mark) * (1.0 + 0.22 * lip),
            )
        }
        BarkStyle::Birch | BarkStyle::BirchFoot => {
            // White skin that comes off in thin bands round the stem.
            let band = fbm(uv, (2, 34), 3, seed + 5);
            let chalk = fbm(uv, (3, 4), 3, seed + 6);
            // Lenticels are thin dark lines across it, most of them in belts.
            let belt = fbm(uv, (2, 9), 2, seed + 8);
            let field = fbm(uv, (6, 170), 2, seed + 9);
            let line = smoothstep(0.7, 0.76, field + 0.22 * (belt - 0.5));
            let mark = chevron(uv, seed);
            // Black cork breaks through in patches wider than high.
            let ragged = fbm(uv, (14, 40), 3, seed + 32);
            let patch = fbm(uv, (3, 6), 3, seed + 31) + 0.16 * (ragged - 0.5);
            let patch = smoothstep(0.7, 0.735, patch);
            let dark = mark.max(patch);
            let rough = 0.12 + 0.3 * ragged;
            (
                mix(0.86 + 0.1 * band - 0.25 * line, rough, dark),
                mix(
                    (0.86 + 0.12 * band + 0.1 * chalk) * (1.0 - 0.52 * line),
                    0.1 + 0.16 * ragged,
                    dark,
                ),
            )
        }
        BarkStyle::Ringed => {
            let wobble = 0.04 * (noise(Vec2::new(uv.x * 6.0, 0.0), (6, 1), seed) - 0.5);
            let ring = ((uv.y + wobble) * 6.0).rem_euclid(1.0);
            let fibre = fbm(uv, (40, 3), 2, seed + 3);
            let h = ring.powf(0.6) * 0.8 + fibre * 0.2;
            (h, 0.5 + 0.6 * h)
        }
        BarkStyle::Scaly => {
            let n = fbm(uv, (5, 9), 3, seed);
            let plate = smoothstep(0.0, 0.22, (2.0 * n - 1.0).abs());
            let h = plate * 0.8 + fine * 0.2;
            (h, 0.35 + 0.8 * h)
        }
        BarkStyle::Scales => {
            // Rows of scales, every other row half a scale along, each lying over the
            // top of the row after it like tiles on a roof.
            const COLUMNS: i32 = 5;
            const ROWS: i32 = 8;
            let p = Vec2::new(uv.x * COLUMNS as f32, uv.y * ROWS as f32);
            let row = p.y.floor();
            let mut found = (0.0f32, 0.5f32);
            for above in [1.0f32, 0.0] {
                let r = row - above;
                let shift = if (r as i32).rem_euclid(2) == 1 {
                    0.5
                } else {
                    0.0
                };
                let column = (p.x - shift).floor();
                let dx = p.x - shift - column - 0.5;
                let dy = p.y - r;
                let e = (dx / 0.58).powi(2) + (dy / 2.1).powi(2);
                if e < 1.0 {
                    // Thickest towards its free end, with a keel down the middle.
                    let body = (0.3 + 0.7 * dy / 2.1) * (1.0 - smoothstep(0.55, 1.0, e));
                    let keel = 0.12 * (1.0 - smoothstep(0.0, 0.12, dx.abs()));
                    let own = noise(Vec2::new(column, r), (COLUMNS, ROWS), seed + 5);
                    found = (body + keel, own);
                    break;
                }
            }
            let h = found.0.min(1.0) * 0.88 + fine * 0.12;
            (h, (0.32 + 0.8 * h) * (0.85 + 0.3 * found.1))
        }
        BarkStyle::Striped => {
            let wobble = 0.22 * (fbm(uv, (2, 3), 3, seed) - 0.5);
            // Dark stripes a third as wide as the light ones between them.
            let band = smoothstep(
                -0.25,
                0.25,
                (std::f32::consts::TAU * (uv.x * 5.0 + wobble)).sin() + 0.5,
            );
            let fibre = fbm(uv, (36, 3), 2, seed + 3);
            (
                band * 0.6 + fibre * 0.25 + fine * 0.15,
                mix(0.38, 1.08, band) * (0.9 + 0.2 * fibre),
            )
        }
        BarkStyle::Angled => {
            let edge = 0.5 + 0.5 * (std::f32::consts::TAU * uv.x * 5.0).cos();
            let fibre = fbm(uv, (40, 2), 2, seed + 3);
            let cloud = fbm(uv, (5, 3), 3, seed + 9);
            green = (1.0 - smoothstep(0.1, 0.75, edge)) * smoothstep(0.35, 0.65, cloud);
            (
                edge * 0.7 + fibre * 0.2 + fine * 0.05,
                mix(0.72, 1.08, edge) * (0.88 + 0.24 * fibre) * (0.9 + 0.2 * cloud),
            )
        }
        BarkStyle::Crystal => {
            // Flat facets, each tilted its own way, with a groove where two meet.
            let (edge, cell, offset) = facets(uv, (4, 6), seed);
            let own = |k: u32| noise(cell, (4, 6), seed + 11 + k);
            let tilt = Vec2::new(own(0) - 0.5, own(1) - 0.5);
            let flat = (0.62 + 0.24 * (own(2) - 0.5) + offset.dot(tilt) * 0.6).clamp(0.45, 1.0);
            let seam = smoothstep(0.0, 0.07, edge);
            let h = (flat * seam).clamp(0.0, 1.0);
            (h, (0.55 + 0.7 * own(3)) * (0.45 + 0.55 * seam))
        }
        BarkStyle::Spiral => {
            let wobble = 0.12 * (fbm(uv, (3, 3), 2, seed) - 0.5);
            let ridge =
                0.5 + 0.5 * (std::f32::consts::TAU * (uv.x * 3.0 + uv.y * 2.0 + wobble)).cos();
            let h = ridge.powf(1.4) * 0.85 + fine * 0.15;
            (h, 0.38 + 0.82 * h)
        }
        BarkStyle::Wrinkled => {
            // Creases across the stem where the skin has not kept up with its growth:
            // many fine ones, a few long folds, and a dark scar here and there.
            let drift = 0.05 * (fbm(uv, (3, 4), 2, seed + 13) - 0.5);
            let across = Vec2::new(uv.x, uv.y + drift);
            let lines = fbm(across, (3, 56), 3, seed);
            let wrinkle = 1.0 - smoothstep(0.0, 0.14, (2.0 * lines - 1.0).abs());
            let fold = smoothstep(0.64, 0.7, fbm(across, (2, 16), 3, seed + 31));
            let scar = smoothstep(0.78, 0.83, fbm(uv, (10, 14), 3, seed + 57));
            let mottle = fbm(uv, (4, 5), 3, seed + 3);
            let h = (0.8 - 0.14 * wrinkle - 0.2 * fold - 0.35 * scar + 0.06 * fine).clamp(0.0, 1.0);
            (
                h,
                (0.92 + 0.2 * mottle)
                    * (1.0 - 0.16 * wrinkle)
                    * (1.0 - 0.22 * fold)
                    * (1.0 - 0.45 * scar),
            )
        }
        BarkStyle::Plated | BarkStyle::Cleft => {
            // Fissures wander up the stem and now and then run into each other, and
            // the ridges between them are cracked across into plates. A plate is one
            // cell of a net stretched along the stem, with a ragged edge: it has its
            // own shade and thickness and stands off the stem at one end, like a
            // scale that has begun to lift. An oak's fissures are closer, wider and run
            // on for longer, and its plates are shorter.
            let (net, runs, gape) = match style {
                BarkStyle::Cleft => ((22, 8), (15, 2), 0.24),
                _ => ((20, 6), (11, 3), 0.15),
            };
            let bend = Vec2::new(
                fbm(uv, (5, 4), 3, seed + 21) - 0.5,
                fbm(uv, (4, 6), 3, seed + 22) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (26, 20), 2, seed + 23) - 0.5,
                fbm(uv, (20, 26), 2, seed + 24) - 0.5,
            );
            let at = uv + bend * 0.06 + ragged * 0.014;
            let (edge, cell, within) = facets(at, net, seed);
            let own = |k: u32| noise(cell, net, seed + 11 + k);
            let run = fbm(at, runs, 3, seed + 31);
            let fissure = smoothstep(0.0, gape, (2.0 * run - 1.0).abs());
            // Some plates part from their neighbours by a hairline, some by a gap.
            let crack = smoothstep(0.0, 0.04 + 0.1 * own(3), edge);
            let grain = fbm(uv, (72, 10), 3, seed + 17);
            let pits = fbm(uv, (48, 48), 2, seed + 19);
            let lift = within.y * (own(1) - 0.3) * 0.7;
            let plate = 0.48 + 0.26 * own(0) + lift + 0.18 * grain + 0.1 * pits + 0.06 * fine;
            let h = (plate * (0.15 + 0.85 * fissure) * (0.3 + 0.7 * crack)).clamp(0.0, 1.0);
            (
                h,
                (0.42 + 0.8 * h)
                    * (0.8 + 0.4 * own(2))
                    * (0.86 + 0.28 * grain)
                    * (0.9 + 0.2 * pits),
            )
        }
        BarkStyle::Netted => {
            // Two families of ridges lean across the stem, one to each side and
            // one twice as steeply as the other, and both wander. Where they meet
            // they run together, and what neither covers is a furrow: a deep lens
            // between two ridges that part and join again. The ridges are flat
            // on top, fibrous along their length and ragged at the edge.
            const RIDGES: f32 = 8.0;
            let wander = |k: u32| fbm(uv, (3, 4), 3, seed + k) - 0.5;
            let ragged = fbm(uv, (26, 16), 2, seed + 43) - 0.5;
            let wave = |x: f32| 1.0 - (2.0 * (x - x.floor()) - 1.0).abs();
            let one = wave(uv.x * RIDGES + 2.0 * uv.y + 1.5 * wander(41) + 0.2 * ragged);
            let other = wave(uv.x * RIDGES - uv.y + 1.5 * wander(42) + 0.2 * ragged + 0.37);
            let ridge = smoothstep(0.3, 0.66, one.max(other));
            // Cracks along a ridge split its top into strips.
            let split = fbm(uv, (28, 4), 3, seed + 47);
            let crack = smoothstep(0.0, 0.14, (2.0 * split - 1.0).abs());
            let grain = fbm(uv, (72, 9), 3, seed + 17);
            let lumps = fbm(uv, (9, 5), 3, seed + 19);
            let top = (0.5 + 0.24 * lumps + 0.26 * grain) * (0.55 + 0.45 * crack);
            let h = (ridge * top + 0.06 * fine).clamp(0.0, 1.0);
            (h, (0.3 + 0.95 * h) * (0.82 + 0.36 * grain))
        }
        BarkStyle::Braided => {
            // Two families of ridges, one leaning to each side, a little steeper to one
            // than to the other. Both wander, and the higher of the two lies on top.
            const RIDGES: f32 = 11.0;
            const FLAKES: f32 = 7.0;
            let wander = |k: u32| fbm(uv, (3, 3), 3, seed + k) - 0.5;
            let ragged = fbm(uv, (34, 22), 3, seed + 193) - 0.5;
            let family = |lean: f32, k: u32| {
                let across = uv.x * RIDGES + lean * uv.y + 2.2 * wander(k) + 0.34 * ragged;
                let index = across.floor().rem_euclid(RIDGES);
                let wave = 1.0 - (2.0 * (across - across.floor()) - 1.0).abs();
                // A ridge swells and dwindles along its length.
                let own = Vec2::new((index + 0.5) / RIDGES, uv.y);
                let wide = fbm(own, (RIDGES as i32, 4), 2, seed + k + 5) - 0.5;
                (wave + 0.5 * wide, index)
            };
            let (one, i) = family(4.0, 194);
            let (other, j) = family(-3.0, 201);
            let (most, index) = if one > other {
                (one, i)
            } else {
                (other, j + 20.0)
            };
            let ridge = smoothstep(0.42, 0.62, most);
            // Broken across into flakes, each ridge at heights of its own.
            let along = uv.y * FLAKES
                + (index * 0.618).fract()
                + 0.9 * fbm(uv, (16, 5), 2, seed + 207)
                + 0.5 * ragged;
            let within = along - along.floor();
            let flake = Vec2::new(index, along.floor().rem_euclid(FLAKES));
            let own = |k: u32| noise(flake, (64, FLAKES as i32), seed + 208 + k);
            let crack = smoothstep(0.0, 0.05 + 0.08 * own(0), within);
            let gone = if own(1) > 0.88 { 1.0 } else { 0.0 };
            let grain = fbm(uv, (80, 12), 3, seed + 17);
            let pits = fbm(uv, (48, 40), 3, seed + 19);
            let top = 0.42 + 0.16 * own(2) + 0.2 * grain + 0.3 * pits - 0.18 * gone;
            let crest = 0.7 + 0.3 * smoothstep(0.55, 0.95, most);
            let h = ridge * top * crest * (0.6 + 0.4 * crack) + 0.05 * fine;
            fresh = ridge * gone * (0.5 + 0.5 * grain);
            (
                h.clamp(0.0, 1.0),
                (0.62 + 0.95 * h) * (0.88 + 0.24 * own(3)) * (0.8 + 0.4 * pits),
            )
        }
        BarkStyle::Crusted => {
            // The crust is the cells of a net with ragged edges, and stands off the skin
            // under it. It holds on in patches taller than wide, whose edges follow the
            // flakes: a flake is there or gone as a whole, but for its broken rim.
            const NET: (i32, i32) = (22, 26);
            let bend = Vec2::new(
                fbm(uv, (6, 7), 3, seed + 221) - 0.5,
                fbm(uv, (6, 7), 3, seed + 222) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (44, 48), 3, seed + 223) - 0.5,
                fbm(uv, (44, 48), 3, seed + 224) - 0.5,
            );
            let at = uv + bend * 0.07 + ragged * 0.034;
            let (edge, cell, within) = facets(at, NET, seed + 225);
            let own = |k: u32| noise(cell, NET, seed + 226 + k);
            let middle = Vec2::new((cell.x + 0.5) / NET.0 as f32, (cell.y + 0.5) / NET.1 as f32);
            let holds = |at: Vec2| fbm(at, (5, 3), 3, seed + 232);
            let crust = 0.7 * holds(middle) + 0.3 * holds(uv) + 0.16 * (own(0) - 0.5);
            let crust = smoothstep(0.455, 0.475, crust + 0.05 * ragged.x);
            let crack = smoothstep(0.0, 0.05 + 0.13 * own(1), edge);
            let grain = fbm(uv, (70, 60), 3, seed + 17);
            let lumps = fbm(uv, (30, 34), 3, seed + 19);
            // It curls off the stem at its lower rim.
            let lift = 0.34 * within.y * (own(2) - 0.2);
            let flake = 0.55 + 0.2 * own(3) + lift + 0.24 * (lumps - 0.5) + 0.16 * (grain - 0.5);
            // The skin swells in slow folds, with a pimple here and there.
            let folds = fbm(uv, (7, 5), 3, seed + 233);
            let pimple = smoothstep(0.66, 0.74, fbm(uv, (60, 72), 2, seed + 234));
            let skin = 0.24 + 0.1 * folds + 0.08 * pimple;
            // The crust throws its shadow on the skin beside it.
            let beside = 1.0 - smoothstep(0.0, 0.1, edge);
            fresh = 1.0 - crust;
            green = smoothstep(0.56, 0.7, fbm(uv, (4, 5), 3, seed + 235));
            let h = mix(skin - 0.06 * beside, flake * (0.2 + 0.8 * crack), crust);
            (
                h.clamp(0.0, 1.0),
                mix(
                    (0.8 + 0.3 * folds) * (1.0 - 0.22 * pimple) * (1.0 - 0.3 * beside),
                    (0.36 + 0.9 * h) * (0.78 + 0.44 * own(4)) * (0.72 + 0.56 * grain),
                    crust,
                ),
            )
        }
        BarkStyle::Welted => {
            // One welt to a cell of a net that is much finer up the stem than round it; in
            // the belts nearly every cell has one, between them one in three.
            const NET: (i32, i32) = (15, 150);
            let at = Vec2::new(uv.x * NET.0 as f32, uv.y * NET.1 as f32);
            let at = at + Vec2::new(0.0, 9.0 * (fbm(uv, (5, 6), 3, seed + 241) - 0.5));
            let row = at.y.floor();
            // Every row starts somewhere else, or the welts would stand in columns.
            let shift = noise(Vec2::new(0.0, row), (1, NET.1), seed + 242);
            let at = Vec2::new(at.x + shift, at.y);
            let cell = at.floor();
            let own = |k: u32| noise(cell, NET, seed + 243 + k);
            let belt = fbm(uv, (2, 20), 2, seed + 249);
            let half = 0.2 + 0.28 * own(0);
            let d = at - cell - Vec2::new(0.5, 0.5 + 0.2 * (own(1) - 0.5));
            let ragged = 0.3 * (fbm(uv, (60, 180), 2, seed + 250) - 0.5);
            let out = (d.x / half).abs();
            let lens = 0.4 * (0.7 + 0.5 * own(2)) * (1.0 - out * out).max(0.0).sqrt();
            let there = smoothstep(0.0, 0.05, own(3) - 0.86 + 2.2 * (belt - 0.42).max(0.0));
            let welt = there * smoothstep(-0.02, 0.12, lens - d.y.abs() + 0.25 * ragged);
            // The mouth of the welt is open: a dark line along its middle.
            let mouth = welt * smoothstep(0.11, 0.03, d.y.abs()) * smoothstep(0.85, 0.6, out);
            // Rough bark, cracked up the stem, has replaced the skin in patches.
            let rough = smoothstep(0.52, 0.64, fbm(uv, (4, 3), 3, seed + 251));
            let grain = fbm(uv, (48, 60), 3, seed + 252);
            let folds = fbm(uv, (5, 3), 3, seed);
            // Lichen lies in crusts with ragged edges.
            let crust = fbm(uv, (8, 44), 3, seed + 253) + 0.3 * ragged;
            let crust = smoothstep(0.61, 0.65, crust + 0.12 * (folds - 0.5)) * (1.0 - welt);
            fresh = welt;
            green = crust * (0.75 + 0.5 * (grain - 0.5));
            let h = 0.34 + 0.16 * folds + 0.1 * fine + 0.3 * rough * (grain - 0.45);
            (
                (h + 0.1 * welt - 0.07 * mouth + 0.04 * crust).clamp(0.0, 1.0),
                (0.78 + 0.34 * folds)
                    * mix(1.0, 0.5 + 0.8 * grain, rough)
                    * (0.86 + 0.28 * fine)
                    * (1.0 - 0.5 * mouth),
            )
        }
        BarkStyle::Shaggy => {
            // A plate is one cell of a net drawn out along the stem. Furrows that wander up
            // the stem cut through the net and make plates of uneven width; across the stem
            // two plates part by a crack, or overlap.
            const NET: (i32, i32) = (13, 3);
            let bend = Vec2::new(
                fbm(uv, (5, 3), 3, seed + 241) - 0.5,
                fbm(uv, (5, 5), 3, seed + 242) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (34, 14), 3, seed + 243) - 0.5,
                fbm(uv, (30, 20), 3, seed + 244) - 0.5,
            );
            let at = uv + Vec2::new(0.075 * bend.x, 0.16 * bend.y) + ragged * 0.03;
            let (edge, cell, within) = facets(at, NET, seed + 245);
            let own = |k: u32| noise(cell, NET, seed + 246 + k);
            let run = fbm(at, (11, 2), 3, seed + 251);
            let furrow = smoothstep(0.0, 0.17, (2.0 * run - 1.0).abs());
            let gap = smoothstep(0.02, 0.1 + 0.16 * own(1), edge);
            let grain = fbm(uv, (80, 7), 3, seed + 17);
            let lumps = fbm(uv, (22, 9), 3, seed + 19);
            // Cracks along a plate, that do not reach its foot.
            let split = fbm(at, (30, 4), 3, seed + 252);
            let split = smoothstep(0.0, 0.1, (2.0 * split - 1.0).abs());
            // One long edge stands off the stem, the other is still fast to it.
            let side = if own(2) > 0.35 { 1.0 } else { -1.0 };
            let lift = 0.62 * side * within.x * (0.35 + 0.65 * own(3));
            let plate = 0.52 + 0.16 * own(0) + lift + 0.2 * (grain - 0.5) + 0.2 * (lumps - 0.5);
            let plate = plate * (0.82 + 0.18 * split) + 0.05 * fine;
            let h = (plate * (0.1 + 0.9 * furrow) * (0.2 + 0.8 * gap)).clamp(0.0, 1.0);
            (
                h,
                (0.34 + 0.95 * h) * (0.84 + 0.32 * own(4)) * (0.8 + 0.4 * grain),
            )
        }
        BarkStyle::Roped => {
            // Two families of thick ridges lean across the stem, one to each side, and
            // both wander. Where two meet they run on as one and part again further
            // up, and what neither covers is a furrow, deep and narrow at its ends.
            // A ridge rises to a rough crest, is split along its length and breaks
            // across into long blocks.
            const RIDGES: f32 = 7.0;
            let wander = |k: u32| fbm(uv, (2, 3), 3, seed + k) - 0.5;
            let ragged = fbm(uv, (30, 18), 3, seed + 83) - 0.5;
            let wave = |x: f32| 1.0 - (2.0 * (x - x.floor()) - 1.0).abs();
            let one = wave(uv.x * RIDGES + uv.y + 1.9 * wander(81) + 0.3 * ragged);
            let other = wave(uv.x * RIDGES - uv.y + 1.9 * wander(82) + 0.3 * ragged + 0.41);
            let most = one.max(other);
            let ridge = smoothstep(0.4, 0.62, most);
            let crest = 0.62 + 0.38 * smoothstep(0.5, 1.0, most);
            let block = fbm(uv, (6, 16), 3, seed + 87);
            let crack = smoothstep(0.0, 0.16, (2.0 * block - 1.0).abs());
            let split = fbm(uv, (26, 4), 3, seed + 85);
            let strip = smoothstep(0.0, 0.14, (2.0 * split - 1.0).abs());
            let grain = fbm(uv, (64, 12), 3, seed + 17);
            let lumps = fbm(uv, (18, 14), 4, seed + 19);
            let top = (0.42 + 0.4 * lumps + 0.18 * grain)
                * crest
                * (0.86 + 0.14 * crack)
                * (0.84 + 0.16 * strip);
            let h = (ridge * top + 0.05 * fine).clamp(0.0, 1.0);
            (h, (0.28 + 1.15 * h) * (0.8 + 0.4 * lumps))
        }
        BarkStyle::Ridged => {
            // Ridges run up the stem side by side, wander together and weave a
            // little past each other. The fissure between two of them widens,
            // pinches shut and opens again, so a ridge runs into its neighbour
            // for a stretch and parts from it.
            const RIDGES: f32 = 13.0;
            const FLAKES: f32 = 5.0;
            let wander = fbm(uv, (3, 2), 3, seed + 71) - 0.5;
            let weave = fbm(uv, (7, 5), 2, seed + 75) - 0.5;
            let ragged = fbm(uv, (36, 20), 2, seed + 73) - 0.5;
            let across = uv.x * RIDGES + 3.0 * wander + 0.9 * weave + 0.45 * ragged;
            let wave = 1.0 - (2.0 * (across - across.floor()) - 1.0).abs();
            let gap = 0.34 * smoothstep(0.25, 0.7, fbm(uv, (9, 3), 3, seed + 72));
            let ridge = smoothstep(gap - 0.05, gap + 0.12, wave);
            // A ridge is cracked across into long flakes, each ridge at its own
            // heights. A flake has its own shade and thickness, stands off the
            // stem at its upper end and breaks off there, with a crack under the
            // next one.
            let index = across.floor().rem_euclid(RIDGES);
            let along = uv.y * FLAKES
                + (index * 0.618).fract()
                + 1.2 * fbm(uv, (20, 3), 2, seed + 74)
                + 0.2 * ragged;
            let within = along - along.floor();
            let flake = Vec2::new(index, along.floor().rem_euclid(FLAKES));
            let own = |k: u32| noise(flake, (RIDGES as i32, FLAKES as i32), seed + 76 + k);
            let crack = smoothstep(0.0, 0.04 + 0.07 * own(2), within);
            let lift = within * (own(1) - 0.25) * 0.5;
            let grain = fbm(uv, (90, 8), 3, seed + 17);
            let pits = fbm(uv, (56, 40), 2, seed + 19);
            let top = 0.36 + 0.2 * own(0) + lift + 0.22 * grain + 0.22 * pits;
            let h = (ridge * top * (0.35 + 0.65 * crack) + 0.05 * fine).clamp(0.0, 1.0);
            (
                h,
                (0.34 + 0.95 * h)
                    * (0.86 + 0.28 * own(3))
                    * (0.78 + 0.44 * grain)
                    * (0.82 + 0.36 * pits),
            )
        }
        BarkStyle::Checked => {
            // The skin could not keep up with the trunk and has cracked into plates:
            // the cells of a net a little taller than wide, each with its own shade
            // and thickness. Some part from their neighbours by a hairline and some
            // by an open crack, and a plate has begun to lift at one end.
            const NET: (i32, i32) = (32, 24);
            let bend = Vec2::new(
                fbm(uv, (4, 4), 3, seed + 81) - 0.5,
                fbm(uv, (4, 5), 3, seed + 82) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (30, 24), 2, seed + 83) - 0.5,
                fbm(uv, (24, 30), 2, seed + 84) - 0.5,
            );
            let at = uv + bend * 0.05 + ragged * 0.016;
            let (edge, cell, within) = facets(at, NET, seed);
            let own = |k: u32| noise(cell, NET, seed + 85 + k);
            let crack = smoothstep(0.0, 0.05 + 0.09 * own(3), edge);
            let pits = fbm(uv, (60, 60), 3, seed + 19);
            let lift = within.y * (own(1) - 0.4) * 0.5;
            let plate = 0.56 + 0.22 * own(0) + lift + 0.2 * pits + 0.05 * fine;
            let h = (plate * (0.1 + 0.9 * crack)).clamp(0.0, 1.0);
            (
                h,
                (0.66 + 0.46 * h) * (0.8 + 0.4 * own(2)) * (0.84 + 0.32 * pits),
            )
        }
        BarkStyle::Cobbled => {
            // The cells of a net, set in ranks up the stem. A groove is wide between
            // two ranks and often shut between two blocks of one, so that they read as
            // short ridges broken across.
            const NET: (i32, i32) = (17, 13);
            let bend = Vec2::new(
                fbm(uv, (4, 4), 3, seed + 141) - 0.5,
                fbm(uv, (4, 5), 3, seed + 142) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (34, 26), 2, seed + 143) - 0.5,
                fbm(uv, (26, 34), 2, seed + 144) - 0.5,
            );
            let at = uv + bend * 0.07 + ragged * 0.02;
            let (edge, cell, within) = facets(at, NET, seed + 145);
            let own = |k: u32| noise(cell, NET, seed + 146 + k);
            let wide = 0.05 + 0.1 * own(0) * smoothstep(0.1, 0.4, within.x.abs());
            let groove = smoothstep(0.0, wide, edge);
            let grain = fbm(uv, (70, 30), 3, seed + 151);
            let top = 0.6 + 0.2 * own(1) + 0.16 * grain + 0.06 * fine;
            let h = (top * (0.22 + 0.78 * groove)).clamp(0.0, 1.0);
            (
                h,
                (0.56 + 0.5 * h) * (0.86 + 0.26 * own(2)) * (0.86 + 0.28 * grain),
            )
        }
        BarkStyle::Warted => {
            // Fine creases run round the stem and bend about its bumps.
            let drift = 0.09 * (fbm(uv, (3, 3), 3, seed + 161) - 0.5);
            let across = Vec2::new(uv.x, uv.y + drift);
            let lines = fbm(across, (4, 64), 3, seed + 162);
            let crease = 1.0 - smoothstep(0.0, 0.2, (2.0 * lines - 1.0).abs());
            let creased = crease * smoothstep(0.35, 0.65, fbm(uv, (4, 4), 2, seed + 163));
            // A wart to some of the cells of a net, each with its own size.
            const NET: (i32, i32) = (22, 30);
            let (edge, cell, within) = facets(uv, NET, seed + 164);
            let own = |k: u32| noise(cell, NET, seed + 165 + k);
            let flock = fbm(uv, (5, 5), 2, seed + 168);
            let there = smoothstep(0.6, 0.66, 0.45 * own(0) + 0.55 * flock + 0.1);
            let size = 0.1 + 0.28 * own(1) * own(1);
            let off = Vec2::new(within.x * (0.55 + 0.4 * own(2)), within.y * 1.3).length();
            let wart =
                there * (1.0 - smoothstep(0.55 * size, size, off)) * smoothstep(0.0, 0.1, edge);
            let pit = wart * (1.0 - smoothstep(0.0, 0.4 * size, within.y.abs() * 1.6));
            let mottle = fbm(uv, (5, 4), 3, seed + 3);
            let grain = fbm(uv, (48, 60), 2, seed + 17);
            let h = (0.5 - 0.16 * creased + 0.36 * wart - 0.1 * pit + 0.05 * fine + 0.04 * grain)
                .clamp(0.0, 1.0);
            (
                h,
                (0.84 + 0.34 * mottle)
                    * (1.0 - 0.2 * creased)
                    * (1.0 - 0.28 * wart)
                    * (1.0 - 0.25 * pit)
                    * (0.94 + 0.12 * grain),
            )
        }
        BarkStyle::Papery => {
            // The skin is there where a field drawn out along the stem is high. Its rim
            // has come loose: it stands off the bark and throws a shadow on it.
            let warp = Vec2::new(0.05 * (fbm(uv, (4, 4), 3, seed + 171) - 0.5), 0.0);
            let ragged = fbm(uv, (40, 12), 2, seed + 172) - 0.5;
            let field = fbm(uv + warp, (9, 2), 3, seed + 173) + 0.06 * ragged;
            let skin = smoothstep(0.385, 0.41, field);
            let rim = skin * (1.0 - smoothstep(0.41, 0.45, field));
            let shadow = (1.0 - skin) * smoothstep(0.35, 0.385, field);
            let streak = fbm(uv, (44, 4), 3, seed + 174);
            let mottle = fbm(uv, (5, 4), 3, seed + 3);
            fresh = 1.0 - skin;
            let h = (0.2 + 0.4 * skin + 0.26 * rim + 0.1 * streak + 0.05 * fine).clamp(0.0, 1.0);
            (
                h,
                (0.72 + 0.34 * mottle + 0.24 * streak) * (1.0 + 0.16 * rim) * (1.0 - 0.3 * shadow),
            )
        }
        BarkStyle::Flaked => {
            // Fissures wander up the stem and run into each other. The plate
            // between two of them is flakes: the cells of a net, long ones, and over
            // half of them smaller ones. A flake has its own thickness and shade and
            // lifts towards its lower rim, so it stands off the one under it there,
            // as a shingle does.
            const LONG: (i32, i32) = (26, 6);
            const SMALL: (i32, i32) = (42, 13);
            let bend = Vec2::new(
                fbm(uv, (5, 4), 3, seed + 101) - 0.5,
                fbm(uv, (4, 6), 3, seed + 102) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (40, 26), 3, seed + 103) - 0.5,
                fbm(uv, (26, 40), 3, seed + 104) - 0.5,
            );
            let at = uv + bend * 0.06 + ragged * 0.03;
            let run = fbm(at, (10, 2), 3, seed + 105);
            let fissure = smoothstep(0.0, 0.11, (2.0 * run - 1.0).abs());
            let (edge, cell, within) = facets(at, LONG, seed + 106);
            let (small_edge, small, small_within) = facets(at + ragged * 0.01, SMALL, seed + 107);
            let own = |k: u32| noise(cell, LONG, seed + 108 + k);
            let its = |k: u32| noise(small, SMALL, seed + 116 + k);
            let on = if its(0) > 0.45 { 1.0 } else { 0.0 };
            let rim =
                smoothstep(0.0, 0.035, edge) * mix(1.0, smoothstep(0.0, 0.04, small_edge), on);
            let lift = 0.5 * within.y + on * (0.45 * small_within.y + 0.12);
            let grain = fbm(uv, (80, 14), 3, seed + 17);
            let pits = fbm(uv, (52, 44), 2, seed + 19);
            let plate = 0.42
                + 0.2 * own(0)
                + 0.1 * on * its(1)
                + 0.3 * lift
                + 0.14 * grain
                + 0.1 * pits
                + 0.04 * fine;
            let h = (plate * (0.1 + 0.9 * fissure) * (0.62 + 0.38 * rim)).clamp(0.0, 1.0);
            fresh = fissure
                * mix(
                    smoothstep(0.82, 0.9, own(2)),
                    smoothstep(0.74, 0.84, its(2)),
                    on,
                );
            (
                h,
                (0.5 + 0.7 * h)
                    * (0.82 + 0.36 * mix(own(3), its(3), on))
                    * (0.86 + 0.28 * grain)
                    * (0.9 + 0.2 * pits),
            )
        }
        BarkStyle::Corky => {
            // Ridges of cork run up the stem side by side, wander together and
            // lean past each other. The furrow between two of them opens, narrows
            // and shuts, so it is a long lens and the ridges run into each other
            // above and below it. A furrow is deep and its walls are steep. A
            // ridge's top is rough: slabs of cork several times as tall as wide
            // with ragged outlines, parted by cracks that gape in places and
            // close to a hairline in others, and scabs of loose cork on them.
            const RIDGES: f32 = 22.0;
            const SLABS: (i32, i32) = (48, 15);
            let wander = fbm(uv, (3, 2), 3, seed + 121) - 0.5;
            let weave = fbm(uv, (13, 9), 2, seed + 122) - 0.5;
            let ragged = fbm(uv, (34, 30), 2, seed + 123) - 0.5;
            let across = uv.x * RIDGES + 2.6 * wander + 1.6 * weave + 0.4 * ragged;
            let wave = 1.0 - (2.0 * (across - across.floor()) - 1.0).abs();
            let gap = 0.1 + 0.32 * smoothstep(0.25, 0.75, fbm(uv, (20, 9), 3, seed + 124));
            let ridge = smoothstep(gap - 0.08, gap + 0.14, wave);
            let warp = Vec2::new(
                fbm(uv, (22, 16), 3, seed + 127) - 0.5,
                fbm(uv, (16, 22), 3, seed + 128) - 0.5,
            );
            let (edge, cell, _) = facets(uv + warp * 0.035, SLABS, seed + 125);
            let own = |k: u32| noise(cell, SLABS, seed + 126 + k);
            let open = smoothstep(0.4, 0.72, fbm(uv, (11, 5), 2, seed + 129));
            let seam = smoothstep(0.0, 0.03 + 0.11 * open, edge);
            let crack = 1.0 - (0.15 + 0.45 * open) * (1.0 - seam);
            let scab = smoothstep(0.46, 0.56, fbm(uv + warp * 0.02, (52, 26), 3, seed + 19));
            let pits = fbm(uv, (88, 72), 2, seed + 17);
            let top = 0.4 + 0.26 * own(0) + 0.12 * scab + 0.14 * pits;
            let h = (ridge * top * crack + 0.05 * fine).clamp(0.0, 1.0);
            cork = (smoothstep(0.02, 0.25, ridge) * (1.0 - smoothstep(0.5, 0.9, ridge))
                + 0.5 * ridge * open * (1.0 - seam))
                .min(1.0);
            (
                h,
                (0.42 + 0.85 * h)
                    * (0.84 + 0.32 * own(1))
                    * (0.9 + 0.2 * scab)
                    * (0.86 + 0.28 * pits),
            )
        }
        BarkStyle::Stringy => {
            // Thin strips of fibre run up the stem side by side and wander together.
            // A strip is one cell of a row along the stem, each row at its own
            // heights: many times as long as it is wide, fibrous along its length,
            // a little its own shade, and lifted off the stem towards the end where
            // it has come loose, with the shadow of that end on the strip after it.
            // Some have peeled away: the bark under them lies lower.
            const STRIPS: f32 = 40.0;
            const LENGTHS: f32 = 2.0;
            let wander = fbm(uv, (2, 2), 3, seed + 131) - 0.5;
            let weave = fbm(uv, (9, 3), 2, seed + 132) - 0.5;
            let ragged = fbm(uv, (90, 8), 2, seed + 133) - 0.5;
            let across = uv.x * STRIPS + 3.0 * wander + 1.2 * weave + 0.5 * ragged;
            let index = across.floor().rem_euclid(STRIPS);
            let middle = 1.0 - (2.0 * (across - across.floor()) - 1.0).abs();
            let along = uv.y * LENGTHS
                + (index * 0.618).fract()
                + 0.35 * fbm(uv, (20, 2), 2, seed + 134)
                + 0.05 * ragged;
            let strip = Vec2::new(index, along.floor().rem_euclid(LENGTHS));
            let own = |k: u32| noise(strip, (STRIPS as i32, LENGTHS as i32), seed + 135 + k);
            let run = along - along.floor();
            let seam = smoothstep(0.0, 0.3, middle);
            let lift = smoothstep(0.5, 1.0, run) * own(1);
            let gap = 1.0 - smoothstep(0.0, 0.03 + 0.05 * own(4), run);
            let gone = if own(2) > 0.88 { 1.0 } else { 0.0 };
            // The fibres: fine lines along the stem, each a thread with a dark line
            // beside it.
            let fibre = fbm(uv, (150, 3), 3, seed + 17);
            let hair = fbm(uv, (340, 8), 2, seed + 19);
            let thread = (2.0 * fbm(uv, (220, 5), 2, seed + 23) - 1.0).abs();
            let threads = 0.5 * fibre + 0.3 * hair + 0.2 * smoothstep(0.0, 0.25, thread);
            let top = 0.36 + 0.12 * own(0) + 0.4 * lift + 0.36 * threads;
            let under = 0.1 + 0.2 * threads;
            let h = mix(top * (0.3 + 0.7 * seam) * (1.0 - 0.8 * gap), under, gone).clamp(0.0, 1.0);
            fresh = (0.75 * gone + (1.0 - gone) * (0.5 * (1.0 - seam)).max(0.6 * gap)).min(1.0);
            (
                h,
                (0.4 + 0.9 * h) * (0.9 + 0.2 * own(5)) * (0.6 + 0.8 * threads),
            )
        }
        BarkStyle::Sinewy => {
            // A few broad sinews wander up the stem, five round it, and turn half a
            // time round it per tile, so the picture still tiles. Over them the skin
            // is scales: the cells of a net, taller than wide, each its own shade and
            // thickness, parted by cracks, and lifting towards the lower rim as a
            // larch's flakes do. One in seven has fallen: the bark it left lies lower.
            const SINEWS: f32 = 5.0;
            const NET: (i32, i32) = (42, 18);
            let wander = fbm(uv, (2, 2), 3, seed + 141) - 0.5;
            let weave = fbm(uv, (7, 3), 2, seed + 142) - 0.5;
            let across = uv.x * SINEWS + 0.5 * uv.y + 1.2 * wander + 0.4 * weave;
            let sinew = (0.5 + 0.5 * (std::f32::consts::TAU * across).cos()).powf(0.8);
            let bend = Vec2::new(
                fbm(uv, (5, 4), 3, seed + 143) - 0.5,
                fbm(uv, (4, 6), 3, seed + 144) - 0.5,
            );
            let ragged = Vec2::new(
                fbm(uv, (40, 20), 2, seed + 145) - 0.5,
                fbm(uv, (20, 40), 2, seed + 146) - 0.5,
            );
            let at = uv + bend * 0.04 + ragged * 0.022;
            let (edge, cell, within) = facets(at, NET, seed + 147);
            let own = |k: u32| noise(cell, NET, seed + 148 + k);
            let crack = smoothstep(0.0, 0.04 + 0.08 * own(3), edge);
            let gone = if own(2) > 0.86 { 1.0 } else { 0.0 };
            let pits = fbm(uv, (60, 50), 2, seed + 19);
            let lift = 0.3 * within.y * own(1);
            let scale = 0.5 + 0.2 * own(0) + lift + 0.12 * pits + 0.05 * fine;
            let skin = mix(scale * (0.15 + 0.85 * crack), 0.12 + 0.1 * pits, gone);
            let h = (0.32 * sinew + 0.68 * skin).clamp(0.0, 1.0);
            fresh = (0.85 * gone + (1.0 - gone) * 0.6 * (1.0 - crack)).min(1.0);
            (
                h,
                (0.62 + 0.55 * h)
                    * (0.84 + 0.32 * own(4))
                    * (0.88 + 0.24 * pits)
                    * (0.86 + 0.14 * sinew),
            )
        }
        BarkStyle::Winged => {
            // Ridges of cork run up the stem side by side, bend a little, swell, split and
            // end, each crumbled across. The skin between them stays smooth.
            const RIDGES: f32 = 8.0;
            let warp = 0.9 * (fbm(uv, (3, 3), 3, seed + 181) - 0.5);
            let x = uv.x * RIDGES + warp;
            let own = x.round().rem_euclid(RIDGES) / RIDGES;
            let off = (x - x.round()).abs();
            let whole = fbm(Vec2::new(own, uv.y), (8, 3), 2, seed + 183);
            let ragged = fbm(uv, (22, 16), 3, seed + 182);
            let wide = 0.4 * smoothstep(0.32, 0.62, whole) * (0.45 + 1.1 * ragged);
            wing = smoothstep(0.05, -0.03, off - wide) * smoothstep(0.02, 0.1, wide);
            let crumb = fbm(uv, (26, 34), 3, seed + 184);
            let cloud = fbm(uv, (4, 4), 3, seed + 185);
            (
                0.18 + wing * (0.4 + 0.4 * crumb) + 0.05 * fine,
                mix(0.84 + 0.32 * cloud, 0.5 + 0.9 * crumb, wing),
            )
        }
        BarkStyle::Fluted => {
            // A few broad ridges that wander and turn slowly round the stem, rounded
            // like sinews under a thin, smooth skin. One turn of the twist per tile
            // along the stem, so the picture still tiles.
            let wander = 0.3 * (fbm(uv, (2, 2), 3, seed) - 0.5);
            let across = uv.x * 4.0 + uv.y + wander;
            let ridge = (0.5 + 0.5 * (std::f32::consts::TAU * across).cos()).powf(0.7);
            let mottle = fbm(uv, (5, 3), 3, seed + 13);
            let streak = fbm(uv, (16, 3), 2, seed + 17);
            let h = ridge * 0.72 + mottle * 0.14 + fine * 0.14;
            (
                h,
                // The skin is one pale grey over ridge and groove: the grooves are a
                // little darker, and silvery streaks run along the stem.
                (0.8 + 0.24 * ridge) * (0.9 + 0.2 * mottle) * (0.86 + 0.28 * streak),
            )
        }
    };
    // A touch of colour variation keeps large trunks from looking flat.
    let tint = fbm(uv, (3, 3), 2, seed + 91) - 0.5;
    let c = [
        color[0] * shade * (1.0 + tint * 0.16),
        color[1] * shade,
        color[2] * shade * (1.0 - tint * 0.16),
    ];
    // The open cracks of a fir's plates show the red-brown of the bark under them.
    let c = if style == BarkStyle::Checked {
        mix3(c, CHECK_RED, 0.55 * (1.0 - smoothstep(0.08, 0.3, height)))
    } else if style == BarkStyle::Flaked {
        // A larch's weathered flakes are grey-brown; the bark a flake left behind
        // is pinkish, and the fissures are red-brown inside.
        let c = mix3(c, scale3(FLAKE_FRESH, shade), 0.75 * fresh);
        mix3(c, FLAKE_RED, 0.7 * (1.0 - smoothstep(0.05, 0.22, height)))
    } else if style == BarkStyle::Corky {
        // The tops of a Douglas fir's ridges weather grey; the walls of its
        // furrows are cork, orange-brown.
        mix3(c, scale3(CORK, 0.45 + 0.75 * shade), 0.6 * cork)
    } else if style == BarkStyle::Stringy {
        // A juniper's strips weather grey; the bark a strip left behind and the
        // seams between two strips are red-brown.
        let grey = mix3(c, scale3(STRING_GREY, shade), 0.55);
        mix3(grey, scale3(STRING_RED, 0.5 + 0.7 * shade), 0.7 * fresh)
    } else if style == BarkStyle::Sinewy {
        // A hawthorn's scales are grey-brown; the bark a scale left behind and the
        // cracks between two scales are orange-brown.
        mix3(c, scale3(HAW_ORANGE, 0.55 + 0.6 * shade), 0.75 * fresh)
    } else if style == BarkStyle::Braided {
        mix3(c, scale3(WILLOW_FRESH, 0.5 + 0.7 * shade), 0.6 * fresh)
    } else if style == BarkStyle::Crusted {
        // Skin that lost its crust long ago is a pale pinkish grey, and buff where the
        // crust has just come off.
        let skin = mix3(APPLE_SKIN, APPLE_BUFF, green);
        mix3(c, scale3(skin, shade), fresh)
    } else if style == BarkStyle::Welted {
        let c = mix3(c, scale3(CHERRY_LICHEN, 0.4 + 0.6 * shade), 0.8 * green);
        mix3(c, scale3(CHERRY_RUST, shade), 0.65 * fresh)
    } else if style == BarkStyle::Papery {
        mix3(c, scale3(PAPER_BROWN, shade), 0.9 * fresh)
    } else if style == BarkStyle::Angled {
        mix3(c, scale3(CANE_GREEN, shade), 0.75 * green)
    } else if style == BarkStyle::Winged {
        mix3(scale3(SPINDLE_SKIN, shade), c, 0.1 + 0.9 * wing)
    } else {
        c
    };
    if youth <= 0.0 && style != BarkStyle::BirchFoot {
        return Texel {
            color: c,
            alpha: 1.0,
            height,
        };
    }
    if style == BarkStyle::BirchFoot {
        // `youth` is how much of the foot is still white.
        return birch_foot(c, height, seed, 1.0 - youth, uv);
    }
    // A stem that is still young wears its skin, and the bark breaks through it:
    // first along the bark's own furrows, the lowest of its heights, and in
    // patches, then over the ridges and plates between them.
    let (skin_height, skin_shade, lenticel) = if style == BarkStyle::Winged {
        square_skin(seed, uv)
    } else {
        young_skin(seed, uv)
    };
    // A maple's limbs are smooth: its lenticels are specks that hardly stand out.
    let skin_height = if style == BarkStyle::Shaggy {
        skin_height - 0.34 * lenticel
    } else {
        skin_height
    };
    // A fir's skin has resin blisters where another has lenticels: the same low
    // bumps across the stem, a little darker than the skin and not pale cork.
    let (young, bump) = match style {
        BarkStyle::Ridged | BarkStyle::Cleft => (SKIN_GREY, LENTICEL),
        BarkStyle::Shaggy => (SKIN_MAPLE, scale3(SKIN_MAPLE, 1.08)),
        BarkStyle::Flaked => (SKIN_BROWN, LENTICEL),
        BarkStyle::Checked => (SKIN_SILVER, scale3(SKIN_SILVER, 0.72)),
        BarkStyle::Corky => (SKIN_ASH, scale3(SKIN_ASH, 0.7)),
        BarkStyle::Stringy => (SKIN_RED, scale3(SKIN_RED, 0.82)),
        BarkStyle::Sinewy => (SKIN_HAW, LENTICEL),
        BarkStyle::Winged => (SPINDLE_GREEN, SPINDLE_CORK),
        BarkStyle::Birch => (SKIN_BIRCH, LENTICEL),
        BarkStyle::Crusted => (SKIN_APPLE, LENTICEL),
        BarkStyle::Welted => (SKIN_CHERRY, scale3(LENTICEL, 0.8)),
        _ => (SKIN_OLIVE, LENTICEL),
    };
    let skin = mix3(mix3(color, young, 0.8), bump, lenticel * 0.85);
    let skin = [0, 1, 2].map(|i| skin[i] * skin_shade * (1.0 + tint * [0.1, 0.0, -0.1][i]));
    let patch = fbm(uv, (3, 4), 2, seed + 67);
    let open = (1.0 - height) * 0.75 + 0.25 * patch;
    let line = mix(-0.12, 1.12, youth.min(1.0));
    let old = smoothstep(line - 0.1, line + 0.1, open);
    Texel {
        color: mix3(skin, c, old),
        alpha: 1.0,
        // Where the skin has split, the bark under it lies a little lower.
        height: mix(
            skin_height,
            height * (0.6 + 0.4 * (1.0 - youth.min(1.0))),
            old,
        ),
    }
}

/// Cells of about equal size, `cells.0` × `cells.1` of them over the unit square, which
/// tile: the distance from `uv` to the nearest wall between two cells (in cells), the
/// cell `uv` is in, and where in it (from its seed point).
fn facets(uv: Vec2, cells: (i32, i32), seed: u32) -> (f32, Vec2, Vec2) {
    let p = Vec2::new(uv.x * cells.0 as f32, uv.y * cells.1 as f32);
    let home = p.floor();
    let point = |c: Vec2| {
        c + Vec2::new(
            0.15 + 0.7 * noise_corner(c, cells, seed + 1),
            0.15 + 0.7 * noise_corner(c, cells, seed + 2),
        )
    };
    let mut nearest = (f32::MAX, home, Vec2::ZERO);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = home + Vec2::new(dx as f32, dy as f32);
            let to = point(c) - p;
            if to.length_squared() < nearest.0 {
                nearest = (to.length_squared(), c, to);
            }
        }
    }
    let (_, cell, to) = nearest;
    let mut edge = f32::MAX;
    for dy in -2..=2 {
        for dx in -2..=2 {
            let c = cell + Vec2::new(dx as f32, dy as f32);
            if c == cell {
                continue;
            }
            let other = point(c) - p;
            let across = other - to;
            edge = edge.min((to + other).dot(across.normalize_or_zero()) * 0.5);
        }
    }
    (edge.max(0.0), cell, -to)
}

/// The cell walls of a membrane leaf with about `cells` cells along it: the distance
/// to the nearest wall in leaf lengths, and a value of its own for the cell. `q` is
/// the place on the leaf with equal scale on both axes.
fn membrane(q: Vec2, cells: f32) -> (f32, f32) {
    let n = cells.clamp(2.0, 64.0);
    // Far more cells than a leaf has: the pattern never repeats on it.
    let (edge, cell, _) = facets((q + Vec2::new(1.0, 0.0)) * n / 256.0, (256, 256), 61);
    (edge / n, noise(cell, (256, 256), 67))
}

/// Signed distance-like measure (positive inside, in leaf lengths) and the distance to
/// the nearest vein for the leaf outline `shape`. `p.x` runs across the leaf from -1 to 1,
/// `p.y` from the base (0) to the tip (1).
fn leaf_outline(shape: LeafShape, p: Vec2) -> (f32, f32) {
    let aspect = shape.aspect();
    // The same point with equal scale on both axes.
    let q = Vec2::new(p.x * aspect * 0.5, p.y);
    let stalk = 0.07;
    let petiole = segment(q, Vec2::ZERO, Vec2::new(0.0, stalk + 0.03)).0;
    let s = ((p.y - stalk) / (1.0 - stalk)).clamp(0.0, 1.0);
    let side_veins = |count: f32, slant: f32| -> f32 {
        let k = (s - p.x.abs() * slant) * count;
        (k - k.round()).abs() / count
    };
    let profile = |half_width: f32, veins: f32| -> (f32, f32) {
        let d = (half_width - p.x.abs()) * aspect * 0.5;
        let d = if p.y < stalk { -1.0 } else { d };
        (d.max(0.012 - petiole), veins.min(q.x.abs()))
    };
    match shape {
        LeafShape::Trailing => {
            let at = willow_blade(q, 0.03);
            let foot = 0.006 - segment(q, Vec2::ZERO, Vec2::new(0.0, WILLOW_STALK)).0;
            (at.0.max(foot), at.1)
        }
        LeafShape::Ovate => {
            let hw = 0.92
                * (std::f32::consts::PI * s.powf(0.68))
                    .sin()
                    .max(0.0)
                    .powf(0.85);
            profile(hw, side_veins(8.0, 0.32))
        }
        LeafShape::Lanceolate => {
            let hw = 0.9
                * (std::f32::consts::PI * s.powf(0.8))
                    .sin()
                    .max(0.0)
                    .powf(0.9);
            profile(hw, side_veins(11.0, 0.12))
        }
        LeafShape::Round => {
            let hw = 0.95 * (1.0 - (2.0 * s - 1.0).powi(2)).max(0.0).powf(0.45);
            profile(hw, side_veins(6.0, 0.45))
        }
        LeafShape::Oak => {
            let lobes = 0.74 + 0.26 * (s * std::f32::consts::TAU * 4.0 + 2.4).cos();
            let hw = 0.95
                * (std::f32::consts::PI * s.powf(0.85))
                    .sin()
                    .max(0.0)
                    .powf(0.6)
                * lobes;
            profile(hw, side_veins(4.0, 0.3))
        }
        LeafShape::Maple => {
            let c = Vec2::new(0.0, 0.42);
            let r = (q - c).length();
            let theta = q.x.atan2(q.y - c.y);
            let lobe = (theta * 2.5).cos().abs();
            let radius = 0.5 * (0.4 + 0.6 * lobe.powf(0.75)) * (1.0 - 0.12 * (theta.abs() / 3.2));
            let ray = (theta * 2.5 / std::f32::consts::PI).round() * std::f32::consts::PI / 2.5;
            let vein = (r * (theta - ray).sin()).abs();
            ((radius - r).max(0.012 - petiole), vein)
        }
        LeafShape::Toothed => {
            let (veins, slant) = (8.0, 0.3);
            let hw = 0.95
                * (std::f32::consts::PI * s.powf(0.9))
                    .sin()
                    .max(0.0)
                    .powf(0.8);
            // A small tooth where each side vein meets the edge, pointing at the tip:
            // the edge runs out slowly to a vein's end and steps back in above it.
            let k = (s - hw * slant) * veins;
            let short = 1.0 - (k - k.floor());
            profile(hw * (1.0 - 0.04 * short), side_veins(veins, slant))
        }
        LeafShape::Pleated => {
            let (veins, slant) = PLEATS;
            // An oval on a rounded base, widest below the middle, the tip drawn out.
            let hw = 0.95
                * (std::f32::consts::PI * s.powf(0.78))
                    .sin()
                    .max(0.0)
                    .powf(0.7);
            // A large tooth where each side vein meets the edge and two small ones
            // before the next, all pointing at the tip.
            let k = (s - hw * slant) * veins;
            let large = 1.0 - (k - k.floor());
            let small = 1.0 - (k * 3.0 - (k * 3.0).floor());
            profile(
                hw * (1.0 - 0.045 * large - 0.022 * small),
                side_veins(veins, slant),
            )
        }
        LeafShape::Heart => {
            // A heart with its point up, measured round the joint where the stalk
            // meets the blade: full length towards the tip, nothing at the notch,
            // so the two lobes hang down past the joint on either side of it.
            let size = (1.0 - stalk) / (1.0 + HEART.tip + HEART.drop);
            let joint = stalk + HEART.drop * size;
            let x = q.x / (HEART.wide * size);
            let y = (p.y - joint) / size;
            let theta = x.abs().atan2(y);
            let round = (1.0 + theta.cos()) * 0.5;
            // The tip is drawn out of the rounded end, short and abrupt.
            let tip = HEART.tip * (1.0 - theta / 0.24).clamp(0.0, 1.0).powi(2);
            // The base is lopsided: one lobe is a little larger than the other.
            let lobe = 1.0 + 0.1 * x.signum() * ((theta - 1.6) / 0.8).clamp(0.0, 1.0);
            // A fine saw edge, every tooth pointing at the tip. The notch and the tip
            // have none.
            let phase = -theta * 46.0 / std::f32::consts::PI;
            let tooth = 1.0 - (phase - phase.floor());
            let toothed = (theta / 0.3).clamp(0.0, 1.0) * ((2.7 - theta) / 0.3).clamp(0.0, 1.0);
            let edge = (round + tip) * lobe * (1.0 - 0.028 * tooth * toothed);
            let d = (edge - x.hypot(y)) * size * 0.8;
            // The stalk runs up the notch to the joint, and the veins start there:
            // the midrib, three pairs fanning out beside it, the side veins of the
            // midrib above and those the first pair sends to the edge.
            let stem = segment(q, Vec2::ZERO, Vec2::new(0.0, joint)).0;
            let rel = Vec2::new(q.x.abs(), q.y - joint);
            let span = 1.0 - joint;
            let turned = |degrees: f32| -> Vec2 {
                let (sin, cos) = degrees.to_radians().sin_cos();
                Vec2::new(rel.x * sin + rel.y * cos, rel.x * cos - rel.y * sin)
            };
            let ray = |degrees: f32| -> f32 {
                let at = turned(degrees);
                if at.x < 0.0 { rel.length() } else { at.y.abs() }
            };
            let fingers = ray(34.0).min(ray(68.0)).min(ray(108.0));
            let k = (rel.y - rel.x) * 5.0 / span - 0.5;
            let upper = if turned(34.0).y < 0.0 && k > 1.5 {
                (k - k.round()).abs() / 5.0 * span * 0.7
            } else {
                f32::MAX
            };
            let first = turned(34.0);
            let k = (first.x - first.y / 42f32.to_radians().tan()) * 5.0 / span - 0.25;
            let branches = if first.y > 0.0 && turned(68.0).y < 0.0 && k > 0.5 && k < 3.5 {
                (k - k.round()).abs() / 5.0 * span * 42f32.to_radians().sin()
            } else {
                f32::MAX
            };
            let midrib = if rel.y > 0.0 { rel.x } else { rel.length() };
            (
                d.max(0.011 - stem),
                // The veins from the joint are finer than the midrib, and their own
                // side veins finer again.
                (fingers * 2.0).min(upper.min(branches) * 3.0).min(midrib),
            )
        }
        LeafShape::Notched => {
            let (veins, slant) = NOTCHED_VEINS;
            // A wedge up to the widest place, three fifths of the way along, and a
            // broad blunt end above it.
            let widest = 0.6;
            let hw = 0.95
                * if s < widest {
                    (std::f32::consts::FRAC_PI_2 * s / widest).sin().powf(1.5)
                } else {
                    (1.0 - ((s - widest) / (1.0 - widest)).powf(2.1))
                        .max(0.0)
                        .powf(1.0 / 2.1)
                };
            // The edge is wavy: a blunt lobe swells where each side vein ends, with
            // three small teeth to a lobe, all pointing at the tip. The wedge has
            // none.
            let k = (s - hw * slant) * veins;
            let lobe = 0.5 - 0.5 * (std::f32::consts::TAU * k).cos();
            let small = 1.0 - (k * 3.0 - (k * 3.0).floor());
            let wavy = smoothstep(0.25, 0.45, s);
            // The side veins are sunk into the blade and much finer than the midrib.
            let (d, vein) = profile(
                hw * (1.0 - wavy * (0.035 * lobe + 0.02 * small)),
                side_veins(veins, slant) * 2.5,
            );
            // The notch: a shallow V cut into the blunt end at the midrib.
            let (deep, wide) = NOTCH;
            let cut = 1.0 - deep * (1.0 - q.x.abs() / wide).max(0.0) - p.y;
            (d.min(cut * 0.8), vein)
        }
        LeafShape::Rhombic => {
            let (widest, teeth) = RHOMBIC;
            // A broad wedge out to the widest place, its corner rounded, and from
            // there nearly straight sides that draw in to a long tip.
            let hw = 0.96
                * if s < widest {
                    (1.0 - (1.0 - s / widest).powf(1.7)).powf(0.8)
                } else {
                    // Level at the corner, a little full below the middle, hollow
                    // into the tip.
                    let t = (s - widest) / (1.0 - widest);
                    (std::f32::consts::FRAC_PI_2 * t.powf(0.8)).cos().powf(1.55)
                };
            // Blunt teeth from the corner to the tip, each curved towards the tip.
            // The wedge and the tip itself have none.
            let k = (s - widest) / (1.0 - widest) * teeth;
            let tooth = 1.0 - (k - k.floor());
            let toothed = smoothstep(widest - 0.04, widest + 0.06, s) * smoothstep(1.0, 0.86, s);
            // Three veins leave the joint: the midrib, and a strong one on each side
            // that runs to the corner. The midrib's own side veins are finer.
            let corner = {
                let to = Vec2::new(0.8 * aspect * 0.5, stalk + widest * 1.25 * (1.0 - stalk));
                let from = Vec2::new(0.0, stalk);
                segment(Vec2::new(q.x.abs(), q.y), from, to).0
            };
            let upper = if s > widest * 0.9 {
                side_veins(5.0, 0.62) * 2.2
            } else {
                f32::MAX
            };
            profile(
                hw * (1.0 - 0.03 * tooth * toothed),
                (corner * 1.5).min(upper),
            )
        }
        LeafShape::Deltoid => {
            let (widest, veins, slant) = DELTOID;
            // The foot runs out nearly level to a rounded corner. From there the sides
            // are straight at first and hollow into the tip.
            let hw = 0.97
                * if s < widest {
                    (1.0 - (1.0 - s / widest).powf(2.2)).powf(0.62)
                } else {
                    let t = (s - widest) / (1.0 - widest);
                    (std::f32::consts::FRAC_PI_2 * t.powf(0.92))
                        .cos()
                        .powf(1.35)
                };
            // A large tooth where each side vein ends, and three small ones to it.
            let k = (s - hw * slant) * veins;
            let large = 1.0 - (k - k.floor());
            let small = 1.0 - (k * 3.0 - (k * 3.0).floor());
            let toothed = smoothstep(widest * 0.6, widest * 1.1, s) * smoothstep(1.0, 0.86, s);
            profile(
                hw * (1.0 - toothed * (0.1 * large + 0.045 * small)),
                side_veins(veins, slant) * 5.0,
            )
        }
        LeafShape::Oblique => {
            let (veins, slant) = OBLIQUE_VEINS;
            // The half towards the tip of the shoot starts low on the stalk and
            // rounds out over it. The other starts higher, as a wedge.
            let long = p.x < 0.0;
            let from = if long { 0.02 } else { 0.1 };
            let t = ((p.y - from) / (1.0 - from)).clamp(0.0, 1.0);
            let widest = 0.56;
            let hw = 0.95
                * if t < widest {
                    (std::f32::consts::FRAC_PI_2 * t / widest)
                        .sin()
                        .powf(if long { 0.5 } else { 0.8 })
                } else {
                    // A full shoulder, and the point drawn out of it.
                    let u = (t - widest) / (1.0 - widest);
                    let round = (1.0 - (u / 0.86).min(1.0).powf(1.9)).powf(0.85);
                    let point = 0.75 * (1.0 - u);
                    round.max(point)
                };
            // A large tooth where each side vein meets the edge and two small ones
            // before the next, all pointing at the tip. The base has none.
            let k = (s - hw * slant) * veins;
            let large = 1.0 - (k - k.floor());
            let small = 1.0 - (k * 3.0 - (k * 3.0).floor());
            let toothed = smoothstep(0.03, 0.15, t);
            let edge = hw * (1.0 - toothed * (0.06 * large + 0.028 * small));
            let d = (edge - p.x.abs()) * aspect * 0.5;
            let d = if p.y < from { -1.0 } else { d };
            (
                d.max(0.012 - petiole),
                side_veins(veins, slant).min(q.x.abs()),
            )
        }
        LeafShape::Needles => pinnate(q, aspect, 24.0, 0.035, 0.16, 0.012, |t| {
            0.75 + 0.25 * (t * 9.0).sin()
        }),
        LeafShape::PalmFrond => pinnate(q, aspect, 22.0, 0.02, 0.2, 0.019, |t| {
            (std::f32::consts::PI * (0.12 + 0.86 * t)).sin().powf(0.5)
        }),
        LeafShape::FernFrond => pinnate(q, aspect, 15.0, 0.02, 0.07, 0.027, |t| {
            (1.0 - t).powf(0.75) * smoothstep(0.0, 0.12, t) + 0.05
        }),
        LeafShape::Shoot => shoot(q, aspect),
        LeafShape::Comb => comb(q),
        LeafShape::Rosettes => rosettes(q),
        LeafShape::Brush => brush(q),
        LeafShape::Whorls => whorls(q),
        LeafShape::Cleft => cleft(p),
        LeafShape::Pinnate => rose_single(p),
        LeafShape::Paired => {
            let (d, vein) = box_blade(q.x, p.y, 0.235);
            // Fine side veins, close together, nearly square to the midrib.
            (d, vein.min(side_veins(22.0, 0.2) * 1.5 + 0.007))
        }
        LeafShape::Spined => {
            let at = holly_blade(Vec2::new(q.x, p.y), HOLLY_WIDE, 6);
            (at.d, at.vein)
        }
        LeafShape::Palmate => {
            let at = currant_blade(Vec2::new(q.x, p.y - CURRANT_FOOT) / CURRANT_BLADE);
            let stalk = 0.012 - q.distance(Vec2::new(0.0, CURRANT_FOOT));
            ((at.d * CURRANT_BLADE).max(stalk), at.vein * CURRANT_BLADE)
        }
        LeafShape::Digitate => {
            let at = bramble_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::Crenate => {
            let at = spindle_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::Lobed => {
            let at = lobed_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::Serrate => {
            let at = apple_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::FiveLobed => {
            let at = maple_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::DoubleSerrate => {
            let at = cherry_single(Vec2::new(q.x, p.y));
            (at.d, at.vein)
        }
        LeafShape::Tuft => tuft(q, aspect),
        // The whole strip, rounded at the base and drawn to a point over the last fifth.
        LeafShape::Needle => {
            let tip = ((1.0 - p.y) / 0.2).clamp(0.0, 1.0).sqrt();
            let base = (p.y / 0.03).clamp(0.0, 1.0).sqrt();
            let hw = 0.9 * tip.min(base);
            ((hw - p.x.abs()) * aspect * 0.5, q.x.abs())
        }
        LeafShape::PinnatePointed => compound(q, aspect, &ASH),
        LeafShape::PinnateNarrow => compound(q, aspect, &ROWAN),
        LeafShape::PinnateRound => compound(q, aspect, &ROBINIA),
        LeafShape::PalmateCompound => palmate(q, aspect),
    }
}

/// The outline of one leaflet of a compound leaf (see [`Leaflet`]).
#[derive(Clone, Copy)]
enum Blade {
    /// Widest below the middle, drawn out to a point.
    Pointed,
    /// Long and narrow with nearly parallel sides.
    Oblong,
    /// An ellipse, rounded at both ends.
    Oval,
    /// Widest beyond the middle, narrowing to a wedge at its foot.
    Obovate,
}

/// The outline of a leaflet and the teeth along its edges.
#[derive(Clone, Copy)]
struct Edge {
    blade: Blade,
    /// Teeth along each edge of a leaflet, and how deep they cut (of its half-width).
    teeth: f32,
    depth: f32,
}

/// How the leaflets of a pinnate leaf sit on its stalk.
struct Leaflets {
    /// Pairs of leaflets along the stalk; one more ends it.
    pairs: u32,
    /// Where the lowest and the highest pair sit along the leaf, 0 base to 1 tip.
    first: f32,
    last: f32,
    /// Angle between a leaflet and the stalk ahead of it, in degrees.
    angle: f32,
    /// Length of a side leaflet and of the one at the end, in leaf lengths.
    length: f32,
    end: f32,
    /// Width of a leaflet over its length.
    width: f32,
    /// How much shorter the lowest pair is than the highest, 0 to 1.
    smaller_below: f32,
    /// Half the width of the stalk at its foot, in leaf lengths.
    stalk: f32,
    edge: Edge,
}

/// The room a single ash leaf takes on its card, see [`LeafShape::outline`]: a bare stalk,
/// then the leaflets, which stop short of the card's edge, and the one at the end.
const ASH_OUTLINE: [(f32, f32); 8] = [
    (0.0, 0.06),
    (0.25, 0.06),
    (0.26, 0.32),
    (0.3, 0.54),
    (0.38, 0.8),
    (0.86, 0.88),
    (0.88, 0.2),
    (1.0, 0.03),
];

/// An ash leaf: five pairs and one on a stalk a quarter of its length. The pairs stand
/// more than a leaflet's width apart and point forward; a leaflet is lance-shaped, with
/// a wedge for a foot, drawn out to a long point and finely toothed. Of a leaf 30 cm
/// long the side leaflets are 8 cm by 2.5 and the pairs 3.5 cm apart.
const ASH: Leaflets = Leaflets {
    pairs: 5,
    first: 0.26,
    last: 0.73,
    angle: 58.0,
    length: 0.27,
    end: 0.24,
    width: 0.36,
    smaller_below: 0.22,
    stalk: 0.0075,
    edge: Edge {
        blade: Blade::Pointed,
        teeth: 22.0,
        depth: 0.07,
    },
};

/// The room a single rowan leaf takes on its card, see [`LeafShape::outline`]: a short
/// bare stalk, then leaflets that stand nearly square to it, from the lowest pair up.
const ROWAN_OUTLINE: [(f32, f32); 8] = [
    (0.0, 0.06),
    (0.11, 0.06),
    (0.12, 0.4),
    (0.18, 0.82),
    (0.3, 0.94),
    (0.9, 0.94),
    (0.93, 0.3),
    (1.0, 0.04),
];

/// A rowan leaf: seven pairs and one on a short stalk. The leaflets sit on the stalk
/// without stalks of their own, nearly square to it and close enough to touch; each is
/// oblong with a short point, its foot rounded, and sharply toothed from a third of the
/// way up. Of a leaf 18 cm long the side leaflets are 4.5 cm by 1.6 and the pairs 2 cm
/// apart.
const ROWAN: Leaflets = Leaflets {
    pairs: 7,
    first: 0.14,
    last: 0.73,
    angle: 72.0,
    length: 0.25,
    end: 0.24,
    width: 0.36,
    smaller_below: 0.18,
    stalk: 0.0075,
    edge: Edge {
        blade: Blade::Oblong,
        teeth: 20.0,
        depth: 0.2,
    },
};

/// The room a single black locust leaf takes on its card, see [`LeafShape::outline`]: a
/// short bare stalk, then leaflets that stand nearly square to it and reach the card's
/// edge from the lowest pair up.
const LOCUST_OUTLINE: [(f32, f32); 10] = [
    (0.0, 0.05),
    (0.1, 0.05),
    (0.11, 0.45),
    (0.14, 0.88),
    (0.22, 0.97),
    // The blade folds at 0.524 (`LOCUST_FEATHER`): the edge the planner follows
    // turns where the blade does.
    (0.524, 0.97),
    (0.7, 0.97),
    (0.88, 0.97),
    (0.91, 0.4),
    (1.0, 0.08),
];

/// A black locust (robinia) leaf: nine pairs and one on a slender stalk. Each leaflet
/// sits on a stalk of its own, 3 mm long, nearly square to the leaf's; it is an ellipse
/// with a smooth edge, rounded at both ends, and the pairs stand a little further apart
/// than a leaflet is wide. Of a leaf 28 cm long the side leaflets are 4.8 cm by 2 and the
/// pairs 2.4 cm apart.
const ROBINIA: Leaflets = Leaflets {
    pairs: 9,
    first: 0.13,
    last: 0.83,
    angle: 78.0,
    length: 0.17,
    end: 0.14,
    width: 0.42,
    smaller_below: 0.15,
    stalk: 0.004,
    edge: Edge {
        blade: Blade::Oval,
        teeth: 0.0,
        depth: 0.0,
    },
};

/// One leaflet from `base` along the unit `dir`, `length` long and `width` of it wide:
/// how far inside it `q` is (in leaf lengths, as [`leaf_outline`]) and how far from
/// its midrib and side veins.
fn leaflet(q: Vec2, base: Vec2, dir: Vec2, length: f32, width: f32, edge: Edge) -> (f32, f32) {
    let Edge {
        blade,
        teeth,
        depth,
    } = edge;
    let rel = q - base;
    let along = rel.dot(dir);
    let across = rel.perp_dot(dir).abs();
    let a = (along / length).clamp(0.0, 1.0);
    let shape = match blade {
        // A wedge at the foot, widest a little below the middle, then drawn out to a
        // long point.
        Blade::Pointed => {
            (std::f32::consts::PI * a.powf(0.88))
                .sin()
                .max(0.0)
                .powf(1.15)
                * (1.0 - 0.25 * smoothstep(0.6, 1.0, a))
        }
        // Nearly parallel sides from a rounded foot, then a short point.
        Blade::Oblong => {
            (std::f32::consts::PI * a.powf(0.8))
                .sin()
                .max(0.0)
                .powf(0.5)
                * (1.0 - 0.22 * smoothstep(0.62, 1.0, a))
        }
        Blade::Oval => (1.0 - (2.0 * a - 1.0).powi(2)).max(0.0).sqrt(),
        // A long wedge with near straight sides from a narrow foot, widest almost
        // three quarters up, then rounded off broadly, with a short point set on the
        // end.
        Blade::Obovate => {
            const WIDEST: f32 = 0.68;
            const ROUND: f32 = 0.965;
            let wedge = (a / (WIDEST - 0.06)).powf(1.35);
            let over = ((a - WIDEST) / (ROUND - WIDEST)).clamp(0.0, 1.0);
            let dome = (1.0 - over.powf(1.7)).max(0.0).powf(0.62);
            // The lesser of the two, with the corner between them rounded.
            let blend = (0.5 + 0.5 * (dome - wedge) / OBOVATE_SHOULDER).clamp(0.0, 1.0);
            let round = dome + (wedge - dome) * blend - OBOVATE_SHOULDER * blend * (1.0 - blend);
            let point = OBOVATE_POINT.1 * ((1.0 - a) / OBOVATE_POINT.0).min(1.0);
            if a > WIDEST {
                round.max(point)
            } else {
                round.max(0.0)
            }
        }
    };
    // Teeth lean towards the leaflet's end; the foot of a leaflet has none, and a
    // rowan's only its outer part.
    let toothed = match blade {
        Blade::Oblong => smoothstep(0.25, 0.45, a),
        _ => smoothstep(0.08, 0.2, a),
    } * (1.0 - smoothstep(0.9, 1.0, a));
    let saw = (a * teeth).fract();
    // A horse chestnut's teeth are double: a small one rides on each large one.
    let saw = if matches!(blade, Blade::Obovate) {
        0.65 * saw + 0.35 * (a * teeth * 3.0).fract()
    } else {
        saw
    };
    let half = width * 0.5 * length * shape * (1.0 - depth * saw * toothed);
    let beyond = (-along).max(along - length).max(0.0);
    let inside = half - across - beyond;
    // A midrib, and side veins running out and forward from it. An ash's midrib is a
    // thin line on so small a blade, and its side veins are many and fine: they show
    // far less (`veil`), but stay two texels wide. Thinner, they broke up into rows of
    // dots.
    let (count, faint, thin, veil) = match blade {
        // A horse chestnut's leaflet has twenty straight side veins to a side, and the
        // blade is quilted between them.
        Blade::Obovate => (20.0, 3.4, 1.8, 0.003),
        Blade::Pointed => (9.0, 2.0, 2.5, 0.008),
        // A rowan's side veins are many and fine too, one to each tooth.
        Blade::Oblong => (12.0, 2.0, 3.0, 0.006),
        // A black locust's leaflet shows its midrib and little else.
        Blade::Oval => (11.0, 3.0, 3.0, 0.012),
    };
    // How far a side vein runs forward as it runs out: steeper on a horse chestnut's.
    let forward = if matches!(blade, Blade::Obovate) {
        0.6
    } else {
        0.9
    };
    let k = (a - across / length * forward) * count;
    let side = (k - k.round()).abs() / count * length;
    (inside, (across * thin).min(side * faint + veil))
}

/// A pinnate leaf: a stalk, pairs of leaflets along it and one at its end.
fn compound(q: Vec2, aspect: f32, l: &Leaflets) -> (f32, f32) {
    let reach = aspect * 0.5 * 0.97;
    let top = l.last + 0.015;
    // The stalk, thinning towards the end leaflet.
    let (d, t) = segment(q, Vec2::ZERO, Vec2::new(0.0, top));
    let mut best = l.stalk * (1.0 - 0.45 * t) - d;
    let mut vein = d;
    // The leaflet `q` lies deepest in, and its veins: only one leaflet's veins show
    // where two overlap.
    let mut leaf = (f32::MIN, f32::MAX);
    let x = Vec2::new(q.x.abs(), q.y);
    // A pair lies on both sides, so one side of the leaf is enough.
    let turn = l.angle.to_radians();
    let dir = Vec2::new(turn.sin(), turn.cos());
    for i in 0..l.pairs {
        let f = if l.pairs > 1 {
            i as f32 / (l.pairs - 1) as f32
        } else {
            1.0
        };
        let y = l.first + (l.last - l.first) * f;
        let length = l.length * (1.0 - l.smaller_below * (1.0 - f));
        // No leaflet reaches past the card's edge.
        let length = length.min((reach - 0.5 * l.width * length) / dir.x.max(0.1));
        // A short stalk of its own.
        let foot = Vec2::new(0.0, y) + dir * 0.012;
        let (dd, vv) = leaflet(x, foot, dir, length, l.width, l.edge);
        let stalk = segment(x, Vec2::new(0.0, y), foot).0;
        best = best.max(0.004 - stalk);
        vein = vein.min(stalk);
        if dd > leaf.0 {
            leaf = (dd, vv);
        }
    }
    let end = l.end.min(0.985 - top);
    let (dd, vv) = leaflet(q, Vec2::new(0.0, top), Vec2::Y, end, l.width, l.edge);
    if dd > leaf.0 {
        leaf = (dd, vv);
    }
    (best.max(leaf.0), vein.min(leaf.1))
}

/// The leaflets of a horse chestnut's leaf: obovate, with a short point, finely toothed.
const PALMATE_EDGE: Edge = Edge {
    blade: Blade::Obovate,
    teeth: 26.0,
    depth: 0.08,
};
/// How far the corner between an obovate leaflet's wedge and its rounded end is
/// rounded, in half widths.
const OBOVATE_SHOULDER: f32 = 0.22;
/// The point on its end: its length in leaflet lengths and its half width at the foot
/// in half widths.
const OBOVATE_POINT: (f32, f32) = (0.085, 0.24);

/// Where the leaflets of a horse chestnut's leaf spread from, up its card. The two at
/// the foot point back beside the stalk, so the card starts below the end of the stalk.
pub(crate) const PALM_HUB: f32 = 0.3;
/// Width of its card next to the length.
pub(crate) const PALM_ASPECT: f32 = 1.1;
/// Its leaflets, the middle one and those of one side: degrees from the middle one, and
/// length in card lengths. Of a leaf with a middle leaflet of 22 cm the next pair is 20
/// cm, the third 17 and the pair at the foot 12. The five large ones stand close, so
/// that their broad ends touch or overlap, and the two at the foot point back beside
/// the stalk.
pub(crate) const PALM_LEAFLETS: [(f32, f32); 4] =
    [(0.0, 0.685), (40.0, 0.64), (82.0, 0.53), (130.0, 0.385)];
/// Width of a leaflet next to its length.
pub(crate) const PALM_WIDE: f32 = 0.5;
/// The shade a leaflet casts on the one under it: how far inside its own edge the
/// lower one looks right beside the upper one's edge, and how fast that grows with
/// the distance from that edge.
const PALM_SHADE: (f32, f32) = (0.006, 1.3);
/// See [`LeafShape::outline`].
const PALM_OUTLINE: [(f32, f32); 17] = [
    (0.0, 0.45),
    (0.04, 0.56),
    (0.18, 0.56),
    (0.2, 0.74),
    (0.24, 0.84),
    (0.3, 0.92),
    (0.37, 0.97),
    (0.44, 0.88),
    (0.5, 0.76),
    (0.56, 0.8),
    (0.64, 0.82),
    (0.72, 0.8),
    (0.8, 0.76),
    (0.81, 0.34),
    (0.88, 0.27),
    (0.94, 0.15),
    (1.0, 0.03),
];

/// A horse chestnut's leaf, without most of its long stalk: seven leaflets spreading
/// from the end of the stalk, the middle one the longest and those at the foot the
/// shortest.
fn palmate(q: Vec2, _aspect: f32) -> (f32, f32) {
    let hub = Vec2::new(0.0, PALM_HUB);
    let (d, t) = segment(q, Vec2::ZERO, hub);
    let best = 0.007 * (1.0 - 0.3 * t) - d;
    let x = Vec2::new(q.x.abs(), q.y);
    // The broad ends of the leaflets lie over one another, the middle one on top and
    // those at the foot below. A place shows the uppermost leaflet it lies in, so that
    // leaflet's edge shows on the one under it, and the one under it is in shade next
    // to that edge.
    let mut top = None;
    let mut outside = f32::MIN;
    let mut above = f32::MAX;
    for (turn, length) in PALM_LEAFLETS {
        let turn = turn.to_radians();
        let dir = Vec2::new(turn.sin(), turn.cos());
        // Each leaflet sits a little out from the hub on a stalk too short to see.
        let foot = hub + dir * 0.01;
        let (dd, vv) = leaflet(x, foot, dir, length - 0.01, PALM_WIDE, PALMATE_EDGE);
        if dd > 0.0 {
            top = Some((dd.min(PALM_SHADE.0 + above * PALM_SHADE.1), vv));
            break;
        }
        outside = outside.max(dd);
        above = above.min(-dd);
    }
    let leaf = top.unwrap_or((outside, f32::MAX));
    (best.max(leaf.0), d.min(leaf.1))
}

/// A spruce shoot: a twig with short side twigs, every one of them bristling with short
/// stiff needles leaning towards its tip, like a bottle brush seen from the side.
fn shoot(q: Vec2, aspect: f32) -> (f32, f32) {
    const PAIRS: u32 = 6;
    let half = aspect * 0.5;
    let mut best = -1.0f32;
    let mut vein = f32::MAX;
    let mut twig = |a: Vec2, b: Vec2, needle: f32, key: f32| {
        let (d, t) = segment(q, a, b);
        let ab = b - a;
        let len = ab.length().max(1e-6);
        let across = ((q - a).perp_dot(ab) / len).abs();
        // The twig itself.
        best = best.max(0.006 * (1.0 - 0.6 * t) - d);
        vein = vein.min(d);
        let reach = needle * (1.0 - 0.45 * t);
        let ahead = (q - a).dot(ab) / (len * len);
        if across > reach || !(0.0..1.0).contains(&ahead) {
            return;
        }
        // Needles every `gap` along the twig, leaning forward: shift by how far out
        // the point is, then measure to the nearest needle.
        let gap = 0.011;
        let along = t * len - across * 0.65;
        let k = (along / gap).round();
        let hash = ((k + key) * 12.9898).sin() * 43_758.547;
        let hash = hash - hash.floor();
        if across > reach * (0.7 + 0.3 * hash) {
            return;
        }
        let off = (along - k * gap).abs() * 0.84;
        best = best.max(0.0032 * (1.0 - across / reach * 0.8) - off);
    };
    twig(Vec2::ZERO, Vec2::new(0.0, 0.97), 0.05, 0.0);
    for i in 0..PAIRS * 2 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let k = (i / 2) as f32;
        let y = 0.1 + 0.72 * (k + 0.5 * (i % 2) as f32) / PAIRS as f32;
        let wobble = ((i as f32 + 1.0) * 78.233).sin() * 0.5 + 0.5;
        let length = (half - 0.05) * (0.45 + 0.4 * (1.0 - y).powf(0.6) + 0.15 * wobble);
        let a = Vec2::new(0.0, y);
        let b = a + Vec2::new(side * length * (0.7 + 0.2 * wobble), length * 0.65);
        twig(a, b, 0.042, 31.0 * (i + 1) as f32);
    }
    (best, vein)
}

/// A fir's flat shoot, see [`LeafShape::Comb`]: the distance into the nearest needle
/// or twig of [`comb_card`] and the distance to the nearest twig.
fn comb(q: Vec2) -> (f32, f32) {
    let hit = comb_hit(q, 0.0);
    (hit.d, hit.twig)
}

/// A millimetre on a fir's shoot card, for the card of the mature tree, 55 cm long.
const COMB_MM: f32 = 1.0 / 550.0;
/// The longest needles of the leading shoot, and half a needle's width. Published:
/// 15 to 30 mm by 1.5 to 3 mm. A shoot photographed by a ruler has needles up to
/// 21 mm long and 1.1 to 1.8 mm across.
const COMB_NEEDLE: f32 = 21.0 * COMB_MM;
const COMB_HALF: f32 = 0.68 * COMB_MM;
/// How far apart the needles to one side of a shoot stand, and how much shorter than
/// the longest a needle may be. No account gives a spacing; on the photographed shoot
/// a line 5 to 11 mm from the twig crosses a needle every 2.2 to 2.8 mm and one 14 mm
/// from it, past the shorter ones, every 3.1 to 3.6 mm.
const COMB_PITCH: f32 = 2.4 * COMB_MM;
const COMB_SHORT: f32 = 0.66;
/// The angle between a needle and its twig, towards the tip: 67 to 72 degrees on the
/// photographed shoot.
const COMB_ANGLE: f32 = 70.0;
/// The upper rank: short needles that lie forward over the twig ("those of the
/// upper-most rank consistently shorter than those of the lower"), how far apart,
/// at what angle to it and how long against the longest.
const COMB_UPPER_PITCH: f32 = 4.0 * COMB_MM;
const COMB_UPPER_ANGLE: f32 = 30.0;
const COMB_UPPER: f32 = 0.46;
/// Half the width of a twig of the year. The photographed one is 2 mm across.
const COMB_TWIG: f32 = 0.9 * COMB_MM;
/// How far of its needles' reach a shoot's band goes where needles are too small
/// to draw. A line along the photographed shoot is half needle 11 mm from the twig
/// and a third 14 mm from it, of 17: past three quarters a far shoot is more gap
/// than needle.
const COMB_BAND: f32 = 0.75;
/// The angle a side shoot leaves its parent at: 46 to 60 degrees on the photograph.
const COMB_FORK: (f32, f32) = (46.0, 60.0);
/// A side shoot's first year against what its parent grew beyond the joint that year:
/// 6.3 and 6.9 cm beside 11.8, 4.3 and 4.6 beside 6.7. The side shoots of a side
/// shoot come nearer to it: 4.0 and 4.2 cm beside 5.2.
const COMB_SIDE: (f32, f32) = (0.52, 0.66);
const COMB_SIDE_OF_SIDE: (f32, f32) = (0.66, 0.84);
/// What a side shoot grows in a year against the year before: 5.2 cm after 6.9.
const COMB_SLOWS: (f32, f32) = (0.7, 0.84);
/// Needles on a side shoot, and on a side shoot of one, against the leading shoot's.
const COMB_VIGOUR: [f32; 3] = [1.0, 0.84, 0.72];

/// The cells of the grid that finds the strokes near a point of the card.
const COMB_GRID: (usize, usize) = (48, 64);

/// What a stroke of a fir's card is, in the order they are drawn over one another:
/// the needles that spread to the sides from under the twig, the twig, and the short
/// needles of the upper rank that lie forward over it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CombPart {
    Lower,
    Twig,
    Upper,
    Bud,
}

/// One needle, one year's growth of a twig, or a bud.
struct CombStroke {
    a: Vec2,
    b: Vec2,
    half: f32,
    part: CombPart,
    /// How many years ago the shoot it stands on grew: 0 is this year's.
    year: u32,
    /// Its own share of light and dark, 0 to 1.
    shade: f32,
    /// A twig's: how far its needles reach to either side of it.
    band: f32,
}

impl CombStroke {
    /// Whether it fills a band about it where needles are too small to draw: a twig does,
    /// and a larch's short shoot, whose rosette fills a disc.
    fn banded(&self) -> bool {
        self.part == CombPart::Twig || (self.part == CombPart::Bud && self.band > 0.0)
    }
}

/// The strokes of a card drawn needle by needle (a fir's, a larch's) and, for each
/// cell of a grid over it, those that come near the cell.
struct CombCard {
    strokes: Vec<CombStroke>,
    cells: Vec<Vec<u32>>,
    parts: CardParts,
    /// Half the card's width against its length.
    half: f32,
    /// Half a needle's width: where a texel is wider than a needle, the needles of a
    /// shoot run together.
    needle: f32,
    /// How far of its needles' reach a shoot's band goes then, see `COMB_BAND`.
    band: f32,
    /// How much of its width a needle loses towards its tip.
    tip: f32,
    /// Where along a needle that begins: a fir's keeps its width to a blunt end, a
    /// juniper's narrows from near its foot to a spine.
    point: f32,
    /// How much of its width a bud loses towards its tip: 0 an egg, 1 a point.
    bud: f32,
}

/// The card: a leading shoot of four years and the stub of a fifth, with a pair of
/// side shoots at each year's joint that have grown, and forked, every year since.
/// Lengths, angles and needles vary from a fixed seed: every card is the same picture,
/// and the plant turns them.
fn comb_card() -> &'static CombCard {
    static CARD: std::sync::OnceLock<CombCard> = std::sync::OnceLock::new();
    CARD.get_or_init(|| {
        let half = LeafShape::Comb.aspect() * 0.5;
        let mut strokes = Vec::new();
        let mut r = Rng::new(12);
        // The stub of the year the card is cut in, then four years of leading shoot
        // 11 to 13 cm long, as the photographed one's 11.8.
        let joints = [0.0, 0.06, 0.29, 0.5, 0.74, 0.945];
        let mut dir = Vec2::Y;
        let mut at = Vec2::ZERO;
        for (n, pair) in joints.windows(2).enumerate() {
            let year = (joints.len() - 2 - n) as u32;
            let to = Vec2::new(at.x + dir.x * (pair[1] - pair[0]), pair[1]);
            comb_shoot(&mut strokes, &mut r.fork(), at, to, year, 0);
            if year > 0 {
                let next = joints[n + 2] - pair[1];
                for side in [-1.0f32, 1.0] {
                    let fork = r.range(COMB_FORK.0, COMB_FORK.1).to_radians() * side;
                    let first = next * r.range(COMB_SIDE.0, COMB_SIDE.1);
                    let turned = Vec2::from_angle(-fork).rotate(dir);
                    comb_grow(
                        &mut strokes,
                        &mut r.fork(),
                        to,
                        turned,
                        year,
                        first,
                        1,
                        half,
                    );
                }
                dir = Vec2::from_angle(r.signed() * 0.03).rotate(Vec2::Y);
            }
            at = to;
        }
        let cells = card_cells(&strokes, half);
        let parts = CardParts::new(&strokes, &cells, half, COMB_BAND);
        CombCard {
            strokes,
            cells,
            parts,
            half,
            needle: COMB_HALF,
            band: COMB_BAND,
            tip: 0.2,
            point: 0.6,
            bud: 0.0,
        }
    })
}

/// The shoots of a fir's spray ([`LeafShape::Comb`]) that a builder can stand needles
/// on: the leading shoot and each of its side shoots, from foot to tip in one piece,
/// where it lies on the picture, with the reach of its needles. A piece to each
/// year's growth tripled the triangles of a tree. The weak shoots of a side shoot's
/// side shoot are left out.
pub fn comb_crests() -> &'static [Crest] {
    static CRESTS: OnceLock<Vec<Crest>> = OnceLock::new();
    CRESTS.get_or_init(|| {
        let card = comb_card();
        let on_picture = |q: Vec2| Vec2::new(0.5 + q.x / (2.0 * card.half), 1.0 - q.y);
        let stand = COMB_ANGLE.to_radians().sin();
        // Each year's growth of the leading shoot and of its side shoots.
        let years: Vec<(Vec2, Vec2, f32)> = card
            .strokes
            .iter()
            .filter(|s| s.part == CombPart::Twig && s.band > 0.0)
            .map(|s| (s.a, s.b, s.band / stand))
            .filter(|&(_, _, reach)| reach >= COMB_NEEDLE * COMB_VIGOUR[1] - 1e-6)
            .collect();
        // A year's growth goes on from where the last one ended, nearly straight; a
        // side shoot leaves at 46 degrees or more.
        let goes_on = |from: &(Vec2, Vec2, f32), to: &(Vec2, Vec2, f32)| {
            let (before, after) = (from.1 - from.0, to.1 - to.0);
            from.1.distance(to.0) < 1e-5
                && from.2 == to.2
                && before.angle_to(after).abs() < 20f32.to_radians()
        };
        let mut crests = Vec::new();
        for first in &years {
            if years.iter().any(|before| goes_on(before, first)) {
                continue;
            }
            let mut last = first;
            while let Some(next) = years.iter().find(|next| goes_on(last, next)) {
                last = next;
            }
            if first.0.distance(last.1) >= 2.0 * first.2 {
                crests.push(Crest {
                    from: on_picture(first.0),
                    to: on_picture(last.1),
                    reach: first.2,
                });
            }
        }
        crests
    })
}

/// For each cell of the grid over a card of this `half` width, the strokes that come
/// near it.
fn card_cells(strokes: &[CombStroke], half: f32) -> Vec<Vec<u32>> {
    let mut cells = vec![Vec::new(); COMB_GRID.0 * COMB_GRID.1];
    for (i, s) in strokes.iter().enumerate() {
        let pad = s.half.max(s.band);
        let (low, high) = (s.a.min(s.b) - pad, s.a.max(s.b) + pad);
        let (x0, y0) = comb_cell(low, half);
        let (x1, y1) = comb_cell(high, half);
        for y in y0..=y1 {
            for x in x0..=x1 {
                cells[y * COMB_GRID.0 + x].push(i as u32);
            }
        }
    }
    cells
}

/// Into how many parts each side of a cell of [`COMB_GRID`] is cut, see [`CardParts`].
const COMB_PARTS: usize = 4;

/// The cells of a card's grid cut finer, each part with those strokes of its cell that have
/// a say in what [`card_hit`] finds at a point in it. Any other is further from all of the
/// part than one of these is: it neither covers the point nor comes nearest to it.
struct CardParts {
    /// Where the strokes of each part start in `strokes`, and one more for the end.
    starts: Vec<u32>,
    strokes: Vec<u32>,
}

impl CombCard {
    /// All strokes of the cell `q` is in.
    fn listed(&self, q: Vec2) -> &[u32] {
        let (x, y) = comb_cell(q, self.half);
        &self.cells[y * COMB_GRID.0 + x]
    }
}

impl CardParts {
    fn new(strokes: &[CombStroke], cells: &[Vec<u32>], half: f32, band: f32) -> Self {
        let cell = Vec2::new(2.0 * half / COMB_GRID.0 as f32, 1.0 / COMB_GRID.1 as f32);
        let part = cell / COMB_PARTS as f32;
        // From the middle of a part to its corners, and a little for the rounding.
        let around = part.length() * 0.5 * 1.01 + 1e-5;
        let mut out = Self {
            starts: vec![0],
            strokes: Vec::new(),
        };
        let mut near = Vec::new();
        for (i, listed) in cells.iter().enumerate() {
            let at = Vec2::new((i % COMB_GRID.0) as f32, (i / COMB_GRID.0) as f32);
            for k in 0..COMB_PARTS * COMB_PARTS {
                let step = Vec2::new((k % COMB_PARTS) as f32, (k / COMB_PARTS) as f32);
                let middle = Vec2::new(-half, 0.0) + at * cell + (step + 0.5) * part;
                near.clear();
                near.extend(listed.iter().map(|&i| {
                    let s = &strokes[i as usize];
                    (i, s, segment(middle, s.a, s.b).0)
                }));
                // The furthest the nearest stroke, twig and band can be from a point in
                // this part.
                let (mut edge, mut twig, mut fill) = (f32::MAX, f32::MAX, f32::MAX);
                for &(_, s, far) in &near {
                    let far = far + around;
                    edge = edge.min(far);
                    if s.part == CombPart::Twig {
                        twig = twig.min(far);
                    }
                    if s.banded() {
                        fill = fill.min(far - s.band * band);
                    }
                }
                let tells = |&&(_, s, far): &&(u32, &CombStroke, f32)| {
                    let far = far - around;
                    far - s.half <= edge
                        || (s.part == CombPart::Twig && far <= twig)
                        || (s.banded() && far - s.band * band <= fill)
                };
                out.strokes.extend(near.iter().filter(tells).map(|n| n.0));
                out.starts.push(out.strokes.len() as u32);
            }
        }
        out
    }

    /// The strokes to look at for the point `q` of a card of this `half` width; `None` for
    /// a point off the card.
    fn at(&self, q: Vec2, half: f32) -> Option<&[u32]> {
        let x = (q.x + half) / (2.0 * half) * COMB_GRID.0 as f32;
        let y = q.y * COMB_GRID.1 as f32;
        let on = (0.0..COMB_GRID.0 as f32).contains(&x) && (0.0..COMB_GRID.1 as f32).contains(&y);
        if !on {
            return None;
        }
        let within = |v: f32| ((v.fract() * COMB_PARTS as f32) as usize).min(COMB_PARTS - 1);
        let cell = y as usize * COMB_GRID.0 + x as usize;
        let part = (cell * COMB_PARTS + within(y)) * COMB_PARTS + within(x);
        let (from, to) = (self.starts[part], self.starts[part + 1]);
        Some(&self.strokes[from as usize..to as usize])
    }
}

/// The grid cell of a point of the card, the nearest one for a point off it.
fn comb_cell(q: Vec2, half: f32) -> (usize, usize) {
    let x = ((q.x + half) / (2.0 * half) * COMB_GRID.0 as f32).floor();
    let y = (q.y * COMB_GRID.1 as f32).floor();
    (
        x.clamp(0.0, COMB_GRID.0 as f32 - 1.0) as usize,
        y.clamp(0.0, COMB_GRID.1 as f32 - 1.0) as usize,
    )
}

/// A side shoot of `years` years from `from`: each year it grows on, a little less
/// than the year before, and leaves a pair of side shoots of its own at the joint.
/// A shoot of a shoot of a side shoot is weak, and one of a pair often fails.
#[allow(clippy::too_many_arguments)]
fn comb_grow(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    from: Vec2,
    dir: Vec2,
    years: u32,
    first: f32,
    order: u32,
    half: f32,
) {
    let (mut at, mut dir, mut len) = (from, dir, first);
    for n in 0..years {
        let year = years - 1 - n;
        // Nothing grows off the card: a shoot that would is shorter.
        let room = half - COMB_NEEDLE * COMB_VIGOUR[order.min(2) as usize] - 0.004;
        let mut to = at + dir * len;
        if to.x.abs() > room && dir.x.abs() > 1e-3 {
            let fits = ((room - at.x.abs()) / (to.x.abs() - at.x.abs())).clamp(0.0, 1.0);
            to = at + dir * len * fits;
        }
        to.y = to.y.clamp(0.012, 0.97);
        if (to - at).length() < 4.0 * COMB_MM {
            return;
        }
        comb_shoot(out, &mut r.fork(), at, to, year, order);
        if year > 0 {
            let next = len * r.range(COMB_SLOWS.0, COMB_SLOWS.1);
            for side in [-1.0f32, 1.0] {
                if order >= 2 && r.chance(0.35) {
                    continue;
                }
                let fork = r.range(COMB_FORK.0, COMB_FORK.1).to_radians() * side;
                let first = next * r.range(COMB_SIDE_OF_SIDE.0, COMB_SIDE_OF_SIDE.1);
                let turned = Vec2::from_angle(-fork).rotate(dir);
                comb_grow(out, &mut r.fork(), to, turned, year, first, order + 1, half);
            }
            dir = Vec2::from_angle(r.signed() * 0.07).rotate(dir);
            len = next;
        }
        at = to;
    }
}

/// One year's growth of a shoot from `a` to `b`: its twig, and needles in two ranks
/// to either side. They are shorter at the foot of the year's growth and before its
/// end, and on this year's growth the last of them swing forward round the bud.
fn comb_shoot(out: &mut Vec<CombStroke>, r: &mut Rng, a: Vec2, b: Vec2, year: u32, order: u32) {
    let len = (b - a).length().max(1e-6);
    let along = (b - a) / len;
    let across = along.perp();
    let reach = COMB_NEEDLE * COMB_VIGOUR[order.min(2) as usize];
    let twig = COMB_TWIG * (1.0 + 0.2 * year as f32) * if order == 0 { 1.0 } else { 0.8 };
    out.push(CombStroke {
        a,
        b,
        half: twig,
        part: CombPart::Twig,
        year,
        shade: r.f32(),
        band: reach * COMB_ANGLE.to_radians().sin(),
    });
    for upper in [false, true] {
        let (pitch, part) = if upper {
            (COMB_UPPER_PITCH, CombPart::Upper)
        } else {
            (COMB_PITCH, CombPart::Lower)
        };
        let count = (len / pitch).round().max(1.0) as u32;
        for k in 0..count {
            for side in [-1.0f32, 1.0] {
                let s = (k as f32 + 0.5 + r.signed() * 0.22) / count as f32;
                // Needles lean further forward at the foot of a year's growth, and
                // on this year's they swing forward round the bud.
                let swing = if year == 0 {
                    smoothstep(0.72, 1.0, s)
                } else {
                    0.0
                };
                let forward = (1.0 - 0.5 * swing) * (0.8 + 0.2 * smoothstep(0.0, 0.16, s));
                let (angle, share) = if upper {
                    (
                        COMB_UPPER_ANGLE + r.signed() * 12.0,
                        COMB_UPPER * r.range(0.75, 1.2),
                    )
                } else {
                    // More long needles than short ones.
                    let long = 1.0 - (1.0 - COMB_SHORT) * r.f32().powi(2);
                    (COMB_ANGLE + r.signed() * 5.0, long)
                };
                // Short at the foot of the year's growth and before its end.
                let profile = (0.5 + 0.5 * smoothstep(0.0, 0.2, s))
                    * (1.0 - 0.3 * (1.0 - swing) * smoothstep(0.7, 1.0, s));
                let angle = (angle * forward).to_radians();
                let length = reach * share * profile;
                let half = COMB_HALF * r.range(0.88, 1.1);
                let shade = r.f32();
                if !(0.0..=1.0).contains(&s) {
                    continue;
                }
                let foot =
                    a + along * (s * len) + across * (side * twig * if upper { 0.2 } else { 0.7 });
                let dir = along * angle.cos() + across * (side * angle.sin());
                out.push(CombStroke {
                    a: foot,
                    b: foot + dir * length,
                    half,
                    part,
                    year,
                    shade,
                    band: 0.0,
                });
            }
        }
    }
    if year == 0 {
        out.push(CombStroke {
            a: b - along * (0.5 * COMB_MM),
            b: b + along * (2.5 * COMB_MM),
            half: 1.5 * COMB_MM,
            part: CombPart::Bud,
            year,
            shade: r.f32(),
            band: 0.0,
        });
    }
}

/// Where a point of a fir's card lies among its strokes.
struct CombHit {
    /// How far inside the nearest stroke the point is, negative outside all of them.
    d: f32,
    /// The distance to the nearest twig.
    twig: f32,
    /// The stroke on top at the point, or the nearest one: which, how far along it
    /// (0 to 1) and how far from its middle line (0) to its edge (1).
    on: Option<(&'static CombStroke, f32, f32)>,
}

/// See [`CombHit`]. `texel` is the size of a texel in card lengths: where a texel is
/// wider than a needle, the needles of a shoot run together into the band they fill,
/// as they do to the eye from far off.
fn comb_hit(q: Vec2, texel: f32) -> CombHit {
    card_hit(comb_card(), q, texel)
}

/// See [`CombHit`], for any card drawn needle by needle.
fn card_hit(card: &'static CombCard, q: Vec2, texel: f32) -> CombHit {
    let strokes = card.parts.at(q, card.half);
    card_hit_among(card, strokes.unwrap_or_else(|| card.listed(q)), q, texel)
}

/// [`card_hit`], looking at these strokes only.
fn card_hit_among(card: &'static CombCard, strokes: &[u32], q: Vec2, texel: f32) -> CombHit {
    let mut hit = CombHit {
        d: -1.0,
        twig: f32::MAX,
        on: None,
    };
    let mut top = None;
    let mut band = -1.0f32;
    for &i in strokes {
        let s = &card.strokes[i as usize];
        let (dist, t) = segment(q, s.a, s.b);
        let half = match s.part {
            // A needle is narrow where it leaves the twig and keeps most of its
            // width to a blunt end.
            CombPart::Lower | CombPart::Upper => {
                s.half
                    * (0.55 + 0.45 * smoothstep(0.0, 0.18, t))
                    * (1.0 - card.tip * smoothstep(card.point, 1.0, t))
            }
            CombPart::Twig => {
                hit.twig = hit.twig.min(dist);
                s.half
            }
            CombPart::Bud => {
                s.half
                    * (1.0 - (2.0 * t - 1.0).powi(2) * 0.6)
                    * (1.0 - card.bud * smoothstep(0.45, 1.0, t))
            }
        };
        if s.banded() {
            band = band.max(s.band * card.band - dist);
        }
        let inside = half - dist;
        if inside > hit.d {
            hit.d = inside;
            if top.is_none() {
                hit.on = Some((s, t, (dist / half).min(1.0)));
            }
        }
        if inside > 0.0 && top.is_none_or(|(part, _)| s.part >= part) {
            top = Some((s.part, i));
            hit.on = Some((s, t, dist / half));
        }
    }
    let blur = smoothstep(0.8, 2.0, texel / (2.0 * card.needle));
    hit.d = mix(hit.d, band, blur);
    hit
}

/// A fir twig of the year, yellowish grey-brown ("pale yellow-grey or grey-brown" in
/// the accounts), and one of two years or more, dark under its needles on the
/// photographed shoot. Its bud is light red-brown.
const COMB_TWIG_YOUNG: Rgb = [0.52, 0.47, 0.25];
const COMB_TWIG_OLD: Rgb = [0.2, 0.19, 0.13];
const COMB_BUD: Rgb = [0.42, 0.25, 0.13];

/// A fir's flat shoot in colour: every needle its own dark green, the upper rank a
/// little lighter than the lower, this year's needles lighter than those of the years
/// before, each lit along its middle; the twigs between them yellow-brown, greyer
/// with age, with a red-brown bud at every tip. A card that is not green (a withered
/// one) keeps its own colours and brown twigs.
fn comb_texel(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    if cells > 0.0 {
        return leaf(LeafShape::Comb, color, accent, 1, cells, uv, texel);
    }
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * LeafShape::Comb.aspect() * 0.5, p.y);
    let hit = comb_hit(q, texel);
    let alpha = smoothstep(-texel, texel, hit.d);
    // Texels outside every stroke keep a needle's colour so that filtering does not
    // rim the needles in another one.
    let plain = mix3(color, accent, 0.36);
    let Some((stroke, t, off)) = hit.on.filter(|_| alpha >= 0.02) else {
        return Texel {
            color: plain,
            alpha,
            height: 0.0,
        };
    };
    let green = ((color[1] - color[0].max(color[2])) * 8.0).clamp(0.0, 1.0);
    let round = 1.0 - off * off;
    let (c, height) = match stroke.part {
        CombPart::Twig | CombPart::Bud => {
            let live = if stroke.part == CombPart::Bud {
                COMB_BUD
            } else {
                mix3(
                    COMB_TWIG_YOUNG,
                    COMB_TWIG_OLD,
                    (stroke.year as f32 / 2.0).min(1.0),
                )
            };
            let c = mix3(scale3(SHOOT_BROWN, 0.9), live, green);
            (
                scale3(c, (0.9 + 0.2 * stroke.shade) * (0.8 + 0.2 * round)),
                0.5 + 0.3 * round,
            )
        }
        CombPart::Lower | CombPart::Upper => {
            let upper = stroke.part == CombPart::Upper;
            let years = stroke.year.min(4) as usize;
            let fresh = [0.36, 0.2, 0.13, 0.1, 0.08][years];
            let mut c = mix3(color, accent, fresh);
            if upper {
                // The upper rank is lighter and yellower, most on the youngest growth.
                let pale = mix3(accent, mix3(COMB_TWIG_YOUNG, accent, 1.0 - green), 0.25);
                c = mix3(c, scale3(pale, 1.1), 0.62 - 0.13 * years as f32);
            }
            // Glossy: the edge of a needle that faces the tip of the card is lit and
            // the other dark. Darker at the foot, under the rank above.
            let axis = (stroke.b - stroke.a).normalize_or_zero();
            let gloss = -off * (q - stroke.a).perp_dot(axis).signum() * axis.x;
            let lit = (0.74 + 0.5 * stroke.shade)
                * (0.9 + 0.45 * gloss)
                * (0.78 + 0.26 * smoothstep(0.0, 0.5, t));
            (scale3(c, lit), if upper { 0.5 } else { 0.3 } + 0.35 * round)
        }
    };
    Texel {
        color: c,
        alpha,
        height,
    }
}

/// A larch's hanging branchlet, see [`LeafShape::Rosettes`]: the distance into the
/// nearest needle or twig of [`rosette_card`] and the distance to the nearest twig.
fn rosettes(q: Vec2) -> (f32, f32) {
    let hit = card_hit(rosette_card(), q, 0.0);
    (hit.d, hit.twig)
}

/// A millimetre on a larch's card, for the card of the mature tree, 50 cm long.
const ROSETTE_MM: f32 = 1.0 / 500.0;
/// A needle of a short shoot, and half its width. Published: 23 to 35 mm by 0.5 to
/// 1 mm.
const ROSETTE_NEEDLE: f32 = 28.0 * ROSETTE_MM;
const ROSETTE_HALF: f32 = 0.5 * ROSETTE_MM;
/// The needles of one short shoot. Published: 30 to 40.
const ROSETTE_COUNT: (f32, f32) = (28.0, 38.0);
/// How far apart the short shoots stand along a twig. No account gives it; on
/// photographed branchlets one stands every 0.5 to 0.8 of a needle's length.
const ROSETTE_PITCH: f32 = 17.0 * ROSETTE_MM;
/// A short shoot: how far it stands out of its twig and half its thickness.
/// Published: 3 to 10 mm long.
const ROSETTE_SPUR: (f32, f32) = (4.0 * ROSETTE_MM, 1.7 * ROSETTE_MM);
/// How far to each side of a short shoot's own direction its needles spread where
/// it is seen from the side: they stand in a cup that opens away from the twig.
const ROSETTE_CUP: f32 = 100.0;
/// The single needles of a long shoot: how far apart those to one side stand, at
/// what angle to the shoot and how long against a rosette's. Published: pressed to
/// the shoot or spreading to 45 degrees. The card's spread to 50, give or take 10,
/// and less towards the shoot's end.
const ROSETTE_SINGLE_PITCH: f32 = 4.0 * ROSETTE_MM;
const ROSETTE_SINGLE_ANGLE: f32 = 50.0;
const ROSETTE_SINGLE: f32 = 0.85;
/// Half the width of a twig of the year: a twelfth of a needle's length across on
/// the photographed ones.
const ROSETTE_TWIG: f32 = 1.1 * ROSETTE_MM;
/// How far of a rosette's reach its disc goes where needles are too small to draw.
/// Thirty needles of 1 mm side by side fill half the ring at 0.6 of their length
/// and a third of it at their tips.
const ROSETTE_BAND: f32 = 0.62;
/// What a hanging branchlet grows in a year, the oldest year first: 8 to 11 cm. The
/// last is this year's long shoot.
const ROSETTE_GROWTH: [f32; 5] = [0.22, 0.2, 0.18, 0.16, 0.195];
/// The six branchlets of the card: where each leaves the edge that lies along the
/// branch, as a share of the card's width, and how many years old it is. The first
/// hangs straight, bears no side twigs and has the card's first `ROSETTE_CLEAR` to
/// itself: a tree's whips and its young shoots are cut from it (`LIMP_WHIP` and
/// `LIMP_STRIP` in the conifer).
pub(crate) const ROSETTE_STRINGS: [(f32, usize); 6] = [
    (0.07, 5),
    (0.25, 4),
    (0.42, 5),
    (0.59, 3),
    (0.755, 5),
    (0.92, 4),
];
pub(crate) const ROSETTE_CLEAR: f32 = 0.14;
/// A side twig leaves at the end of a year that is at least two years back: how
/// long the longer of a pair is, by the years since. It hangs no further than
/// `ROSETTE_ROOM` from its branchlet.
const ROSETTE_SIDES: [f32; 3] = [0.13, 0.2, 0.26];
const ROSETTE_ROOM: f32 = 0.075;
/// What a square metre of the card weighs against a card of needles all round their
/// twig. The card's needles, each 1 mm wide, are a quarter of its area. A larch's
/// needle is thin: 117 cm2 to the gram dry, about a quarter of a kilogram fresh to
/// the square metre of needle. As on a fir's card, half as many again lie under
/// those drawn: 0.1 kg to the square metre of card.
pub(crate) const ROSETTE_WEIGHT: f32 = 0.2;

/// The card: six branchlets that hang from the bottom edge of the picture, which
/// lies along the branch, and side twigs that left them at a year's end and hang
/// beside them. Lengths, angles and needles vary from a fixed seed: every card is
/// the same picture, and the plant turns them.
fn rosette_card() -> &'static CombCard {
    static CARD: std::sync::OnceLock<CombCard> = std::sync::OnceLock::new();
    CARD.get_or_init(|| {
        let half = LeafShape::Rosettes.aspect() * 0.5;
        let mut strokes = Vec::new();
        let mut r = Rng::new(7);
        for (n, &(u, years)) in ROSETTE_STRINGS.iter().enumerate() {
            let mut r = r.fork();
            let straight = n == 0;
            let axis = (u * 2.0 - 1.0) * half;
            // A younger branchlet is the last years of an older one.
            let grown = if straight { 1.0 } else { r.range(0.88, 1.0) };
            let mut at = Vec2::new(axis, 0.0);
            for (k, grows) in ROSETTE_GROWTH[ROSETTE_GROWTH.len() - years..]
                .iter()
                .enumerate()
            {
                let year = (years - 1 - k) as u32;
                let sway = if straight { 0.0 } else { r.signed() * 0.012 };
                let to = Vec2::new(
                    (at.x + sway).clamp(axis - 0.02, axis + 0.02),
                    at.y + grows * grown,
                );
                rosette_grow(&mut strokes, &mut r.fork(), at, to, year, 1.0);
                if year > 1 && !straight {
                    for side in [-1.0f32, 1.0] {
                        let mut r = r.fork();
                        // One of a pair often fails.
                        if r.chance(0.3) {
                            continue;
                        }
                        let length = ROSETTE_SIDES[(year as usize - 2).min(2)] * r.range(0.6, 1.0);
                        let lean = r.range(38.0, 55.0).to_radians() * side;
                        let dir = Vec2::from_angle(-lean).rotate(Vec2::Y);
                        rosette_side(&mut strokes, &mut r, to, dir, year, length, axis, half);
                    }
                }
                at = to;
            }
        }
        // Nothing is drawn off the card: a needle that would leave it is cut short.
        let edge = 0.003;
        for s in &mut strokes {
            let d = s.b - s.a;
            let mut fits = 1.0f32;
            for (from, by, low, high) in [
                (s.a.x, d.x, -half + edge, half - edge),
                (s.a.y, d.y, edge, 1.0 - edge),
            ] {
                if from + by > high {
                    fits = fits.min((high - from) / by);
                } else if from + by < low {
                    fits = fits.min((low - from) / by);
                }
            }
            s.b = s.a + d * fits.max(0.0);
        }
        let cells = card_cells(&strokes, half);
        let parts = CardParts::new(&strokes, &cells, half, ROSETTE_BAND);
        CombCard {
            strokes,
            cells,
            parts,
            half,
            needle: ROSETTE_HALF,
            band: ROSETTE_BAND,
            tip: 0.6,
            point: 0.6,
            bud: 0.0,
        }
    })
}

/// A side twig of `years` years from `from`, `length` long in all: each year it grows
/// a little less, and it hangs, so each year's growth points further down the card.
/// It stays within `ROSETTE_ROOM` of its branchlet, which hangs at `axis`.
#[allow(clippy::too_many_arguments)]
fn rosette_side(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    from: Vec2,
    dir: Vec2,
    years: u32,
    length: f32,
    axis: f32,
    half: f32,
) {
    const SLOWS: f32 = 0.8;
    let total: f32 = (0..years).map(|k| SLOWS.powi(k as i32)).sum();
    // Its rosettes keep clear of the straight branchlet's strip and of the card's edge.
    let rosette = ROSETTE_NEEDLE + ROSETTE_SPUR.0 + 0.004;
    let (low, high) = (
        (axis - ROSETTE_ROOM).max((2.0 * ROSETTE_CLEAR - 1.0) * half + rosette),
        (axis + ROSETTE_ROOM).min(half - rosette),
    );
    let (mut at, mut dir) = (from, dir);
    for n in 0..years {
        let year = years - 1 - n;
        let len = length * SLOWS.powi(n as i32) / total;
        // Where its room ends it hangs straight down.
        let mut to = at + dir * len;
        to.x = to.x.clamp(low, high);
        to.y = to.y.min(0.955);
        if (to - at).length() < 6.0 * ROSETTE_MM {
            return;
        }
        rosette_grow(out, &mut r.fork(), at, to, year, 0.9);
        dir = ((to - at).normalize_or(Vec2::Y) + Vec2::Y * 0.8).normalize();
        dir = Vec2::from_angle(r.signed() * 0.06).rotate(dir);
        at = to;
    }
}

/// One year's growth of a twig from `a` to `b`. This year's is a long shoot: single
/// needles set all round it that point towards its tip, and a bud. On older wood
/// those needles are gone and a short shoot stands where each bud was, with its
/// rosette.
fn rosette_grow(out: &mut Vec<CombStroke>, r: &mut Rng, a: Vec2, b: Vec2, year: u32, vigour: f32) {
    let len = (b - a).length().max(1e-6);
    let along = (b - a) / len;
    let across = along.perp();
    let twig = ROSETTE_TWIG * (1.0 + 0.25 * year as f32) * vigour;
    let needle = ROSETTE_NEEDLE * vigour;
    if year > 0 {
        out.push(CombStroke {
            a,
            b,
            half: twig,
            part: CombPart::Twig,
            year,
            shade: r.f32(),
            band: 0.0,
        });
        let count = (len / ROSETTE_PITCH).round().max(1.0) as u32;
        // They stand in a spiral round the twig: each a good third of a turn on.
        let start = r.f32();
        for k in 0..count {
            let s = (k as f32 + 0.5 + r.signed() * 0.25) / count as f32;
            let turn = (start + k as f32 * 0.382 + r.signed() * 0.04) * std::f32::consts::TAU;
            // How far to the side of the twig it stands, and how far towards the eye.
            let (side, near) = turn.sin_cos();
            let foot = a + along * (s * len) + across * (side * twig * 0.6);
            let axis = (across * side + along * 0.45).normalize_or(along);
            let head = foot + axis * (ROSETTE_SPUR.0 * side.abs());
            let (part, thick) = if near > -0.3 {
                (CombPart::Upper, ROSETTE_SPUR.1)
            } else {
                // Behind the twig: its needles show past it, the knob does not.
                (CombPart::Lower, twig * 0.9)
            };
            let count = r.range(ROSETTE_COUNT.0, ROSETTE_COUNT.1) as u32;
            // Seen from the side the cup is a fan; seen into, a star, its needles
            // foreshortened.
            let spread = mix(ROSETTE_CUP, 180.0, near.abs()).to_radians();
            for n in 0..count {
                let at = ((n as f32 + r.f32()) / count as f32 * 2.0 - 1.0) * spread;
                let dir = Vec2::from_angle(at).rotate(axis);
                let long = needle * r.range(0.62, 1.0) * (1.0 - 0.18 * near.abs());
                out.push(CombStroke {
                    a: head,
                    b: head + dir * long,
                    half: ROSETTE_HALF * r.range(0.85, 1.1),
                    part,
                    year,
                    shade: r.f32(),
                    band: 0.0,
                });
            }
            out.push(CombStroke {
                a: foot,
                b: head,
                half: thick,
                part: CombPart::Bud,
                year,
                shade: r.f32(),
                band: needle,
            });
        }
        return;
    }
    let reach = needle * ROSETTE_SINGLE;
    out.push(CombStroke {
        a,
        b,
        half: twig,
        part: CombPart::Twig,
        year,
        shade: r.f32(),
        band: reach * ROSETTE_SINGLE_ANGLE.to_radians().sin(),
    });
    let count = (len / ROSETTE_SINGLE_PITCH).round().max(1.0) as u32;
    for k in 0..count {
        // To either side, and one that lies over the twig.
        for side in [-1.0f32, 1.0, 0.0] {
            let s = (k as f32 + 0.5 + r.signed() * 0.3) / count as f32;
            // Short at the foot of the shoot, and at its end, where they are still
            // growing and stand closer to it.
            let grown =
                (0.6 + 0.4 * smoothstep(0.0, 0.25, s)) * (1.0 - 0.45 * smoothstep(0.6, 1.0, s));
            let open = 1.0 - 0.4 * smoothstep(0.7, 1.0, s);
            let angle = if side == 0.0 {
                r.signed() * 14.0
            } else {
                side * (ROSETTE_SINGLE_ANGLE + r.signed() * 10.0) * open
            };
            let dir = Vec2::from_angle(-angle.to_radians()).rotate(along);
            let foot = a + along * (s * len) + across * (side * twig * 0.6);
            let long = reach * grown * r.range(0.8, 1.1) * if side == 0.0 { 0.8 } else { 1.0 };
            out.push(CombStroke {
                a: foot,
                b: foot + dir * long,
                half: ROSETTE_HALF * r.range(0.85, 1.1),
                part: if side == 0.0 {
                    CombPart::Upper
                } else {
                    CombPart::Lower
                },
                year,
                shade: r.f32(),
                band: 0.0,
            });
        }
    }
    out.push(CombStroke {
        a: b - along * (0.5 * ROSETTE_MM),
        b: b + along * (2.0 * ROSETTE_MM),
        half: 1.3 * ROSETTE_MM,
        part: CombPart::Bud,
        year,
        shade: r.f32(),
        band: 0.0,
    });
}

/// A larch's long shoot of the year, straw yellow ("light yellow to greyish yellow"
/// in the accounts), the grey-brown it turns in two or three years, and a short
/// shoot's dark knob.
const ROSETTE_TWIG_YOUNG: Rgb = [0.62, 0.52, 0.3];
const ROSETTE_TWIG_OLD: Rgb = [0.27, 0.23, 0.18];
const ROSETTE_KNOB: Rgb = [0.21, 0.15, 0.1];

/// A larch's branchlet in colour: every needle its own light green, a long shoot's
/// single needles the lightest, each paler at its foot; the twigs straw yellow in
/// their first year and grey-brown after, with a dark knob under every rosette. A
/// card that is not green (a withered one, or the yellow of autumn) keeps its own
/// colours and brown twigs.
fn rosette_texel(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    if cells > 0.0 {
        return leaf(LeafShape::Rosettes, color, accent, 1, cells, uv, texel);
    }
    let card = rosette_card();
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * card.half, p.y);
    let hit = card_hit(card, q, texel);
    let alpha = smoothstep(-texel, texel, hit.d);
    // Texels outside every stroke keep a needle's colour so that filtering does not
    // rim the needles in another one.
    let plain = mix3(color, accent, 0.4);
    let Some((stroke, t, off)) = hit.on.filter(|_| alpha >= 0.02) else {
        return Texel {
            color: plain,
            alpha,
            height: 0.0,
        };
    };
    let green = ((color[1] - color[0].max(color[2])) * 8.0).clamp(0.0, 1.0);
    let round = 1.0 - off * off;
    let (c, height) = match stroke.part {
        CombPart::Twig | CombPart::Bud => {
            let live = if stroke.part == CombPart::Bud {
                ROSETTE_KNOB
            } else {
                mix3(
                    ROSETTE_TWIG_YOUNG,
                    ROSETTE_TWIG_OLD,
                    (stroke.year as f32 / 2.0).min(1.0),
                )
            };
            let c = mix3(scale3(SHOOT_BROWN, 0.9), live, green);
            (
                scale3(c, (0.9 + 0.2 * stroke.shade) * (0.75 + 0.25 * round)),
                0.5 + 0.3 * round,
            )
        }
        CombPart::Lower | CombPart::Upper => {
            // A long shoot's needles are this summer's, the lightest; a rosette's
            // differ one from the next.
            let fresh = if stroke.year == 0 {
                0.8
            } else {
                0.15 + 0.4 * stroke.shade
            };
            let c = mix3(color, accent, fresh);
            // Needles behind the twig are in the shade of the rest.
            let depth = if stroke.part == CombPart::Lower && stroke.year > 0 {
                0.8
            } else {
                1.0
            };
            let lit = depth
                * (0.84 + 0.3 * stroke.shade)
                * (0.86 + 0.18 * smoothstep(0.0, 0.5, t))
                * (0.85 + 0.15 * round);
            (scale3(c, lit), 0.3 + 0.4 * round)
        }
    };
    Texel {
        color: c,
        alpha,
        height,
    }
}

/// A Douglas fir's shoot, see [`LeafShape::Brush`]: the distance into the nearest
/// needle or twig of [`brush_card`] and the distance to the nearest twig.
fn brush(q: Vec2) -> (f32, f32) {
    let hit = card_hit(brush_card(), q, 0.0);
    (hit.d, hit.twig)
}

/// A millimetre on a Douglas fir's card, for the card of the mature tree, 60 cm long.
const BRUSH_MM: f32 = 1.0 / 600.0;
/// The longest needles of the leading shoot, and half a needle's width. A Douglas
/// fir's needles are 15 to 30 mm long and 1.2 to 1.5 mm wide.
const BRUSH_NEEDLE: f32 = 27.0 * BRUSH_MM;
const BRUSH_HALF: f32 = 0.7 * BRUSH_MM;
/// How far apart the needles that spread to one side of a shoot stand, and how much
/// shorter than the longest one may be.
const BRUSH_PITCH: f32 = 1.9 * BRUSH_MM;
const BRUSH_SHORT: f32 = 0.7;
/// The angle between such a needle and its twig, towards the tip, give or take the
/// second: the needles stand all round the twig, so those seen beside it lie at
/// many angles.
const BRUSH_ANGLE: (f32, f32) = (60.0, 10.0);
/// The needles over the twig point at the eye: how far apart they stand along it,
/// how far to either side of it they lean, and how long they show against the
/// longest.
const BRUSH_OVER_PITCH: f32 = 3.0 * BRUSH_MM;
const BRUSH_OVER_ANGLE: f32 = 26.0;
const BRUSH_OVER: (f32, f32) = (0.45, 0.9);
/// Half the width of a twig of the year.
const BRUSH_TWIG: f32 = 1.0 * BRUSH_MM;
/// How far of its needles' reach a shoot's band goes where needles are too small to
/// draw.
const BRUSH_BAND: f32 = 0.7;
/// A bud: how long, and half its width at its thickest. It is drawn to a point: a
/// Douglas fir's buds are 4 to 10 mm long, sharp and glossy red-brown, where a
/// fir's are blunt.
const BRUSH_BUD: (f32, f32) = (7.0 * BRUSH_MM, 1.6 * BRUSH_MM);
/// The angle a side shoot leaves its parent at.
const BRUSH_FORK: (f32, f32) = (42.0, 62.0);
/// The first year of a side shoot at a year's joint against what its parent grew
/// beyond the joint that year, and of one that stands alone on the growth between
/// two joints. A branch bears few of those: the leading shoot one every
/// `BRUSH_STEP` along it, to one side and the other by turns, a side shoot one in
/// some of its years, and a side shoot of one none.
const BRUSH_SIDE: (f32, f32) = (0.5, 0.72);
const BRUSH_BETWEEN: (f32, f32) = (0.3, 0.5);
const BRUSH_STEP: (f32, f32) = (55.0 * BRUSH_MM, 90.0 * BRUSH_MM);
/// How often a joint bears a third side shoot, under its pair, and how often a side
/// shoot bears one between two of its joints.
const BRUSH_THIRD: f32 = 0.3;
const BRUSH_ALONE: f32 = 0.35;
/// What a side shoot grows in a year against the year before.
const BRUSH_SLOWS: (f32, f32) = (0.72, 0.88);
/// Needles on a side shoot, and on a side shoot of one, against the leading shoot's.
const BRUSH_VIGOUR: [f32; 3] = [1.0, 0.88, 0.76];
/// What a square metre of the card weighs against a card of needles all round their
/// twig, see [`LeafShape::weight`]. The card's needles are 0.3 of its area. A
/// Douglas fir's needle is 53 to 58 cm2 to the gram dry, about 0.4 kg fresh to the
/// square metre of needle. As on a fir's card, half as many again lie under those
/// drawn: 0.18 kg to the square metre of card.
const BRUSH_WEIGHT: f32 = 0.35;

/// The card: a leading shoot of four years and the stub of a fifth, where the fir's
/// card has its own, so that a shoot of one year is found on both at the same place
/// (`FAN_STRIP` in the conifer). Every year's growth but this year's bears side
/// shoots, which have grown, and forked, every year since. Lengths, angles and
/// needles vary from a fixed seed: every card is the same picture, and the plant
/// turns them.
fn brush_card() -> &'static CombCard {
    static CARD: std::sync::OnceLock<CombCard> = std::sync::OnceLock::new();
    CARD.get_or_init(|| {
        let half = LeafShape::Brush.aspect() * 0.5;
        let mut strokes = Vec::new();
        let mut r = Rng::new(31);
        let joints = [0.0, 0.06, 0.29, 0.5, 0.74, 0.945];
        let mut dir = Vec2::Y;
        let mut at = Vec2::ZERO;
        for (n, pair) in joints.windows(2).enumerate() {
            let year = (joints.len() - 2 - n) as u32;
            let to = Vec2::new(at.x + dir.x * (pair[1] - pair[0]), pair[1]);
            brush_shoot(&mut strokes, &mut r.fork(), at, to, year, 0);
            if year > 0 {
                let next = joints[n + 2] - pair[1];
                brush_sides(&mut strokes, &mut r, at, to, year, next, 0, half);
                dir = Vec2::from_angle(r.signed() * 0.03).rotate(Vec2::Y);
            }
            at = to;
        }
        // Nothing shows past the card's edge: a needle that would is left out.
        strokes.retain(|s| {
            [s.a, s.b]
                .iter()
                .all(|p| p.x.abs() <= half && (0.0..=1.0).contains(&p.y))
        });
        let cells = card_cells(&strokes, half);
        let parts = CardParts::new(&strokes, &cells, half, BRUSH_BAND);
        CombCard {
            strokes,
            cells,
            parts,
            half,
            needle: BRUSH_HALF,
            band: BRUSH_BAND,
            tip: 0.55,
            point: 0.6,
            bud: 0.9,
        }
    })
}

/// The side shoots of a year's growth from `a` to `b`, `year` years old, whose
/// shoot grew `next` the year after: a pair at its end, under the bud it ended in,
/// and weaker ones along it, to one side and the other by turns. A shoot of a shoot
/// of a side shoot is weak: it bears none between its joints, and one of a pair
/// often fails.
#[allow(clippy::too_many_arguments)]
fn brush_sides(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    a: Vec2,
    b: Vec2,
    year: u32,
    next: f32,
    order: u32,
    half: f32,
) {
    let len = (b - a).length().max(1e-6);
    let dir = (b - a) / len;
    let mut grow = |r: &mut Rng, at: Vec2, side: f32, share: (f32, f32)| {
        let fork = r.range(BRUSH_FORK.0, BRUSH_FORK.1).to_radians() * side;
        let first = next * r.range(share.0, share.1);
        let turned = Vec2::from_angle(-fork).rotate(dir);
        brush_grow(out, &mut r.fork(), at, turned, year, first, order + 1, half);
    };
    for side in [-1.0f32, 1.0] {
        if order >= 1 && r.chance(0.2 + 0.2 * order as f32) {
            continue;
        }
        let back = r.range(1.0, 5.0) * BRUSH_MM;
        grow(r, b - dir * back.min(0.5 * len), side, BRUSH_SIDE);
    }
    if order >= 2 {
        return;
    }
    let mut side = if r.chance(0.5) { 1.0 } else { -1.0 };
    if r.chance(BRUSH_THIRD) {
        let back = r.range(8.0, 16.0) * BRUSH_MM;
        grow(r, b - dir * back.min(0.6 * len), side, BRUSH_BETWEEN);
        side = -side;
    }
    if order == 1 {
        if r.chance(BRUSH_ALONE) {
            let at = len * r.range(0.35, 0.6);
            grow(r, a + dir * at, side, BRUSH_BETWEEN);
        }
        return;
    }
    let mut along = r.range(0.5, 0.9) * BRUSH_STEP.0;
    while along < len - 0.4 * BRUSH_STEP.0 {
        grow(r, a + dir * along, side, BRUSH_BETWEEN);
        side = -side;
        along += r.range(BRUSH_STEP.0, BRUSH_STEP.1);
    }
}

/// A side shoot of `years` years from `from`: each year it grows on, a little less
/// than the year before, and what it grew bears side shoots of its own.
#[allow(clippy::too_many_arguments)]
fn brush_grow(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    from: Vec2,
    dir: Vec2,
    years: u32,
    first: f32,
    order: u32,
    half: f32,
) {
    let (mut at, mut dir, mut len) = (from, dir, first);
    for n in 0..years {
        let year = years - 1 - n;
        // Nothing grows off the card: a shoot that would is shorter.
        let room = half - BRUSH_NEEDLE * BRUSH_VIGOUR[order.min(2) as usize] - 0.004;
        let mut to = at + dir * len;
        if to.x.abs() > room && dir.x.abs() > 1e-3 {
            let fits = ((room - at.x.abs()) / (to.x.abs() - at.x.abs())).clamp(0.0, 1.0);
            to = at + dir * len * fits;
        }
        to.y = to.y.clamp(0.012, 0.955);
        if (to - at).length() < 5.0 * BRUSH_MM {
            return;
        }
        brush_shoot(out, &mut r.fork(), at, to, year, order);
        if year > 0 {
            let next = len * r.range(BRUSH_SLOWS.0, BRUSH_SLOWS.1);
            brush_sides(out, r, at, to, year, next, order, half);
            dir = Vec2::from_angle(r.signed() * 0.09).rotate(dir);
            len = next;
        }
        at = to;
    }
}

/// One year's growth of a shoot from `a` to `b`: its twig, the needles that spread
/// to either side of it and those over it. They are shorter at the foot of the
/// year's growth and before its end, and on this year's growth the last of them
/// swing forward round the bud.
fn brush_shoot(out: &mut Vec<CombStroke>, r: &mut Rng, a: Vec2, b: Vec2, year: u32, order: u32) {
    let len = (b - a).length().max(1e-6);
    let along = (b - a) / len;
    let across = along.perp();
    let reach = BRUSH_NEEDLE * BRUSH_VIGOUR[order.min(2) as usize];
    let twig = BRUSH_TWIG * (1.0 + 0.25 * year as f32) * if order == 0 { 1.0 } else { 0.8 };
    out.push(CombStroke {
        a,
        b,
        half: twig,
        part: CombPart::Twig,
        year,
        shade: r.f32(),
        band: reach * BRUSH_ANGLE.0.to_radians().sin(),
    });
    // Short at the foot of the year's growth and before its end.
    let profile =
        |s: f32| (0.55 + 0.45 * smoothstep(0.0, 0.15, s)) * (1.0 - 0.4 * smoothstep(0.78, 1.0, s));
    let swing = |s: f32| {
        if year == 0 {
            smoothstep(0.75, 1.0, s)
        } else {
            0.0
        }
    };
    let count = (len / BRUSH_PITCH).round().max(1.0) as u32;
    for k in 0..count {
        for side in [-1.0f32, 1.0] {
            let s = ((k as f32 + 0.5 + r.signed() * 0.3) / count as f32).clamp(0.0, 1.0);
            // More long needles than short ones.
            let long = 1.0 - (1.0 - BRUSH_SHORT) * r.f32().powi(2);
            let angle = (BRUSH_ANGLE.0 + r.signed() * BRUSH_ANGLE.1) * (1.0 - 0.5 * swing(s));
            let angle = angle.to_radians();
            let half = BRUSH_HALF * r.range(0.85, 1.15);
            let shade = r.f32();
            let foot = a + along * (s * len) + across * (side * twig * 0.7);
            let dir = along * angle.cos() + across * (side * angle.sin());
            out.push(CombStroke {
                a: foot,
                b: foot + dir * (reach * long * profile(s)),
                half,
                part: CombPart::Lower,
                year,
                shade,
                band: 0.0,
            });
        }
    }
    let count = (len / BRUSH_OVER_PITCH).round().max(1.0) as u32;
    for k in 0..count {
        let s = ((k as f32 + 0.5 + r.signed() * 0.35) / count as f32).clamp(0.0, 1.0);
        let angle = (r.signed() * BRUSH_OVER_ANGLE * (1.0 - 0.5 * swing(s))).to_radians();
        let share = r.range(BRUSH_OVER.0, BRUSH_OVER.1);
        let half = BRUSH_HALF * r.range(0.85, 1.15);
        let shade = r.f32();
        let foot = a + along * (s * len) + across * (r.signed() * twig * 0.5);
        let dir = along * angle.cos() + across * angle.sin();
        out.push(CombStroke {
            a: foot,
            b: foot + dir * (reach * share * profile(s)),
            half,
            part: CombPart::Upper,
            year,
            shade,
            band: 0.0,
        });
    }
    if year == 0 {
        out.push(CombStroke {
            a: b - along * (0.5 * BRUSH_MM),
            b: b + along * BRUSH_BUD.0,
            half: BRUSH_BUD.1,
            part: CombPart::Bud,
            year,
            shade: r.f32(),
            band: 0.0,
        });
    }
}

/// A Douglas fir's twig of the year, yellow-green turning orange-brown, and one of
/// two years or more, grey-brown. Its bud is a shining red-brown.
const BRUSH_TWIG_YOUNG: Rgb = [0.56, 0.42, 0.2];
const BRUSH_TWIG_OLD: Rgb = [0.4, 0.28, 0.18];
const BRUSH_BUD_RED: Rgb = [0.4, 0.2, 0.1];

/// A Douglas fir's shoot in colour: every needle its own green, this year's lighter
/// than those of the years before, the ones over the twig lit and the ones beside
/// it in their shade; the twigs between them orange-brown, greyer with age, with a
/// red-brown bud at every tip. A card that is not green (a withered one) keeps its
/// own colours and brown twigs.
fn brush_texel(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    if cells > 0.0 {
        return leaf(LeafShape::Brush, color, accent, 1, cells, uv, texel);
    }
    let card = brush_card();
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * card.half, p.y);
    let hit = card_hit(card, q, texel);
    let alpha = smoothstep(-texel, texel, hit.d);
    // Texels outside every stroke keep a needle's colour so that filtering does not
    // rim the needles in another one.
    let plain = mix3(color, accent, 0.36);
    let Some((stroke, t, off)) = hit.on.filter(|_| alpha >= 0.02) else {
        return Texel {
            color: plain,
            alpha,
            height: 0.0,
        };
    };
    let green = ((color[1] - color[0].max(color[2])) * 8.0).clamp(0.0, 1.0);
    let round = 1.0 - off * off;
    let (c, height) = match stroke.part {
        CombPart::Twig | CombPart::Bud => {
            let live = if stroke.part == CombPart::Bud {
                BRUSH_BUD_RED
            } else {
                mix3(
                    BRUSH_TWIG_YOUNG,
                    BRUSH_TWIG_OLD,
                    (stroke.year as f32 / 2.0).min(1.0),
                )
            };
            let c = mix3(scale3(SHOOT_BROWN, 0.9), live, green);
            (
                scale3(c, (0.9 + 0.2 * stroke.shade) * (0.75 + 0.25 * round)),
                0.5 + 0.3 * round,
            )
        }
        CombPart::Lower | CombPart::Upper => {
            let over = stroke.part == CombPart::Upper;
            let years = stroke.year.min(3) as usize;
            let fresh = [0.5, 0.3, 0.2, 0.14][years] + if over { 0.16 } else { 0.0 };
            let c = mix3(color, accent, fresh);
            // The needles beside the twig lie under those over it, darker at the foot.
            let depth = if over { 1.08 } else { 0.96 };
            let lit = depth
                * (0.76 + 0.42 * stroke.shade)
                * (0.8 + 0.24 * smoothstep(0.0, 0.5, t))
                * (0.84 + 0.16 * round);
            (scale3(c, lit), if over { 0.5 } else { 0.3 } + 0.35 * round)
        }
    };
    Texel {
        color: c,
        alpha,
        height,
    }
}

/// A juniper's shoot, see [`LeafShape::Whorls`]: the distance into the nearest
/// needle or twig of [`whorl_card`] and the distance to the nearest twig.
fn whorls(q: Vec2) -> (f32, f32) {
    let hit = card_hit(whorl_card(), q, 0.0);
    (hit.d, hit.twig)
}

/// A millimetre on a juniper's card, for the card of the grown plant, 20 cm long.
const WHORL_MM: f32 = 1.0 / 200.0;
/// The longest needles of the leading shoot, and half a needle's width near its
/// foot. A common juniper's needles are 8 to 20 mm long and 1 to 1.5 mm wide; on
/// shoots photographed by a ruler they are 11 to 15 mm.
const WHORL_NEEDLE: f32 = 13.0 * WHORL_MM;
const WHORL_HALF: f32 = 0.65 * WHORL_MM;
/// How far apart the whorls of three stand along a shoot, and how much shorter
/// than the longest a needle may be. The accounts give 5 to 10 mm between whorls;
/// on the photographed shoots it is 5 to 7.
const WHORL_PITCH: f32 = 5.75 * WHORL_MM;
const WHORL_SHORT: f32 = 0.7;
/// The angle between a needle and its twig, towards the tip, give or take the
/// second: "spreading at nearly right angles".
const WHORL_ANGLE: (f32, f32) = (78.0, 10.0);
/// A juniper's shoot has no bud with scales. The needles at the tip of this year's
/// growth have not spread yet and stand round it in a tuft, at this angle, and are
/// this much of their full length.
const WHORL_TIP: (f32, f32) = (24.0, 0.55);
/// Half the width of a twig of the year.
const WHORL_TWIG: f32 = 0.6 * WHORL_MM;
/// How far of its needles' reach a shoot's band goes where needles are too small
/// to draw. The needles stand apart, so far off a shoot is more gap than needle
/// past half their reach.
const WHORL_BAND: f32 = 0.55;
/// The angle a side shoot leaves its parent at. Each then turns `WHORL_RISE` of
/// the way back towards the leading shoot's heading every year: the side shoots of
/// a juniper ascend.
const WHORL_FORK: (f32, f32) = (24.0, 42.0);
const WHORL_RISE: f32 = 0.45;
/// How far apart the side shoots of a year's growth stand along it, to one side
/// and the other by turns, and a side shoot's first year against that year's
/// growth of its parent.
const WHORL_STEP: (f32, f32) = (6.0 * WHORL_MM, 11.0 * WHORL_MM);
const WHORL_SIDE: (f32, f32) = (0.6, 0.9);
/// What a side shoot grows in a year against the year before.
const WHORL_SLOWS: (f32, f32) = (0.85, 1.0);
/// Needles on a side shoot, and on a side shoot of one, against the leading shoot's.
const WHORL_VIGOUR: [f32; 3] = [1.0, 0.9, 0.8];
/// A needle lives three or four years ("persisting 3 to 4 years"): the share of its
/// needles a year's growth still has, by its age, and the age from which those left
/// are brown.
const WHORL_KEPT: [f32; 5] = [1.0, 1.0, 0.92, 0.6, 0.22];
const WHORL_DEAD: u32 = 4;
/// What a square metre of the card weighs against a card of needles all round
/// their twig, see [`LeafShape::weight`]. The card's needles are 0.30 of its area,
/// drawn as they show: a needle that points at the eye shows short, so they are
/// 0.41 of it laid flat. A juniper's needle is 91 cm2 to the gram dry and holds
/// 1.1 times its dry weight in water, 0.23 kg fresh to the square metre of
/// needle: 0.095 kg to the square metre of card.
const WHORL_WEIGHT: f32 = 0.19;

/// The card: a leading shoot of five years. Every year's growth but this year's
/// bears side shoots, which have grown, and forked, every year since. Lengths,
/// angles and needles vary from a fixed seed: every card is the same picture, and
/// the plant turns them.
fn whorl_card() -> &'static CombCard {
    static CARD: std::sync::OnceLock<CombCard> = std::sync::OnceLock::new();
    CARD.get_or_init(|| {
        let half = LeafShape::Whorls.aspect() * 0.5;
        let mut strokes = Vec::new();
        let mut r = Rng::new(47);
        let joints = [0.0, 0.15, 0.35, 0.55, 0.75, 0.95];
        let mut dir = Vec2::Y;
        let mut at = Vec2::ZERO;
        for (n, pair) in joints.windows(2).enumerate() {
            let year = (joints.len() - 2 - n) as u32;
            let to = Vec2::new(at.x + dir.x * (pair[1] - pair[0]), pair[1]);
            whorl_shoot(&mut strokes, &mut r.fork(), at, to, year, 0);
            if year > 0 {
                whorl_sides(&mut strokes, &mut r, at, to, year, 0, half);
                dir = Vec2::from_angle(r.signed() * 0.05).rotate(Vec2::Y);
            }
            at = to;
        }
        // Nothing shows past the card's edge: a needle that would is left out.
        strokes.retain(|s| {
            [s.a, s.b]
                .iter()
                .all(|p| p.x.abs() <= half && (0.0..=1.0).contains(&p.y))
        });
        let cells = card_cells(&strokes, half);
        let parts = CardParts::new(&strokes, &cells, half, WHORL_BAND);
        CombCard {
            strokes,
            cells,
            parts,
            half,
            needle: WHORL_HALF,
            band: WHORL_BAND,
            tip: 1.0,
            point: 0.3,
            bud: 0.9,
        }
    })
}

/// The side shoots of a year's growth from `a` to `b`, `year` years old: one every
/// `WHORL_STEP` along it, to one side and the other by turns. A side shoot bears
/// fewer, and a side shoot of one none.
fn whorl_sides(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    a: Vec2,
    b: Vec2,
    year: u32,
    order: u32,
    half: f32,
) {
    if order >= 2 {
        return;
    }
    let len = (b - a).length().max(1e-6);
    let dir = (b - a) / len;
    let spread = if order == 0 { 1.0 } else { 1.25 };
    let mut side = if r.chance(0.5) { 1.0 } else { -1.0 };
    let mut along = r.range(0.3, 0.8) * WHORL_STEP.0 * spread;
    while along < len - 0.2 * WHORL_STEP.0 {
        let fork = r.range(WHORL_FORK.0, WHORL_FORK.1).to_radians() * side;
        let first = len * r.range(WHORL_SIDE.0, WHORL_SIDE.1);
        let turned = Vec2::from_angle(-fork).rotate(dir);
        whorl_grow(
            out,
            &mut r.fork(),
            a + dir * along,
            turned,
            year,
            first,
            order + 1,
            half,
        );
        side = -side;
        along += r.range(WHORL_STEP.0, WHORL_STEP.1) * spread;
    }
}

/// A side shoot of `years` years from `from`: each year it grows on, a little less
/// than the year before, turns towards the heading of the leading shoot, and what
/// it grew bears side shoots of its own.
#[allow(clippy::too_many_arguments)]
fn whorl_grow(
    out: &mut Vec<CombStroke>,
    r: &mut Rng,
    from: Vec2,
    dir: Vec2,
    years: u32,
    first: f32,
    order: u32,
    half: f32,
) {
    let (mut at, mut dir, mut len) = (from, dir, first);
    for n in 0..years {
        let year = years - 1 - n;
        // Nothing grows off the card: a shoot that would is shorter.
        let room = half - WHORL_NEEDLE * WHORL_VIGOUR[order.min(2) as usize] - 0.004;
        let mut to = at + dir * len;
        if to.x.abs() > room && dir.x.abs() > 1e-3 {
            let fits = ((room - at.x.abs()) / (to.x.abs() - at.x.abs())).clamp(0.0, 1.0);
            to = at + dir * len * fits;
        }
        to.y = to.y.clamp(0.012, 0.95);
        if (to - at).length() < 4.0 * WHORL_MM {
            return;
        }
        whorl_shoot(out, &mut r.fork(), at, to, year, order);
        if year > 0 {
            whorl_sides(out, r, at, to, year, order, half);
            let up = dir.angle_to(Vec2::Y);
            dir = Vec2::from_angle(up * WHORL_RISE + r.signed() * 0.08).rotate(dir);
            len *= r.range(WHORL_SLOWS.0, WHORL_SLOWS.1);
        }
        at = to;
    }
}

/// One year's growth of a shoot from `a` to `b`: its twig and its whorls of three
/// needles. Each whorl is turned about the twig from the one before, so that its
/// needles stand over the gaps of that one. A needle shows as long as it lies
/// across the line of sight: one that points at the eye is a stub over the twig,
/// and one that points away a stub behind it. The needles at the tip of this
/// year's growth stand round it in a tuft.
fn whorl_shoot(out: &mut Vec<CombStroke>, r: &mut Rng, a: Vec2, b: Vec2, year: u32, order: u32) {
    let len = (b - a).length().max(1e-6);
    let along = (b - a) / len;
    let across = along.perp();
    let reach = WHORL_NEEDLE * WHORL_VIGOUR[order.min(2) as usize];
    let twig = WHORL_TWIG * (1.0 + 0.35 * year as f32) * if order == 0 { 1.0 } else { 0.85 };
    out.push(CombStroke {
        a,
        b,
        half: twig,
        part: CombPart::Twig,
        year,
        shade: r.f32(),
        band: reach * WHORL_ANGLE.0.to_radians().sin(),
    });
    let kept = WHORL_KEPT[(year as usize).min(WHORL_KEPT.len() - 1)];
    let tuft = |s: f32| {
        if year == 0 {
            smoothstep(0.7, 1.0, s)
        } else {
            0.0
        }
    };
    let count = (len / WHORL_PITCH).round().max(1.0) as u32;
    let mut turn = r.f32() * std::f32::consts::TAU;
    // One more whorl closes this year's growth: the tuft at its very tip.
    let whorls = if year == 0 { count + 1 } else { count };
    for k in 0..whorls {
        let s = ((k as f32 + 0.5 + r.signed() * 0.2) / count as f32).min(1.0);
        turn += std::f32::consts::FRAC_PI_3 + r.signed() * 0.4;
        for n in 0..3 {
            let azimuth = turn + n as f32 * std::f32::consts::TAU / 3.0 + r.signed() * 0.2;
            let long = 1.0 - (1.0 - WHORL_SHORT) * r.f32().powi(2);
            let wide = WHORL_ANGLE.0 + r.signed() * WHORL_ANGLE.1;
            let half = WHORL_HALF * r.range(0.85, 1.15);
            let shade = r.f32();
            if !r.chance(kept) {
                continue;
            }
            let closed = tuft(s);
            let angle = mix(wide, WHORL_TIP.0 * (0.5 + 0.5 * long), closed).to_radians();
            let grown = mix(1.0, WHORL_TIP.1, closed) * (0.8 + 0.2 * smoothstep(0.0, 0.12, s));
            let (sideways, towards) = (azimuth.sin(), azimuth.cos());
            let foot = a + along * (s * len) + across * (sideways * twig * 0.8);
            let dir = along * angle.cos() + across * (sideways * angle.sin());
            out.push(CombStroke {
                a: foot,
                b: foot + dir * (reach * long * grown),
                half,
                part: if towards >= 0.0 {
                    CombPart::Upper
                } else {
                    CombPart::Lower
                },
                year,
                shade,
                // A needle's band of wax is on the face it turns to the tip of its
                // shoot: one that points away from the eye shows it, one that points
                // at the eye shows its green keel.
                band: (0.7 - 0.3 * towards).clamp(0.0, 1.0),
            });
        }
    }
}

/// A juniper's twig of the year, yellow-green with three ridges, and one of two
/// years or more, red-brown. The wax of a needle's band, and a dead needle.
const WHORL_TWIG_YOUNG: Rgb = [0.58, 0.52, 0.28];
const WHORL_TWIG_OLD: Rgb = [0.48, 0.32, 0.18];
const WHORL_WAX: Rgb = [0.8, 0.86, 0.78];
const WHORL_DRY: Rgb = [0.5, 0.33, 0.17];

/// A juniper's shoot in colour: every needle its own grey-green with a pale band
/// of wax down its middle where it shows that face, this year's lighter than those
/// of the years before, and the few left on the oldest wood brown; the twigs
/// yellow-green, red-brown with age. A card that is not green (a withered one)
/// keeps its own colours and brown twigs.
fn whorl_texel(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    if cells > 0.0 {
        return leaf(LeafShape::Whorls, color, accent, 1, cells, uv, texel);
    }
    let card = whorl_card();
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * card.half, p.y);
    let hit = card_hit(card, q, texel);
    let alpha = smoothstep(-texel, texel, hit.d);
    // Texels outside every stroke keep a needle's colour so that filtering does not
    // rim the needles in another one.
    let plain = mix3(color, accent, 0.3);
    let Some((stroke, t, off)) = hit.on.filter(|_| alpha >= 0.02) else {
        return Texel {
            color: plain,
            alpha,
            height: 0.0,
        };
    };
    let green = ((color[1] - color[0].max(color[2])) * 8.0).clamp(0.0, 1.0);
    let round = 1.0 - off * off;
    let (c, height) = match stroke.part {
        CombPart::Twig | CombPart::Bud => {
            let live = mix3(
                WHORL_TWIG_YOUNG,
                WHORL_TWIG_OLD,
                (stroke.year as f32 / 2.0).min(1.0),
            );
            let c = mix3(scale3(SHOOT_BROWN, 0.9), live, green);
            (
                scale3(c, (0.9 + 0.2 * stroke.shade) * (0.75 + 0.25 * round)),
                0.5 + 0.3 * round,
            )
        }
        CombPart::Lower | CombPart::Upper => {
            let over = stroke.part == CombPart::Upper;
            let years = stroke.year.min(3) as usize;
            let fresh = [0.36, 0.2, 0.12, 0.08][years];
            let c = mix3(color, accent, fresh);
            // The band lies down the middle of the needle, between green margins,
            // from its foot to short of its spine.
            let band = stroke.band
                * (1.0 - smoothstep(0.45, 0.8, off))
                * smoothstep(0.03, 0.15, t)
                * (1.0 - smoothstep(0.82, 0.98, t));
            let c = mix3(c, mix3(accent, WHORL_WAX, 0.75), 0.8 * band * green);
            let c = if stroke.year >= WHORL_DEAD {
                mix3(c, WHORL_DRY, 0.9 * green)
            } else {
                c
            };
            // The needles behind the twig lie in the shade of those before it.
            let depth = if over { 1.06 } else { 0.9 };
            let lit = depth
                * (0.78 + 0.4 * stroke.shade)
                * (0.84 + 0.2 * smoothstep(0.0, 0.5, t))
                * (0.86 + 0.14 * round);
            (scale3(c, lit), if over { 0.5 } else { 0.3 } + 0.35 * round)
        }
    };
    Texel {
        color: c,
        alpha,
        height,
    }
}

/// Long needles fanning out from a point near the base, of uneven length and spread,
/// over a short stub of shoot.
fn tuft(q: Vec2, aspect: f32) -> (f32, f32) {
    let root = TUFT_ROOT;
    let shoot = segment(q, Vec2::ZERO, root + Vec2::new(0.0, 0.06)).0;
    let mut best = 0.016 * (1.0 - q.y * 2.0).max(0.4) - shoot;
    let mut vein = shoot;
    for i in 0..TUFT_NEEDLES {
        let (tip, _) = tuft_needle(i, aspect);
        let (d, along) = segment(q, root, tip);
        let w = 0.0055 * (1.0 - along * 0.85);
        best = best.max(w - d);
        vein = vein.min(d);
    }
    (best, vein)
}

/// Needles in a tuft, and where they fan out from.
const TUFT_NEEDLES: u32 = 34;
const TUFT_ROOT: Vec2 = Vec2::new(0.0, 0.1);

/// The tip of needle `i` of a tuft, and how old it is: 0 for this year's in the
/// middle of the fan, pointing on along the shoot, to 1 for the oldest at its sides.
fn tuft_needle(i: u32, aspect: f32) -> (Vec2, f32) {
    let half = aspect * 0.5 * 0.97;
    let k = i as f32;
    // A fixed scatter: every tuft is the same picture, the plant turns them.
    let jitter = (k * 12.9898).sin() * 43_758.547;
    let jitter = jitter - jitter.floor();
    let spread = (k + 0.5) / TUFT_NEEDLES as f32 * 2.0 - 1.0 + (jitter - 0.5) * 0.06;
    let length = 0.62 + 0.3 * jitter;
    let dir = Vec2::new(spread * half / length.max(0.1), 1.0).normalize();
    let tip = TUFT_ROOT + dir * length * (1.0 - 0.1 * spread.abs());
    let age = (spread.abs() + (jitter - 0.5) * 0.3).clamp(0.0, 1.0);
    (tip, age)
}

/// A tuft of needles, each its own shade by its age (see [`tuft_needle`]): the young
/// ones in the middle brighter and, on a green tuft, a more vivid green; the old ones
/// at the sides darker, the very oldest yellowing a little. A tuft that is not green
/// (a withered one) only gets lighter and darker.
fn tuft_texel(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    let aspect = LeafShape::Tuft.aspect();
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * aspect * 0.5, p.y);
    let mut nearest = (f32::MAX, 0.5);
    for i in 0..TUFT_NEEDLES {
        let (tip, age) = tuft_needle(i, aspect);
        let d = segment(q, TUFT_ROOT, tip).0;
        if d < nearest.0 {
            nearest = (d, age);
        }
    }
    let age = nearest.1;
    let green = ((color[1] - color[0].max(color[2])) * 8.0).clamp(0.0, 1.0);
    let young = smoothstep(0.4, 0.1, age);
    let fresh = mix3(
        scale3(color, 1.15),
        scale3(mix3(color, YOUNG_NEEDLE, 0.5), 1.1),
        green,
    );
    let fresh_tip = mix3(
        scale3(accent, 1.1),
        mix3(accent, YOUNG_NEEDLE_TIP, 0.5),
        green,
    );
    let mut c = mix3(color, fresh, young);
    let mut a = mix3(accent, fresh_tip, young);
    let old = smoothstep(0.6, 1.0, age);
    c = scale3(c, 1.0 - 0.25 * old);
    a = scale3(a, 1.0 - 0.15 * old);
    let yellowing = smoothstep(0.9, 1.0, age) * green * 0.4;
    c = mix3(c, [0.5, 0.46, 0.2], yellowing);
    leaf(LeafShape::Tuft, c, a, 1, cells, uv, texel)
}

/// A central rib with `count` leaflets on each side. `forward` is how far each leaflet
/// tip leans towards the frond tip, `width` the leaflet half-width, `length` the leaflet
/// length profile along the frond (0 base, 1 tip).
fn pinnate(
    q: Vec2,
    aspect: f32,
    count: f32,
    rib: f32,
    forward: f32,
    width: f32,
    length: impl Fn(f32) -> f32,
) -> (f32, f32) {
    let reach = aspect * 0.5 * 0.96;
    let rib_d = segment(q, Vec2::ZERO, Vec2::new(0.0, 0.97)).0;
    let mut best = rib * 0.5 * (1.0 - q.y * 0.7) - rib_d;
    let mut vein = rib_d;
    let x = q.x.abs();
    // Only the leaflets near this height can cover the point.
    let centre = (q.y * count).floor();
    let span = (forward * count).ceil() + 1.0;
    let mut i = (centre - span).max(1.0);
    while i <= (centre + 1.0).min(count) {
        let t = i / (count + 1.0);
        let len = reach * length(t);
        let a = Vec2::new(0.0, t * 0.95);
        let b = Vec2::new(len, t * 0.95 + forward * (0.6 + 0.4 * length(t)));
        let (d, along) = segment(Vec2::new(x, q.y), a, b);
        let w = width
            * (std::f32::consts::PI * (0.08 + 0.92 * along))
                .sin()
                .max(0.0)
                .powf(0.6);
        best = best.max(w - d);
        vein = vein.min(d);
        i += 1.0;
    }
    (best, vein)
}

/// Width over length of a leaf card with `spray` leaves of `shape` on it.
pub fn leaf_card_aspect(shape: LeafShape, spray: u32) -> f32 {
    if spray > 1 {
        spray_aspect(shape)
    } else {
        shape.aspect()
    }
}

const SPRAY_ASPECT: f32 = 0.9;
/// A hawthorn's shoot card is narrower: its leaves are small and reach no further to
/// its sides than this leaves room for.
const CLEFT_CARD: f32 = 0.6;

/// Width of a spray's card divided by its length.
fn spray_aspect(shape: LeafShape) -> f32 {
    match shape {
        LeafShape::Cleft => CLEFT_CARD,
        LeafShape::Pinnate => ROSE_CARD,
        LeafShape::Paired => BOX_CARD,
        LeafShape::Spined => HOLLY_CARD,
        LeafShape::Palmate => CURRANT_CARD,
        LeafShape::Digitate => 1.0,
        LeafShape::Crenate => SPINDLE_ASPECT,
        LeafShape::Lobed => LOBED_ASPECT,
        LeafShape::Serrate => APPLE_ASPECT,
        LeafShape::FiveLobed => MAPLE_ASPECT,
        LeafShape::DoubleSerrate => CHERRY_ASPECT,
        LeafShape::Trailing => WILLOW_CARD,
        _ => SPRAY_ASPECT,
    }
}

/// The outline of a heart leaf.
struct Heart {
    /// How far the lobes hang below the joint of stalk and blade, and how far the
    /// drawn-out tip reaches past the rounded end, both against the distance from
    /// the joint to that end.
    drop: f32,
    tip: f32,
    /// How wide the blade is against a plain heart of its length.
    wide: f32,
    /// A leaf's stalk on its shoot, in leaf lengths. A linden's is long and thin, so
    /// its blades hang clear of the twig.
    stalk: f32,
}

const HEART: Heart = Heart {
    drop: 0.125,
    tip: 0.17,
    wide: 0.96,
    stalk: 0.3,
};

/// A rhombic leaf: how far along its blade it is widest, and how many teeth one
/// side carries from there to the tip.
const RHOMBIC: (f32, f32) = (0.31, 17.0);

/// A birch's leaf: how far along its blade it is widest, how many side veins one side
/// has, and how steeply they rise.
const DELTOID: (f32, f32, f32) = (0.24, 7.0, 0.42);

/// The side veins of a notched leaf: how many pairs, and how steeply they rise.
const NOTCHED_VEINS: (f32, f32) = (7.0, 0.4);
/// The notch in its blunt end: how deep, and half its width, in leaf lengths.
const NOTCH: (f32, f32) = (0.03, 0.07);

/// A shoot whose leaves hang out on stalks, clear of the twig and of each other.
struct Stalked {
    /// A leaf's stalk, in leaf lengths.
    stalk: f32,
    /// Half the twig's width, in card lengths, and how far it turns at each leaf.
    twig: f32,
    turn: f32,
    /// How much of a leaf's width two leaves of one side keep between them: under 1
    /// they overlap a little.
    fit: f32,
    /// How far the lowest leaf stands off the shoot, in degrees, and how much closer to
    /// it the last one does.
    lean: (f32, f32),
    /// The colour of the shoot of the year.
    bark: Rgb,
}

/// The stalked shoot of `shape`, for the shapes that have one. A linden's twig is
/// thin and red where the sun reaches it. An alder's is stouter, straighter and
/// brown, reddish in the sun. A poplar's is straight and yellow-brown, and its
/// leaves hang clear of each other on stalks over half as long as their blades.
fn stalked(shape: LeafShape) -> Option<Stalked> {
    match shape {
        LeafShape::Heart => Some(Stalked {
            stalk: HEART.stalk,
            twig: 0.0038,
            turn: 0.011,
            fit: 0.96,
            lean: (68.0, 16.0),
            bark: LIME_SHOOT,
        }),
        LeafShape::Notched => Some(Stalked {
            stalk: 0.25,
            twig: 0.005,
            turn: 0.004,
            fit: 0.8,
            lean: (68.0, 16.0),
            bark: ALDER_SHOOT,
        }),
        // A poplar's stalk is nearly as long as its blade and flattened, so the
        // blades hang well clear of the twig and of each other.
        LeafShape::Rhombic => Some(Stalked {
            stalk: 0.6,
            twig: 0.0045,
            turn: 0.004,
            fit: 0.82,
            lean: (68.0, 16.0),
            bark: POPLAR_SHOOT,
        }),
        // A birch's shoots are the thinnest of all, and its stalks a third as long as
        // the blades. The leaves point down along a shoot that hangs.
        LeafShape::Deltoid => Some(Stalked {
            stalk: 0.36,
            twig: 0.0032,
            turn: 0.004,
            fit: 0.7,
            lean: (50.0, 14.0),
            bark: BIRCH_SHOOT,
        }),
        _ => None,
    }
}

/// How many leaves of `shape` a card draws when asked for `spray`. A zigzag shoot
/// holds up to twenty-six: an old hornbeam's grows to eleven, an old linden's to
/// twelve, an old alder's to thirteen, an old poplar's to twenty and an old
/// elm's to twenty-six. The other sprays are full at nine. The editor offers as
/// many.
fn spray_count(shape: LeafShape, spray: u32) -> u32 {
    spray.min(match shape {
        LeafShape::Paired => BOX_MOST,
        LeafShape::Spined => HOLLY_MOST,
        LeafShape::Palmate => CURRANT_MOST,
        LeafShape::Trailing => WILLOW_MOST,
        LeafShape::Digitate | LeafShape::Crenate => 1,
        _ if shape.tufted() => 1,
        _ if shape.zigzag() => 26,
        _ => 9,
    })
}

/// The side veins of a pleated leaf: how many pairs, and how steeply they rise.
const PLEATS: (f32, f32) = (12.0, 0.34);
/// Those of a wych elm's leaf.
const OBLIQUE_VEINS: (f32, f32) = (15.0, 0.3);

/// Where the point `p` of a leaf with these side `veins` lies between two of them, 0
/// on a vein to 1 on the next towards the tip. The blade is folded there: it rises
/// from the lower vein and falls to the upper one.
fn pleat((veins, slant): (f32, f32), p: Vec2) -> f32 {
    let stalk = 0.07;
    let s = ((p.y - stalk) / (1.0 - stalk)).clamp(0.0, 1.0);
    let k = (s - p.x.abs() * slant) * veins;
    k - k.floor()
}

/// The shoot of a spray of `count` leaves of `shape` on two sides: where it ends, and
/// how long its leaves are, in card lengths. The leaves of one side stand clear of one
/// another, so the more of them there are the smaller each is.
fn toothed_shoot(shape: LeafShape, count: u32) -> (f32, f32) {
    if let Some(on) = stalked(shape) {
        // A heart is as wide as long and hangs out on its stalk at about sixty
        // degrees, so two leaves of one side clear each other when twice the gap
        // between leaves, seen across them, is a leaf's width and a little air.
        // The shoot is what the tip leaf and its stalk leave of the card. An
        // alder's racquet is nearly as wide and stands the same way, on a shorter
        // stalk and closer to its neighbour.
        let lean = (on.lean.0 - on.lean.1 * 0.5).to_radians().sin();
        // To three places, as the shoots drawn before the birch's have it.
        let lean = (lean * 1000.0).round() / 1000.0;
        let reach = 1.0 + on.stalk;
        let gaps = count.saturating_sub(1).max(1) as f32;
        let len =
            (2.0 * lean * (0.99 - STALKED_FIRST) / (gaps * on.fit + 2.0 * lean * reach)).min(0.36);
        return (0.99 - reach * len, len);
    }
    let between = 0.63 / count.saturating_sub(1).max(1) as f32;
    // Up to eleven leaves none is shorter than a fifth of the card. Past that they
    // go on shrinking with the gap, which is how an old tree's shoot carries more
    // and smaller leaves on a card of the same length.
    let least = if count > 11 { 0.13 } else { 0.2 };
    // An elm's leaves are long for the gaps between them and lie over one another.
    let (reach, most) = if shape == LeafShape::Oblique {
        (5.0, 0.38)
    } else {
        (2.9, 0.36)
    };
    let len = (between * reach).clamp(least, most);
    ((0.99 - len).min(0.72), len)
}

/// How far up the card the lowest leaf of a stalked shoot leaves it: its blade hangs
/// back a little and needs the room.
const STALKED_FIRST: f32 = 0.06;

/// Where side leaf `i` (from 1) of a spray of `count` leaves of `shape` leaves its
/// shoot, and on which side: the shoot turns at every leaf, away from it. A stalked
/// shoot turns half as far or less.
fn toothed_node(shape: LeafShape, count: u32, i: u32) -> (Vec2, f32) {
    let (top, _) = toothed_shoot(shape, count);
    let k = (i - 1) as f32 / count.saturating_sub(1).max(1) as f32;
    let sign = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
    let (turn, first) = match stalked(shape) {
        Some(on) => (on.turn, STALKED_FIRST),
        // An elm's shoot is nearly straight.
        None if shape == LeafShape::Oblique => (0.008, 0.05),
        None => (0.022, 0.05),
    };
    (Vec2::new(sign * turn, first + (top - first) * k), sign)
}

/// How far `q` is from the zigzag shoot of a spray of `count` leaves of `shape`.
fn toothed_twig(shape: LeafShape, count: u32, q: Vec2) -> f32 {
    let (top, _) = toothed_shoot(shape, count);
    let mut nearest = f32::MAX;
    let mut from = Vec2::ZERO;
    for i in 1..count {
        let (to, _) = toothed_node(shape, count, i);
        nearest = nearest.min(segment(q, from, to).0);
        from = to;
    }
    nearest.min(segment(q, from, Vec2::new(0.0, top)).0)
}

/// The right half of a large hawthorn leaf's outline, from its stalk to its tip: across
/// from the midrib and along it, in leaf lengths. A long wedge with entire sides, then
/// two pairs of lobes and an end lobe, each widest near its blunt, toothed end. The
/// notches between them are open and reach two thirds of the way in and more.
const CLEFT_LARGE: &[(f32, f32)] = &[
    (0.016, 0.0),
    (0.035, 0.08),
    (0.085, 0.145),
    (0.17, 0.195),
    (0.27, 0.235),
    (0.365, 0.28),
    (0.425, 0.319),
    (0.438, 0.345),
    (0.478, 0.372),
    (0.466, 0.402),
    (0.5, 0.445),
    (0.474, 0.465),
    (0.478, 0.51),
    (0.43, 0.503),
    (0.35, 0.49),
    (0.255, 0.468),
    (0.17, 0.443),
    (0.138, 0.452),
    (0.155, 0.495),
    (0.21, 0.548),
    (0.28, 0.598),
    (0.335, 0.64),
    (0.342, 0.672),
    (0.382, 0.702),
    (0.362, 0.737),
    (0.38, 0.79),
    (0.341, 0.8),
    (0.325, 0.848),
    (0.28, 0.823),
    (0.21, 0.772),
    (0.148, 0.722),
    (0.112, 0.704),
    (0.106, 0.73),
    (0.13, 0.785),
    (0.16, 0.835),
    (0.176, 0.872),
    (0.155, 0.895),
    (0.158, 0.94),
    (0.114, 0.945),
    (0.098, 0.985),
    (0.055, 0.975),
    (0.03, 1.0),
    (0.0, 0.992),
];
/// The same of a small leaf, the lowest of a spur's: a longer wedge and one pair of
/// lobes.
const CLEFT_SMALL: &[(f32, f32)] = &[
    (0.016, 0.0),
    (0.035, 0.1),
    (0.08, 0.21),
    (0.155, 0.32),
    (0.25, 0.42),
    (0.34, 0.5),
    (0.39, 0.548),
    (0.386, 0.582),
    (0.425, 0.622),
    (0.4, 0.65),
    (0.41, 0.705),
    (0.365, 0.71),
    (0.35, 0.755),
    (0.3, 0.735),
    (0.22, 0.69),
    (0.165, 0.668),
    (0.152, 0.69),
    (0.18, 0.75),
    (0.21, 0.805),
    (0.222, 0.842),
    (0.198, 0.865),
    (0.2, 0.915),
    (0.152, 0.92),
    (0.132, 0.965),
    (0.08, 0.957),
    (0.045, 0.998),
    (0.0, 0.985),
];
/// The side veins of the two, each curving outwards to the end of a lobe. The short
/// ones run along a lobe's flank.
const CLEFT_LARGE_VEINS: &[&[(f32, f32)]] = &[
    &[(0.0, 0.06), (0.09, 0.18), (0.25, 0.32), (0.47, 0.44)],
    &[(0.0, 0.34), (0.07, 0.47), (0.19, 0.62), (0.35, 0.77)],
    &[(0.17, 0.252), (0.32, 0.315), (0.44, 0.35)],
    &[(0.11, 0.52), (0.22, 0.6), (0.34, 0.67)],
    &[(0.0, 0.66), (0.05, 0.78), (0.13, 0.91)],
];
const CLEFT_SMALL_VEINS: &[&[(f32, f32)]] = &[
    &[(0.0, 0.12), (0.08, 0.32), (0.2, 0.5), (0.35, 0.65)],
    &[(0.0, 0.55), (0.07, 0.71), (0.17, 0.87)],
];

/// A hawthorn leaf at `q`, in leaf lengths, with `x` across from the midrib and the
/// blade's foot at the origin: how far inside its outline `q` is, and how far from a
/// vein. Away from the leaf it is only known to be outside.
fn cleft_blade(q: Vec2, large: bool) -> (f32, f32) {
    const MARGIN: f32 = 0.08;
    let q = Vec2::new(q.x.abs(), q.y);
    if q.x > 0.5 + MARGIN || !(-MARGIN..=1.0 + MARGIN).contains(&q.y) {
        return (-MARGIN, f32::MAX);
    }
    let (rim, veins) = if large {
        (CLEFT_LARGE, CLEFT_LARGE_VEINS)
    } else {
        (CLEFT_SMALL, CLEFT_SMALL_VEINS)
    };
    let at = |&(x, y): &(f32, f32)| Vec2::new(x, y);
    // Whether the segment can lie closer to `q` than `than`.
    let near = |a: Vec2, b: Vec2, than: f32| {
        a.x.min(b.x) - q.x < than
            && q.x - a.x.max(b.x) < than
            && a.y.min(b.y) - q.y < than
            && q.y - a.y.max(b.y) < than
    };
    // Further than this from the rim, how far does not matter.
    let mut off = 2.0 * MARGIN;
    // `q` is inside if the rim crosses the line from it away from the midrib an odd
    // number of times.
    let mut inside = false;
    for pair in rim.windows(2) {
        let (a, b) = (at(&pair[0]), at(&pair[1]));
        if near(a, b, off) {
            off = off.min(segment(q, a, b).0);
        }
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    if !inside {
        return (-off, f32::MAX);
    }
    // The midrib thins towards the tip; a side vein is fainter, the short ones most.
    let mut vein = q.x * (1.0 + q.y);
    for line in veins {
        let faint = if line.len() > 3 { 0.004 } else { 0.008 };
        for pair in line.windows(2) {
            let (a, b) = (at(&pair[0]), at(&pair[1]));
            if near(a, b, (vein - faint) / 1.4) {
                vein = vein.min(segment(q, a, b).0 * 1.4 + faint);
            }
        }
    }
    (off, vein)
}

/// A single hawthorn leaf on a short stalk, see [`leaf_outline`].
fn cleft(p: Vec2) -> (f32, f32) {
    const STALK: f32 = 0.08;
    let q = Vec2::new(p.x * LeafShape::Cleft.aspect() * 0.5, p.y);
    let (d, vein) = cleft_blade((q - Vec2::new(0.0, STALK)) / (1.0 - STALK), true);
    let stalk = 0.012 - segment(q, Vec2::ZERO, Vec2::new(0.0, STALK + 0.03)).0;
    ((d * (1.0 - STALK)).max(stalk), vein)
}

/// How much finer a vein is drawn on a hawthorn's card than on a single leaf.
const CLEFT_FINE: f32 = 4.5;
/// Where a hawthorn's card turns from last year's wood to this year's growth, and where
/// the shoot ends.
const CLEFT_OLD: f32 = 0.4;
const CLEFT_TIP: f32 = 0.87;
/// The thorns on a hawthorn's card: where each leaves the shoot, to which side, and how
/// long it is: one on each year's wood.
const CLEFT_THORNS: [(f32, f32, f32); 2] = [(CLEFT_OLD + 0.085, -1.0, 0.06), (0.2, -1.0, 0.07)];
/// Last year's wood of a hawthorn's shoot is grey-brown. This year's is red-brown at its
/// foot and still green at its tip.
const CLEFT_OLD_WOOD: Rgb = [0.42, 0.37, 0.3];
const CLEFT_NEW_WOOD: Rgb = [0.36, 0.22, 0.13];
const CLEFT_GREEN_WOOD: Rgb = [0.36, 0.44, 0.14];
const CLEFT_THORN: Rgb = [0.33, 0.2, 0.13];

/// How a hawthorn's card shares out `count` leaves: how many spur shoots there are on
/// last year's wood, how many leaves they carry together, and how many single leaves
/// stand on this year's growth. The last leaf is the one at the tip.
fn cleft_shares(count: u32) -> (u32, u32, u32) {
    let side = count.saturating_sub(1);
    let singles = ((side as f32 * 0.29).round() as u32).clamp(side.min(1), side);
    let tufted = side - singles;
    let spurs = if tufted == 0 {
        0
    } else {
        ((tufted as f32 / 3.6).round() as u32).max(1)
    };
    (spurs, tufted, singles)
}

/// Where the middle of a hawthorn's shoot is at `y`: it bends a little one way and then
/// the other.
fn cleft_shoot(y: f32) -> Vec2 {
    Vec2::new(0.016 * (y * 5.2).sin() * smoothstep(0.0, 0.15, y), y)
}

/// Node `j` of a hawthorn's shoot of `count` leaves, from its foot: where it is, and
/// which side its leaves stand to. The spurs come first, then the single leaves, then
/// the tip.
fn cleft_node(count: u32, j: u32) -> (Vec2, f32) {
    let (spurs, _, singles) = cleft_shares(count);
    let side = if j.is_multiple_of(2) { 1.0 } else { -1.0 };
    let along = |j: u32, n: u32| j as f32 / n.saturating_sub(1).max(1) as f32;
    let y = if j < spurs {
        0.055 + (CLEFT_OLD - 0.09) * along(j, spurs)
    } else if j < spurs + singles {
        CLEFT_OLD + 0.05 + (0.83 - CLEFT_OLD - 0.05) * along(j - spurs, singles)
    } else {
        CLEFT_TIP
    };
    (cleft_shoot(y), side)
}

/// What a hawthorn's card shows at a point.
#[derive(Clone, Copy)]
struct LaidAt {
    /// How far inside the whole picture it is, negative outside.
    d: f32,
    /// How far inside the leaf that lies on top there.
    rim: f32,
    /// How far from a vein of that leaf.
    vein: f32,
    /// How far up the shoot that leaf sits, see [`spray_leaves`].
    up: f32,
    /// Where in that leaf the point lies, see [`spray_leaves`].
    within: Vec2,
    /// The shade a leaf above throws on it, 0 to 1.
    shade: f32,
    /// The colour of the wood, where wood lies on top.
    wood: Option<Rgb>,
    /// How much of the sky a glossy blade mirrors there, 0 to 1.
    gloss: f32,
    /// How far outside the nearest thing that lies higher. Only a box's and a holly's
    /// card tell it.
    beside: f32,
    /// How brightly its place in the leaf is lit: 1 for a flat blade.
    lit: f32,
    /// How far the blade bulges there, 0 to 1. Only a bramble's leaf tells it.
    bulge: f32,
    /// Whether the leaf there shows its underside, 0 or 1. Only a willow's card tells it.
    turned: f32,
}

/// A leaf on a hawthorn's card.
struct CleftLeaf {
    /// Where its stalk leaves the wood, and where its blade starts.
    base: Vec2,
    foot: Vec2,
    dir: Vec2,
    side: f32,
    /// The length of its blade.
    len: f32,
    /// Two pairs of lobes, or one.
    large: bool,
    up: f32,
    /// Two numbers from 0 to 1 that make it wider or narrower, lopsided and curved.
    own: Vec2,
    /// All of it and of its shade lies within `reach` of `middle`.
    middle: Vec2,
    reach: f32,
}

impl CleftLeaf {
    /// A leaf whose stalk leaves `base` at `degrees` to the shoot, `stalk` blades long,
    /// under a blade `len` long.
    fn new(
        (base, side): (Vec2, f32),
        degrees: f32,
        (len, stalk): (f32, f32),
        large: bool,
        up: f32,
        own: Vec2,
    ) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let dir = Vec2::new(side * sin, cos);
        let half = 0.5 * (1.0 + stalk) * len;
        Self {
            base,
            foot: base + dir * stalk * len,
            dir,
            side,
            len,
            large,
            up,
            own,
            middle: base + dir * half,
            reach: half.hypot(0.62 * len) + 0.015,
        }
    }
}

/// The leaves of a hawthorn's card: those behind its shoot and in front of it, each
/// back to front, and between the two the single ones and the one at the tip.
struct CleftLeaves {
    behind: Vec<CleftLeaf>,
    single: Vec<CleftLeaf>,
    front: Vec<CleftLeaf>,
}

/// Where a spur ends that leaves the shoot at `node`: 45 degrees out from it.
fn cleft_spur((node, side): (Vec2, f32)) -> Vec2 {
    node + Vec2::new(side * 0.016, 0.013)
}

/// Sets out the `count` leaves of a hawthorn's card, see [`cleft_card`].
fn cleft_leaves(count: u32) -> CleftLeaves {
    let (spurs, tufted, singles) = cleft_shares(count);
    let own = |j: u32, k: u32, s: u32| noise(Vec2::new(j as f32, k as f32), (64, 64), 977 + s);
    // Every other leaf of a tuft lies behind the shoot, the rest in front of it.
    let (mut behind, mut front) = (Vec::new(), Vec::new());
    for j in 0..spurs {
        let node = cleft_node(count, j);
        let n = tufted / spurs + u32::from(j < tufted % spurs);
        // The lowest leaves stay clear of the card's foot.
        let widest = if j == 0 { 78.0 } else { 120.0 };
        for k in 0..n {
            let f = (k as f32 + 0.5) / n as f32;
            let layer = if k % 2 == 1 { &mut front } else { &mut behind };
            layer.push(CleftLeaf::new(
                (cleft_spur(node), node.1),
                (118.0 - 140.0 * f + 22.0 * (own(j, k, 0) - 0.5)).min(widest),
                ((0.125 + 0.06 * f) * (0.9 + 0.2 * own(j, k, 1)), 0.42),
                f >= 0.3,
                0.1 + 0.3 * f,
                Vec2::new(own(j, k, 2), own(j, k, 3)),
            ));
        }
    }
    let mut single: Vec<CleftLeaf> = (0..singles)
        .map(|j| {
            let k = j as f32 / singles.saturating_sub(1).max(1) as f32;
            CleftLeaf::new(
                cleft_node(count, spurs + j),
                58.0 - 18.0 * k + 14.0 * (own(j, 40, 0) - 0.5),
                ((0.205 - 0.075 * k) * (0.94 + 0.1 * own(j, 40, 1)), 0.4),
                j + 1 < singles,
                0.45 + 0.45 * k,
                Vec2::new(own(j, 40, 2), own(j, 40, 3)),
            )
        })
        .collect();
    // The youngest leaf, at the tip: small, on a short stalk, inside the card.
    single.push(CleftLeaf::new(
        cleft_node(count, spurs + singles),
        4.0,
        (0.105, 0.12),
        false,
        1.0,
        Vec2::splat(0.5),
    ));
    CleftLeaves {
        behind,
        single,
        front,
    }
}

impl LaidAt {
    /// Lays something over what is there: `d` inside it, see [`LaidAt::rim`]. Tells
    /// whether it covers the point.
    fn cover(&mut self, d: f32) -> bool {
        self.d = self.d.max(d);
        if d > 0.0 {
            self.rim = d;
            self.vein = f32::MAX;
            self.within = Vec2::ZERO;
            self.shade = 0.0;
            self.wood = None;
            self.gloss = 0.0;
            self.beside = f32::MAX;
            self.lit = 1.0;
            self.bulge = 0.0;
            self.turned = 0.0;
        }
        d > 0.0
    }

    /// Lays a leaf over what is there.
    fn leaf(&mut self, q: Vec2, leaf: &CleftLeaf) {
        let &CleftLeaf {
            base,
            foot,
            dir,
            side,
            len,
            large,
            up,
            own,
            ..
        } = leaf;
        if q.distance_squared(leaf.middle) > leaf.reach * leaf.reach {
            return;
        }
        if self.cover(0.0022 - segment(q, base, foot).0) {
            // A stalk is as pale as a vein.
            self.vein = 0.0;
            self.up = up;
        }
        let rel = (q - foot) / len;
        let at = Vec2::new(side * (rel.x * dir.y - rel.y * dir.x), rel.dot(dir));
        let y = at.y + 0.12 * (own.x - 0.5) * at.x;
        let x = (at.x - 0.1 * (own.y - 0.5) * (y * y - 0.4 * y)) / (0.92 + 0.16 * own.y);
        let (d, vein) = cleft_blade(Vec2::new(x, y), large);
        let d = d * len;
        if self.cover(d) {
            self.vein = vein * len * CLEFT_FINE;
            self.within = Vec2::new(x * 2.0, y);
            self.up = up;
        } else {
            self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.012, -d));
        }
    }
}

/// A hawthorn's card of `count` leaves at `q`, in card lengths from its foot. Last
/// year's wood carries spurs a centimetre long, each with a tuft of leaves that fans
/// out from its end: the outer ones are the oldest, small and with one pair of lobes,
/// the inner ones larger with two. This year's growth carries single leaves, the lowest
/// the largest, each with a toothed stipule at its foot, and ends in the youngest one.
/// The leaves lie over one another and over the wood, back to front. On the grown
/// plant's card of 28 cm the blades are 3 to 6 cm long and the shoot is 3 mm thick
/// at its foot and 1 mm at its tip.
fn cleft_card(count: u32, q: Vec2) -> LaidAt {
    let (spurs, _, _) = cleft_shares(count);
    let mut at = LaidAt::NOTHING;
    // A card is drawn texel by texel, so its leaves are set out once for each count.
    const MOST: usize = 64;
    static LEAVES: [OnceLock<CleftLeaves>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(MOST as u32 - 1);
    let leaves = LEAVES[count as usize].get_or_init(|| cleft_leaves(count));
    for leaf in &leaves.behind {
        at.leaf(q, leaf);
    }
    // The shoot, round: lighter on one flank than on the other.
    let y = q.y.clamp(0.0, CLEFT_TIP);
    let half = 0.0052
        - 0.0012 * smoothstep(0.0, CLEFT_OLD, y)
        - 0.0021 * smoothstep(CLEFT_OLD, CLEFT_TIP, y);
    let off = q - cleft_shoot(y);
    if at.cover(half - off.length()) {
        let new = mix3(
            CLEFT_NEW_WOOD,
            CLEFT_GREEN_WOOD,
            smoothstep(CLEFT_OLD + 0.1, 0.85, y),
        );
        let bark = mix3(
            CLEFT_OLD_WOOD,
            new,
            smoothstep(CLEFT_OLD - 0.02, CLEFT_OLD + 0.03, y),
        );
        at.wood = Some(scale3(bark, 1.1 - 0.25 * off.x / half));
    }
    for j in 0..spurs {
        let node = cleft_node(count, j);
        if at.cover(0.0042 - segment(q, node.0, cleft_spur(node)).0) {
            at.wood = Some(scale3(CLEFT_OLD_WOOD, 0.85));
        }
    }
    for leaf in &leaves.single {
        at.leaf(q, leaf);
        let r = q - leaf.base;
        if leaf.large && r.length_squared() < 0.03 * 0.03 {
            // A stipule: half a toothed disc at the foot of the stalk.
            let wide = Vec2::new(r.x - leaf.side * 0.009, (r.y - 0.006) * 0.62).length();
            let teeth = 1.0 - 0.25 * (r.y.atan2(r.x) * 4.5).sin().abs();
            if at.cover((0.0125 * teeth - wide).min(leaf.side * r.x)) {
                at.up = leaf.up;
            }
        }
    }
    for (y, side, long) in CLEFT_THORNS {
        let foot = cleft_shoot(y);
        let (d, t) = segment(q, foot, foot + Vec2::new(side * 0.8, 0.6) * long);
        if at.cover(0.0034 * (1.0 - t) + 0.0004 - d) {
            at.wood = Some(CLEFT_THORN);
        }
    }
    for leaf in &leaves.front {
        at.leaf(q, leaf);
    }
    at
}

/// [`cleft_card`] at `p` of the picture, across it from -1 to 1.
fn cleft_spray(count: u32, p: Vec2) -> LaidAt {
    cleft_card(count, Vec2::new(p.x * CLEFT_CARD * 0.5, p.y))
}

/// Width of a dog rose's card divided by its length.
const ROSE_CARD: f32 = 0.7;
/// Where the shoot on it ends and the youngest leaf starts.
const ROSE_TIP: f32 = 0.7;
/// The teeth on one side of a dog rose's leaflet, and its side veins.
const ROSE_TEETH: f32 = 15.0;
const ROSE_VEINS: f32 = 8.0;
/// A dog rose's flowering shoot is green, reddish on the side the sun reaches.
const ROSE_FOOT: Rgb = [0.36, 0.34, 0.15];
const ROSE_SHOOT: Rgb = [0.34, 0.46, 0.16];
const ROSE_SUN: Rgb = [0.42, 0.2, 0.13];
const ROSE_PRICKLE: Rgb = [0.5, 0.24, 0.16];

/// One thing drawn on a dog rose's card, or on its single leaf.
enum RosePiece {
    /// A leaflet: where its blade starts, which way it points, its length, half its width
    /// against that.
    Leaflet(Vec2, Vec2, f32, f32),
    /// A stretch of a leaf's stalk or of a stipule: its two ends and half its width at
    /// each.
    Stalk(Vec2, Vec2, f32, f32),
    /// The same of a prickle.
    Prickle(Vec2, Vec2, f32, f32),
}

struct RosePart {
    piece: RosePiece,
    up: f32,
    /// All of it and of its shade lies within `reach` of `middle`.
    middle: Vec2,
    reach: f32,
}

impl RosePart {
    fn new(piece: RosePiece, up: f32) -> Self {
        let (middle, reach) = match piece {
            RosePiece::Leaflet(foot, dir, len, wide) => {
                (foot + dir * len * 0.5, len * (0.5f32.hypot(wide) + 0.02))
            }
            RosePiece::Stalk(a, b, from, to) | RosePiece::Prickle(a, b, from, to) => {
                ((a + b) * 0.5, a.distance(b) * 0.5 + from.max(to))
            }
        };
        Self {
            piece,
            up,
            middle,
            reach: reach + 0.012,
        }
    }
}

/// A dog rose's leaflet at `x` across from its midrib and `y` along it, in its own
/// lengths, `wide` at its widest to one side: how far inside its outline that is, and how
/// far from a vein. Widest below the middle, round at the foot, pointed, with sharp teeth
/// that point at the tip.
fn rose_leaflet(x: f32, y: f32, wide: f32) -> (f32, f32) {
    let t = y.clamp(0.0, 1.0);
    let x = x.abs();
    let half = wide
        * (std::f32::consts::PI * t.powf(0.82))
            .sin()
            .max(0.0)
            .powf(0.72)
        * (1.0 - 0.28 * t * t * t);
    let tooth = (t - 0.3 * x) * ROSE_TEETH;
    let depth = 0.03 * smoothstep(0.02, 0.18, t) * (1.0 - 0.4 * smoothstep(0.85, 1.0, t));
    let d = (half + depth * (tooth - tooth.floor() - 0.6) - x) * 0.9;
    let d = d.min(y + 0.005).min(1.0 - y);
    let k = (t - 0.62 * x) * ROSE_VEINS;
    let side = (k - k.round()).abs() / ROSE_VEINS * 1.5 + 0.004;
    (d, side.min(x))
}

/// Sets out one leaf of a dog rose: its stalk with two pointed stipules grown along its
/// foot, `pairs` of leaflets, each pair larger than the one below it, and the largest
/// leaflet at the end. It leaves `base` at `degrees` to the shoot, on one `side` of it, is
/// `len` long and bends by `bend` radians along its stalk.
fn rose_leaf(
    parts: &mut Vec<RosePart>,
    (base, side): (Vec2, f32),
    degrees: f32,
    (len, pairs): (f32, u32),
    bend: f32,
    up: f32,
    own: impl Fn(u32) -> f32,
) {
    const JOINTS: usize = 5;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut dir = Vec2::new(side * sin, cos);
    let turn = Vec2::from_angle(-side * bend / JOINTS as f32);
    let mut stalk = vec![(base, dir)];
    for _ in 0..JOINTS {
        dir = turn.rotate(dir);
        let from = stalk[stalk.len() - 1].0;
        stalk.push((from + dir * len * 0.7 / JOINTS as f32, dir));
    }
    let at = |t: f32| {
        let f = (t * JOINTS as f32).min(JOINTS as f32 - 1e-4);
        let i = f as usize;
        (
            stalk[i].0.lerp(stalk[i + 1].0, f - i as f32),
            stalk[i + 1].1,
        )
    };
    let mut put = |piece: RosePiece, up: f32| parts.push(RosePart::new(piece, up));
    for s in [1.0f32, -1.0] {
        let ((a, d), (b, _)) = (at(0.0), at(0.22));
        let out = d.perp() * s;
        let (a, b) = (a + out * 0.0015, b + out * 0.004);
        put(RosePiece::Stalk(a, b, 0.0032, 0.004), up + 0.25);
        let point = b + d * 0.016 + out * 0.008;
        put(RosePiece::Stalk(b, point, 0.0032, 0.0003), up + 0.25);
    }
    for pair in stalk.windows(2) {
        put(RosePiece::Stalk(pair[0].0, pair[1].0, 0.0019, 0.0017), up);
    }
    let last = len * 0.33;
    let along = |k: u32| k as f32 / pairs.saturating_sub(1).max(1) as f32;
    for k in 0..pairs {
        let (pos, d) = at(0.31 + 0.55 * along(k));
        let size = last * (0.7 + 0.24 * along(k));
        for (j, s) in [1.0f32, -1.0].into_iter().enumerate() {
            let own = |i: u32| own(8 * k + 4 * j as u32 + i);
            let angle = (66.0 + 14.0 * (own(0) - 0.5)).to_radians();
            let out = Vec2::from_angle(s * angle).rotate(d);
            let size = size * (0.94 + 0.12 * own(1));
            let wide = 0.255 * (0.94 + 0.12 * own(2));
            put(RosePiece::Leaflet(pos + out * 0.003, out, size, wide), up);
        }
    }
    let (end, d) = at(1.0);
    put(
        RosePiece::Stalk(end, end + d * len * 0.03, 0.0016, 0.0014),
        up,
    );
    let d = Vec2::from_angle(0.2 * (own(60) - 0.5)).rotate(d);
    let foot = end + d * len * 0.02;
    put(RosePiece::Leaflet(foot, d, last * 1.1, 0.27), up);
}

/// Where the middle of a dog rose's shoot is at `y`.
fn rose_shoot(y: f32) -> Vec2 {
    Vec2::new(0.012 * (y * 4.6).sin() * smoothstep(0.0, 0.15, y), y)
}

/// Sets out a dog rose's card, see [`rose_card`].
fn rose_parts(count: u32) -> Vec<RosePart> {
    let mut parts = Vec::new();
    let side = count.saturating_sub(1);
    let of = |j: u32| if j.is_multiple_of(2) { 1.0 } else { -1.0 };
    let own = |j: u32, k: u32| noise(Vec2::new(j as f32, k as f32), (64, 64), 1409);
    let node = |j: u32| 0.055 + 0.565 * j as f32 / side.saturating_sub(1).max(1) as f32;
    for j in 0..side {
        let t = (node(j) - 0.055) / 0.565;
        // The lowest leaves are smaller, the longest stand half way up, and those near
        // the tip have not grown out.
        let len = 0.26 + 0.2 * t - 0.23 * t * t;
        rose_leaf(
            &mut parts,
            (rose_shoot(node(j)), of(j)),
            60.0 - 20.0 * t * t + 8.0 * (own(j, 62) - 0.5),
            (len * (0.95 + 0.1 * own(j, 61)), 3),
            -0.2 + 0.1 * t,
            0.1 + 0.6 * t,
            |k| own(j, k),
        );
    }
    let tip = (rose_shoot(ROSE_TIP), 1.0);
    rose_leaf(&mut parts, tip, 4.0, (0.27, 3), 0.1, 0.9, |k| own(side, k));
    // Between the leaves the prickles: a broad foot, and a point that hooks back.
    for j in 0..side.saturating_sub(1).min(4) {
        let y = (node(j) + node(j + 1)) * 0.5;
        let out = Vec2::new(-of(j), 0.0);
        let hook = |t: f32| {
            rose_shoot(y) + out * (0.003 + 0.017 * t) + Vec2::new(0.0, 0.004 - 0.017 * t * t)
        };
        let wide = |t: f32| 0.0048 * (1.0 - t).powf(1.3) + 0.0003;
        for i in 0..4 {
            let (a, b) = (i as f32 / 4.0, (i + 1) as f32 / 4.0);
            let piece = RosePiece::Prickle(hook(a), hook(b), wide(a), wide(b));
            parts.push(RosePart::new(piece, 0.0));
        }
    }
    parts
}

impl LaidAt {
    const NOTHING: Self = Self {
        d: f32::MIN,
        rim: 0.0,
        vein: f32::MAX,
        up: 0.0,
        within: Vec2::ZERO,
        shade: 0.0,
        wood: None,
        gloss: 0.0,
        beside: f32::MAX,
        lit: 1.0,
        bulge: 0.0,
        turned: 0.0,
    };

    /// Lays a piece of a dog rose's card over what is there.
    fn rose(&mut self, q: Vec2, part: &RosePart) {
        if q.distance_squared(part.middle) > part.reach * part.reach {
            return;
        }
        let up = part.up.clamp(0.0, 1.0);
        match part.piece {
            RosePiece::Leaflet(foot, dir, len, wide) => {
                let rel = (q - foot) / len;
                let (x, y) = (rel.perp_dot(dir), rel.dot(dir));
                let (d, vein) = rose_leaflet(x, y, wide);
                let d = d * len;
                if self.cover(d) {
                    self.vein = vein * len * CLEFT_FINE;
                    self.within = Vec2::new(x / wide * dir.y.signum(), y);
                    self.up = up;
                } else {
                    self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.01, -d));
                }
            }
            RosePiece::Stalk(a, b, from, to) => {
                let (d, t) = segment(q, a, b);
                if self.cover(mix(from, to, t) - d) {
                    self.vein = 0.004;
                    self.up = up;
                }
            }
            RosePiece::Prickle(a, b, from, to) => {
                let (d, t) = segment(q, a, b);
                if self.cover(mix(from, to, t) - d) {
                    self.wood = Some(ROSE_PRICKLE);
                }
            }
        }
    }
}

/// A dog rose's card of `count` leaves at `q`, in card lengths from its foot: a green
/// flowering shoot of one year, reddish where the sun reaches it, with a leaf of seven
/// leaflets at every turn, to one side and the other, and a hooked prickle between two
/// leaves. The leaves near its tip are younger, smaller and paler.
fn rose_card(count: u32, q: Vec2) -> LaidAt {
    // A card is drawn texel by texel, so it is set out once for each count.
    const MOST: usize = 27;
    static PARTS: [OnceLock<Vec<RosePart>>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(MOST as u32 - 1);
    let mut at = LaidAt::NOTHING;
    let y = q.y.clamp(0.0, ROSE_TIP);
    let half = 0.0062 - 0.003 * smoothstep(0.0, ROSE_TIP, y);
    let off = q - rose_shoot(y);
    if at.cover(half - off.length()) {
        let young = smoothstep(0.05, 0.6, y);
        let sun = smoothstep(-1.0, 1.0, off.x / half) * 0.45 * (1.0 - 0.7 * young);
        let bark = mix3(mix3(ROSE_FOOT, ROSE_SHOOT, young), ROSE_SUN, sun);
        at.wood = Some(scale3(bark, 1.1 - 0.22 * off.x / half));
    }
    for part in PARTS[count as usize].get_or_init(|| rose_parts(count)) {
        at.rose(q, part);
    }
    at
}

/// A single leaf of a dog rose, see [`leaf_outline`].
fn rose_single(p: Vec2) -> (f32, f32) {
    static PARTS: OnceLock<Vec<RosePart>> = OnceLock::new();
    let parts = PARTS.get_or_init(|| {
        let mut parts = Vec::new();
        let foot = (Vec2::new(0.0, 0.0), 1.0);
        let own = |k: u32| noise(Vec2::new(3.0, k as f32), (64, 64), 1409);
        rose_leaf(&mut parts, foot, 0.0, (0.92, 3), 0.0, 0.3, own);
        parts
    });
    let mut at = LaidAt::NOTHING;
    let q = Vec2::new(p.x * LeafShape::Pinnate.aspect() * 0.5, p.y);
    for part in parts {
        at.rose(q, part);
    }
    (at.d, at.vein)
}

/// What a glossy leaf mirrors of a pale sky.
const SKY_ON_LEAF: Rgb = [0.62, 0.7, 0.6];
/// Width of a box's card divided by its length.
const BOX_CARD: f32 = 0.88;
/// The most leaves on it.
pub const BOX_MOST: u32 = 320;
/// From one pair of leaves to the next, the length of a leaf and half its width against
/// that, all in millimetres on the branch.
const BOX_STEP: f32 = 10.5;
const BOX_LEAF: f32 = 20.0;
const BOX_WIDE: f32 = 0.25;
/// The pairs of leaves a shoot makes in a year. This year's growth has no side shoots.
const BOX_YEAR: u32 = 5;
/// A box's shoot is green and four-sided in its first year, then buff.
const BOX_SHOOT: Rgb = [0.36, 0.42, 0.14];
const BOX_WOOD: Rgb = [0.5, 0.42, 0.27];

/// How many bands its card is searched in.
const BOX_BANDS: usize = 24;

/// One thing on a box's card.
#[derive(Clone, Copy)]
enum BoxPiece {
    /// A leaf: where it starts, which way it points, its length and half its width
    /// against that.
    Leaf(Vec2, Vec2, f32, f32),
    /// A stretch of a shoot: its two ends, half its width, and how old its wood is.
    Wood(Vec2, Vec2, f32, f32),
}

#[derive(Clone, Copy)]
struct BoxPart {
    piece: BoxPiece,
    up: f32,
    /// How much this leaf shines, from 0 to 1.
    gloss: f32,
    /// All of it and of its shade lies within `reach` of `middle`.
    middle: Vec2,
    reach: f32,
}

/// A box's leaf at `x` across from its midrib and `y` along it, in its own lengths,
/// `wide` at its widest to one side: how far inside its outline that is, and how far
/// from its midrib. Widest at or below the middle, wedge-shaped at the foot, with a blunt
/// tip that is nicked at the end of the midrib.
fn box_blade(x: f32, y: f32, wide: f32) -> (f32, f32) {
    let t = y.clamp(0.0, 1.0);
    let x = x.abs();
    let half = wide
        * (std::f32::consts::PI * t.powf(0.92))
            .sin()
            .max(0.0)
            .powf(0.62);
    let nick = 1.0 - 0.018 * (1.0 - smoothstep(0.0, 0.035, x));
    let d = ((half - x) * 0.9).min(y + 0.004).min(nick - y);
    (d, x)
}

/// Sets out a box's branch end.
struct BoxBranch {
    parts: Vec<BoxPart>,
    leaves: u32,
    /// Millimetres on the branch to card lengths.
    scale: f32,
    /// Counts the random numbers drawn.
    drawn: u32,
}

impl BoxBranch {
    fn own(&mut self) -> f32 {
        self.drawn += 1;
        let k = self.drawn;
        noise(Vec2::new((k % 61) as f32, (k / 61) as f32), (64, 64), 2203)
    }

    fn put(&mut self, piece: BoxPiece, up: f32) {
        let (middle, reach) = match piece {
            BoxPiece::Leaf(foot, dir, len, wide) => {
                (foot + dir * len * 0.5, len * (0.5f32.hypot(wide) + 0.02))
            }
            BoxPiece::Wood(a, b, half, _) => ((a + b) * 0.5, a.distance(b) * 0.5 + half),
        };
        let gloss = self.own();
        self.parts.push(BoxPart {
            piece,
            up,
            gloss,
            middle,
            reach: reach + 0.012,
        });
    }

    /// One shoot of `pairs` pairs of leaves from `base` towards `dir`, which it bends
    /// from by `bend` radians. `flat` is how long it looks: 1 in the plane of the card,
    /// less where it points at the eye or away from it. Of its wood the first `bare`
    /// joints have lost their leaves. Gives back where its joints are, and which way it
    /// points there.
    fn shoot(
        &mut self,
        base: Vec2,
        dir: Vec2,
        (pairs, bare): (u32, u32),
        bend: f32,
        flat: f32,
        up: f32,
    ) -> Vec<(Vec2, Vec2)> {
        let mm = self.scale;
        let turn = Vec2::from_angle(bend / pairs.max(1) as f32);
        let (mut at, mut d) = (base, dir);
        let mut joints = vec![];
        for k in 0..pairs {
            // The first joint of a year's growth and the last are short.
            let young = pairs - 1 - k;
            let short = match (k, young) {
                (0, _) => 0.6,
                (_, 0) => 0.55,
                (_, 1) => 0.85,
                _ => 1.0,
            };
            let step = BOX_STEP * short * flat * mm * (0.9 + 0.2 * self.own());
            let next = at + d * step;
            let half = (0.5 + 0.07 * young as f32).min(1.3) * mm;
            let age = smoothstep(BOX_YEAR as f32 - 1.5, BOX_YEAR as f32 + 1.5, young as f32);
            self.put(BoxPiece::Wood(at, next, half, age), up);
            joints.push((next, d));
            (at, d) = (next, turn.rotate(d));
        }
        // From the foot up: a leaf lies over the ones below it.
        for (k, &(at, d)) in joints.iter().enumerate() {
            let k = k as u32;
            let young = pairs - 1 - k;
            let first = if self.own() < 0.5 { 1.0 } else { -1.0 };
            for s in [first, -first] {
                let (a, b, c, e) = (self.own(), self.own(), self.own(), self.own());
                if k < bare && e < 0.75 {
                    continue;
                }
                // The lowest leaves of a shoot are small, and so is the pair at its tip,
                // which has just opened and still stands upright.
                let size = match (k, young) {
                    (0, 0) => 0.55,
                    (0, _) => 0.6,
                    (_, 0) => 0.7,
                    (1, _) | (_, 1) => 0.9,
                    _ => 1.0,
                } * (0.88 + 0.22 * a);
                // Every other pair is turned a little out of the plane.
                let turned = if k.is_multiple_of(2) { 1.0 } else { 0.86 };
                let angle = match young {
                    0 => 20.0,
                    1 => 34.0,
                    _ => 47.0,
                } + 16.0 * (b - 0.5);
                let out = Vec2::from_angle(-s * angle.to_radians()).rotate(d);
                let len = BOX_LEAF * mm * size * turned;
                let wide = BOX_WIDE * (0.92 + 0.16 * c) / turned.sqrt();
                let fresh = match young {
                    0 => 0.75,
                    1 => 0.5,
                    _ => 0.1 + 0.2 * c,
                };
                self.put(
                    BoxPiece::Leaf(at + out * 0.8 * mm, out, len, wide),
                    up * fresh,
                );
                self.leaves += 1;
            }
        }
        joints
    }
}

/// Sets out a branch end whose main shoot has `pairs` pairs of leaves, see [`box_card`].
fn box_branch(pairs: u32) -> BoxBranch {
    // Set out once to see how far it reaches, then again to fill the card.
    let draft = 0.5 / (pairs as f32 * BOX_STEP + BOX_LEAF);
    let reach = box_laid(pairs, draft)
        .parts
        .iter()
        .map(|part| match part.piece {
            BoxPiece::Leaf(foot, dir, len, _) => foot + dir * len,
            BoxPiece::Wood(_, b, ..) => b,
        })
        .fold(0.0f32, |most, p| {
            most.max(p.y).max(p.x.abs() * 2.0 / BOX_CARD)
        });
    box_laid(pairs, draft * 0.96 / reach)
}

/// [`box_branch`] at `scale`.
fn box_laid(pairs: u32, scale: f32) -> BoxBranch {
    let mut branch = box_empty(scale);
    let foot = Vec2::new(0.0, 0.004);
    // Where the main shoot's joints will be, without drawing it yet.
    let mut plan = box_empty(branch.scale);
    let grown = pairs > BOX_YEAR + 4;
    let bare = u32::from(grown);
    let joints = plan.shoot(foot, Vec2::Y, (pairs, bare), 0.05, 1.0, 1.0);
    // The side shoots, the lowest behind the ones above them. They leave in pairs, and
    // the further down the branch the longer they have grown. Some buds never grew, and
    // some shoots outran their neighbours, so that their tips stand free of the rest.
    let older = pairs.saturating_sub(BOX_YEAR) as usize;
    for (k, &(at, d)) in joints.iter().take(older).enumerate() {
        let below = (older - k) as f32;
        for s in [1.0f32, -1.0] {
            let (a, b, c) = (branch.own(), branch.own(), branch.own());
            if a < 0.36 {
                continue;
            }
            let n = (2.6 + 0.72 * below + 3.6 * (b - 0.5))
                .round()
                .clamp(2.0, 9.0) as u32;
            let angle = (44.0 + 14.0 * (c - 0.5)).to_radians();
            let dir = Vec2::from_angle(-s * angle).rotate(d);
            branch.shoot(at, dir, (n, 0), s * 0.35, 1.0, 1.0);
        }
    }
    // The main shoot over them.
    branch.drawn = 0;
    branch.shoot(foot, Vec2::Y, (pairs, bare), 0.05, 1.0, 1.0);
    branch.drawn = 1200;
    // Every other pair of side shoots grows out of the plane: those that point at the
    // eye show as tufts of leaves on short wood.
    for (k, &(at, d)) in joints.iter().take(older).enumerate() {
        if k % 2 == 1 {
            continue;
        }
        let (a, b) = (branch.own(), branch.own());
        let s = if a < 0.5 { 1.0 } else { -1.0 };
        let dir = Vec2::from_angle(-s * (0.3 + 0.6 * b)).rotate(d);
        branch.shoot(at, dir, (4, 0), 0.0, 0.45, 1.0);
    }
    branch
}

fn box_empty(scale: f32) -> BoxBranch {
    BoxBranch {
        parts: Vec::new(),
        leaves: 0,
        scale,
        drawn: 0,
    }
}

/// A box's card of about `count` leaves at `q`, in card lengths from its foot: the end of
/// a branch. Its main shoot has leaves in pairs, an internode of about 1 cm apart. A year
/// adds five pairs; from the joints of the years before grow side shoots, in pairs too,
/// longer the further down they are. A leaf is 2 cm long whatever the count, so a card of
/// 10 leaves is one shoot of 6 cm and one of 130 a branch of 14 cm.
fn box_card(count: u32, q: Vec2) -> LaidAt {
    const MOST: usize = BOX_MOST as usize + 1;
    static BANDS: [OnceLock<Vec<Vec<BoxPart>>>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(BOX_MOST);
    // A point is tested only against what reaches into its band of the card.
    let bands = BANDS[count as usize].get_or_init(|| {
        let mut pairs = 2;
        while pairs < 24 && box_branch(pairs).leaves < count {
            pairs += 1;
        }
        let parts = box_branch(pairs).parts;
        (0..BOX_BANDS)
            .map(|band| {
                let middle = (band as f32 + 0.5) / BOX_BANDS as f32;
                let near =
                    |p: &&BoxPart| (p.middle.y - middle).abs() <= p.reach + 0.5 / BOX_BANDS as f32;
                parts.iter().filter(near).copied().collect()
            })
            .collect()
    });
    let mut at = LaidAt::NOTHING;
    let band = (q.y.clamp(0.0, 1.0) * BOX_BANDS as f32) as usize;
    for part in &bands[band.min(BOX_BANDS - 1)] {
        at.twig(q, part);
    }
    at
}

impl LaidAt {
    /// Lays a piece of a box's card over what is there.
    fn twig(&mut self, q: Vec2, part: &BoxPart) {
        if q.distance_squared(part.middle) > part.reach * part.reach {
            return;
        }
        match part.piece {
            BoxPiece::Leaf(foot, dir, len, wide) => {
                let rel = (q - foot) / len;
                let (x, y) = (rel.perp_dot(dir), rel.dot(dir));
                let (d, vein) = box_blade(x, y, wide);
                let d = d * len;
                if self.cover(d) {
                    // The midrib is under half a millimetre wide.
                    self.vein = vein * len * 4.0;
                    self.within = Vec2::new(x / wide * dir.y.signum(), y);
                    self.up = part.up;
                    // The blade is a shallow trough: the half of it that rises towards
                    // the upper left mirrors the sky, along a band in its middle.
                    let across = x / wide * (dir.perp().dot(Vec2::new(-0.6, 0.8))).signum();
                    let band =
                        smoothstep(0.08, 0.35, across) * (1.0 - smoothstep(0.45, 0.85, across));
                    let along = smoothstep(0.1, 0.4, y) * (1.0 - smoothstep(0.6, 0.95, y));
                    self.gloss = 0.3 * band * along * part.gloss;
                } else {
                    self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.012, -d));
                    self.beside = self.beside.min(-d);
                }
            }
            BoxPiece::Wood(a, b, half, age) => {
                let (d, _) = segment(q, a, b);
                if self.cover(half - d) {
                    let lit = 1.1 - 0.25 * (q - a).perp_dot((b - a).normalize_or(Vec2::Y)) / half;
                    self.wood = Some(scale3(mix3(BOX_SHOOT, BOX_WOOD, age), lit));
                }
            }
        }
    }
}

/// Width of a holly's card divided by its length.
const HOLLY_CARD: f32 = 0.86;
/// The most leaves on it.
pub const HOLLY_MOST: u32 = 90;
/// From one leaf to the next along a shoot, the length of a blade and of its stalk, all
/// in millimetres on the branch, and half the width of a blade against its length,
/// spines left out.
const HOLLY_STEP: f32 = 13.0;
const HOLLY_LEAF: f32 = 60.0;
const HOLLY_STALK: f32 = 8.0;
const HOLLY_WIDE: f32 = 0.25;
/// How far a spine stands out from the blade, in leaf lengths.
const HOLLY_SPINE: f32 = 0.1;
/// The leaves a shoot makes in a year. This year's growth has no side shoots.
const HOLLY_YEAR: u32 = 9;
/// A holly's twig is green for its first years, then grey-brown.
const HOLLY_SHOOT: Rgb = [0.24, 0.33, 0.1];
const HOLLY_WOOD: Rgb = [0.36, 0.33, 0.24];
/// Its midrib, and the hard rim of the blade.
const HOLLY_RIM: Rgb = [0.5, 0.58, 0.22];
/// How many bands its card is searched in.
const HOLLY_BANDS: usize = 12;

/// One thing on a holly's card.
#[derive(Clone, Copy)]
enum HollyPiece {
    /// A leaf: where its stalk leaves the wood, which way it points, the length of its
    /// blade, half its width against that, and how many spines it has on a side.
    Leaf(Vec2, Vec2, f32, f32, u32),
    /// A stretch of a shoot: its two ends, half its width, and how old its wood is.
    Wood(Vec2, Vec2, f32, f32),
}

#[derive(Clone, Copy)]
struct HollyPart {
    piece: HollyPiece,
    up: f32,
    /// How much this leaf shines, from 0 to 1.
    gloss: f32,
    /// All of it and of its shade lies within `reach` of `middle`.
    middle: Vec2,
    reach: f32,
}

/// What a holly's blade shows at a point.
struct HollyAt {
    /// How far inside the outline, and how far from the midrib, in leaf lengths.
    d: f32,
    vein: f32,
    /// How high the waving rim has lifted it: -1 down to 1 up.
    wave: f32,
    /// The side veins between the midrib and the rim: 0 on one to 1 half way to the next.
    quilt: f32,
}

/// A holly's leaf at `q`, across from its midrib and along it, in its own lengths, `wide`
/// at its widest to one side, with `spines` on either side. The rim is hollowed between
/// two spines, as though the blade hung from them. With one or two spines they stand near
/// the tip, with none the blade is a plain egg drawn out to a point.
fn holly_blade(q: Vec2, wide: f32, spines: u32) -> HollyAt {
    let x = q.x.abs();
    // Spines lean towards the tip of the leaf.
    let y = q.y - 0.4 * (x - 0.75 * wide).max(0.0);
    let t = y.clamp(0.0, 1.0);
    let blunt = mix(0.72, 1.15, smoothstep(0.45, 1.0, t));
    let egg = wide
        * (std::f32::consts::PI * t.powf(0.86))
            .sin()
            .max(0.0)
            .powf(blunt);
    let (mut half, mut wave) = (egg, 0.0);
    if spines > 0 {
        let first = if spines > 3 { 0.15 } else { 0.62 };
        let gap = if spines > 1 {
            (0.86 - first) / (spines - 1) as f32
        } else {
            0.24
        };
        // The spines of one side stand a little further along than those of the other,
        // and no two are quite as long.
        let first = first + 0.18 * gap * q.x.signum();
        let k = ((t - first) / gap).round().clamp(0.0, (spines - 1) as f32);
        let own = (wide * 613.0 + k * 0.37 + 0.21 * q.x.signum()).rem_euclid(1.0);
        let off = (t - first - k * gap).abs() / (0.5 * gap);
        let near = (1.0 - off).max(0.0);
        // The lowest spines are the shortest.
        let long = HOLLY_SPINE * (0.7 + 0.5 * own) * if k < 1.0 && spines > 3 { 0.6 } else { 1.0 };
        half = egg * (0.88 + 0.12 * near) + long * near.powi(4);
        let turn = (std::f32::consts::PI * (t - first) / gap).cos();
        wave = turn * q.x.signum() * smoothstep(0.3, 0.95, x / wide.max(0.01));
        wave *= smoothstep(first - gap, first, t) * (1.0 - smoothstep(0.88, 1.0, t));
    }
    // The tip is a spine too.
    half = half.max(0.022 * ((1.05 - q.y) / 0.14).clamp(0.0, 1.0));
    let d = ((half - x) * 0.62).min(q.y).min(1.05 - q.y);
    let side = (t - 0.45 * x) * 7.5;
    let quilt = (2.0 * (side - side.floor()) - 1.0).abs();
    HollyAt {
        d,
        vein: x,
        wave,
        quilt: 1.0 - quilt,
    }
}

/// Sets out a holly's branch end.
struct HollyBranch {
    parts: Vec<HollyPart>,
    leaves: u32,
    /// Millimetres on the branch to card lengths.
    scale: f32,
    /// Counts the random numbers drawn.
    drawn: u32,
    /// Whether every leaf has its spines, as on a young plant.
    armed: bool,
}

impl HollyBranch {
    fn own(&mut self) -> f32 {
        self.drawn += 1;
        let k = self.drawn;
        noise(Vec2::new((k % 61) as f32, (k / 61) as f32), (64, 64), 3307)
    }

    fn put(&mut self, piece: HollyPiece, up: f32) {
        let (middle, reach) = match piece {
            HollyPiece::Leaf(base, dir, len, wide, _) => {
                let long = len * (1.05 + HOLLY_STALK / HOLLY_LEAF);
                let half = len * (wide + HOLLY_SPINE);
                (base + dir * long * 0.5, (long * 0.5).hypot(half))
            }
            HollyPiece::Wood(a, b, half, _) => ((a + b) * 0.5, a.distance(b) * 0.5 + half),
        };
        let gloss = self.own();
        self.parts.push(HollyPart {
            piece,
            up,
            gloss,
            middle,
            reach: reach + 0.02,
        });
    }

    /// One shoot of `count` leaves from `base` towards `dir`, which it bends from by
    /// `bend` radians; its first `bare` joints have lost their leaves. The leaves go round
    /// the shoot by the golden angle: those behind it are laid first, then its wood, then
    /// those before it, every one over the ones below it. Gives back where its joints
    /// are, and which way it points there.
    fn shoot(
        &mut self,
        base: Vec2,
        dir: Vec2,
        (count, bare): (u32, u32),
        bend: f32,
    ) -> Vec<(Vec2, Vec2)> {
        let mm = self.scale;
        let turn = Vec2::from_angle(bend / count.max(1) as f32);
        let (mut at, mut d) = (base, dir);
        let mut joints = vec![];
        let mut wood = vec![];
        for k in 0..count {
            let young = count - 1 - k;
            // A year's growth ends in a few short joints.
            let short = match young % HOLLY_YEAR {
                0 => 0.4,
                1 => 0.6,
                _ => 1.1,
            };
            let next = at + d * HOLLY_STEP * short * mm * (0.85 + 0.3 * self.own());
            let half = (1.1 + 0.05 * young as f32).min(2.2) * mm;
            let age = smoothstep(
                HOLLY_YEAR as f32 * 0.8,
                HOLLY_YEAR as f32 * 2.2,
                young as f32,
            );
            wood.push(HollyPiece::Wood(at, next, half, age));
            joints.push((next, d));
            (at, d) = (next, turn.rotate(d));
        }
        let spin = self.own() * std::f32::consts::TAU;
        let mut before = vec![];
        for (k, &(at, d)) in joints.iter().enumerate() {
            let k = k as u32;
            let young = count - 1 - k;
            let (a, b, c, e) = (self.own(), self.own(), self.own(), self.own());
            if k < bare && e < 0.8 {
                continue;
            }
            let size = match (k, young) {
                (0, _) => 0.66,
                (_, 0) => 0.78,
                (1, _) => 0.85,
                _ => 1.0,
            } * (0.86 + 0.28 * a);
            // How wide of the shoot it stands, less for the last ones.
            let lean = match young {
                0 => 24.0,
                1 => 38.0,
                2 => 50.0,
                _ => 62.0,
            } + 14.0 * (b - 0.5);
            let (sin, cos) = lean.to_radians().sin_cos();
            let round = spin + k as f32 * 2.399_963 + 0.5 * (c - 0.5);
            // Seen from above: what stands towards the eye or away from it looks short.
            let flat = d * cos + d.perp() * sin * round.sin();
            let seen = flat.length().clamp(0.55, 1.0);
            let out = flat.normalize_or(d);
            let len = HOLLY_LEAF * mm * size * seen;
            // Half of a grown tree's leaves are spiny, and a quarter have none.
            let spines = match (e * 7.0 + a * 13.0).fract() {
                f if self.armed || f < 0.5 => 4 + u32::from(c < 0.5),
                f if f < 0.75 => 1 + u32::from(c < 0.5),
                _ => 0,
            };
            let wide =
                HOLLY_WIDE * (0.88 + 0.24 * c) / seen.sqrt() * if spines == 0 { 0.88 } else { 1.0 };
            let fresh = match young {
                0 => 0.5,
                1 => 0.35,
                _ => 0.3 * c,
            };
            let leaf = HollyPiece::Leaf(at, out, len, wide, spines);
            self.leaves += 1;
            if round.cos() < 0.0 {
                self.put(leaf, fresh);
            } else {
                before.push((leaf, fresh));
            }
        }
        for piece in wood {
            self.put(piece, 0.0);
        }
        for (leaf, fresh) in before {
            self.put(leaf, fresh);
        }
        joints
    }
}

/// Sets out a branch end whose main shoot has `count` leaves, see [`holly_card`].
fn holly_branch(count: u32, armed: bool) -> HollyBranch {
    // Set out once to see how far it reaches, then again to fill the card.
    let draft = 0.5 / (count as f32 * HOLLY_STEP + HOLLY_LEAF);
    let reach = holly_laid(count, armed, draft)
        .parts
        .iter()
        .flat_map(|part| match part.piece {
            HollyPiece::Leaf(base, dir, len, wide, _) => {
                let tip = base + dir * len * (1.06 + HOLLY_STALK / HOLLY_LEAF);
                let out = dir.perp() * len * (wide + HOLLY_SPINE);
                let (low, high) = (base + dir * len * 0.35, base + dir * len * 0.8);
                [tip, low + out, low - out, high + out, high - out]
            }
            HollyPiece::Wood(_, b, ..) => [b; 5],
        })
        .fold(0.0f32, |most, p| {
            most.max(p.y).max(p.x.abs() * 2.0 / HOLLY_CARD)
        });
    holly_laid(count, armed, draft * 0.965 / reach)
}

/// [`holly_branch`] at `scale`.
fn holly_laid(count: u32, armed: bool, scale: f32) -> HollyBranch {
    let empty = || HollyBranch {
        parts: Vec::new(),
        leaves: 0,
        scale,
        drawn: 0,
        armed,
    };
    let mut branch = empty();
    let foot = Vec2::new(0.0, 0.003);
    let bare = count.saturating_sub(2 * HOLLY_YEAR);
    // Where the main shoot's joints will be, without drawing it yet.
    let joints = empty().shoot(foot, Vec2::Y, (count, bare), 0.06);
    // Side shoots from the wood of the years before, the lowest behind the rest, by turns
    // to one side and the other. They are longest from the end of a year's growth.
    let older = count.saturating_sub(HOLLY_YEAR) as usize;
    branch.drawn = 700;
    let mut side = 1.0f32;
    for (k, &(at, d)) in joints.iter().take(older).enumerate() {
        let (a, b, c) = (branch.own(), branch.own(), branch.own());
        if k % 2 == 1 && a < 0.8 || k == 0 {
            continue;
        }
        let grown = (older - k) as f32 * 0.5;
        let n = (4.5 + grown + 3.0 * (b - 0.5)).round().clamp(3.0, 11.0) as u32;
        let angle = (50.0 + 14.0 * (c - 0.5)).to_radians();
        let dir = Vec2::from_angle(-side * angle).rotate(d);
        branch.shoot(at, dir, (n, 0), side * 0.4);
        side = -side;
    }
    // The main shoot over them.
    branch.drawn = 0;
    branch.shoot(foot, Vec2::Y, (count, bare), 0.06);
    branch
}

/// A holly's card of about `count` leaves at `q`, in card lengths from its foot: the end of
/// a branch. Its main shoot makes nine leaves a year, 13 mm apart; side shoots grow from
/// the wood of the years before. A leaf is 6 cm long whatever the count, so a card of 6
/// leaves is one shoot of 12 cm and one of 40 a branch of 25 cm.
fn holly_card(count: u32, q: Vec2) -> LaidAt {
    const MOST: usize = HOLLY_MOST as usize + 1;
    static BANDS: [OnceLock<Vec<Vec<HollyPart>>>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(HOLLY_MOST);
    // A point is tested only against what reaches into its band of the card.
    let bands = BANDS[count as usize].get_or_init(|| {
        let armed = count <= HOLLY_ARMED;
        let mut long = 2;
        while long < 30 && holly_branch(long, armed).leaves < count {
            long += 1;
        }
        let parts = holly_branch(long, armed).parts;
        (0..HOLLY_BANDS)
            .map(|band| {
                let middle = (band as f32 + 0.5) / HOLLY_BANDS as f32;
                let near = |p: &&HollyPart| {
                    (p.middle.y - middle).abs() <= p.reach + 0.5 / HOLLY_BANDS as f32
                };
                parts.iter().filter(near).copied().collect()
            })
            .collect()
    });
    let mut at = LaidAt::NOTHING;
    let band = (q.y.clamp(0.0, 1.0) * HOLLY_BANDS as f32) as usize;
    for part in &bands[band.min(HOLLY_BANDS - 1)] {
        at.holly(q, part);
    }
    at
}

/// Up to this many leaves to a card all of them are spiny.
const HOLLY_ARMED: u32 = 18;

impl LaidAt {
    /// Lays a piece of a holly's card over what is there.
    fn holly(&mut self, q: Vec2, part: &HollyPart) {
        if q.distance_squared(part.middle) > part.reach * part.reach {
            return;
        }
        match part.piece {
            HollyPiece::Leaf(base, dir, len, wide, spines) => {
                let foot = base + dir * len * (HOLLY_STALK / HOLLY_LEAF);
                if self.cover(0.011 * len - segment(q, base, foot).0) {
                    // A stalk is as pale as the midrib.
                    self.vein = 0.0;
                    self.up = part.up;
                }
                let rel = (q - foot) / len;
                let local = Vec2::new(rel.perp_dot(dir), rel.dot(dir));
                let at = holly_blade(local, wide, spines);
                let d = at.d * len;
                if self.cover(d) {
                    self.vein = at.vein * len * 2.6;
                    self.within = Vec2::new(local.x / wide, local.y);
                    self.up = part.up;
                    // The sky lies to the upper left of the card. The half of the blade
                    // that rises towards it mirrors it, and so does a lifted stretch of
                    // the rim, between the side veins.
                    let sky = dir.perp().dot(Vec2::new(-0.6, 0.8));
                    let across = -local.x / wide * sky;
                    let lift = at.wave * sky.signum() * -local.x.signum();
                    self.lit =
                        1.0 + 0.28 * at.wave + 0.12 * across - 0.1 * (1.0 - at.quilt).powi(3);
                    let sheen =
                        smoothstep(0.12, 0.4, across) * (1.0 - smoothstep(0.5, 0.95, across));
                    let along =
                        smoothstep(0.08, 0.3, local.y) * (1.0 - smoothstep(0.6, 0.92, local.y));
                    let spot = smoothstep(0.35, 0.85, lift) * smoothstep(0.2, 0.6, at.quilt);
                    self.gloss = (0.55 * sheen * along * (0.35 + 0.65 * at.quilt) + 0.5 * spot)
                        .min(0.65)
                        * (0.3 + 0.7 * part.gloss);
                } else {
                    self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.016, -d));
                    self.beside = self.beside.min(-d);
                }
            }
            HollyPiece::Wood(a, b, half, age) => {
                let (d, _) = segment(q, a, b);
                if self.cover(half - d) {
                    let lit = 1.1 - 0.25 * (q - a).perp_dot((b - a).normalize_or(Vec2::Y)) / half;
                    self.wood = Some(scale3(mix3(HOLLY_SHOOT, HOLLY_WOOD, age), lit));
                }
            }
        }
    }
}

/// Width of a currant's card divided by its length.
const CURRANT_CARD: f32 = 0.92;
/// The most leaves on it.
pub const CURRANT_MOST: u32 = 40;
/// From one leaf to the next along a shoot, the length of a blade from its stalk to its
/// tip and of the stalk, all in millimetres on the branch.
const CURRANT_STEP: f32 = 24.0;
const CURRANT_LEAF: f32 = 56.0;
const CURRANT_STALK: f32 = 42.0;
/// The lobes of one half of a blade, the middle one first: which way each points from the
/// end of the stalk in degrees, its length and half its width, in lengths of the blade.
const CURRANT_LOBES: [(f32, f32, f32); 3] =
    [(0.0, 1.0, 0.34), (52.0, 0.86, 0.3), (110.0, 0.5, 0.25)];
/// On the card of a single leaf: where the blade starts, and how long it is from there.
const CURRANT_FOOT: f32 = 0.25;
const CURRANT_BLADE: f32 = 0.7;
/// The teeth along one side of a blade length.
const CURRANT_TEETH: f32 = 9.0;
/// A currant's shoot of the year, and its older wood.
const CURRANT_SHOOT: Rgb = [0.42, 0.47, 0.2];
const CURRANT_WOOD: Rgb = [0.44, 0.35, 0.26];
/// How many bands its card is searched in.
const CURRANT_BANDS: usize = 12;

/// What a currant's blade shows at a point, see [`currant_blade`].
struct CurrantAt {
    /// How far inside the outline, and how far from a vein, in blade lengths.
    d: f32,
    vein: f32,
    /// The blade bulges between its side veins: 0 on one to 1 half way to the next.
    quilt: f32,
    /// How far from one of its five main veins, in blade lengths.
    main: f32,
}

/// A currant's leaf at `q`, across and along from the end of its stalk, in lengths of the
/// blade from there to its tip. Every lobe is a blunt egg on a main vein of its own, and
/// where two of them meet the edge turns in.
fn currant_blade(q: Vec2) -> CurrantAt {
    let side = Vec2::new(q.x.abs(), q.y);
    let mut best = CurrantAt {
        d: f32::MIN,
        vein: f32::MAX,
        quilt: 0.0,
        main: f32::MAX,
    };
    let mut mains = f32::MAX;
    for (k, (angle, long, wide)) in CURRANT_LOBES.into_iter().enumerate() {
        let (sin, cos) = angle.to_radians().sin_cos();
        let along = (side.x * sin + side.y * cos) / long;
        let across = (side.x * cos - side.y * sin) / long;
        let x = across.abs();
        let t = along.clamp(0.0, 1.0);
        let egg = (std::f32::consts::PI * t.powf(0.92)).sin().max(0.0);
        let half = wide / long * egg.powf(mix(0.62, 0.95, smoothstep(0.5, 1.0, t)));
        // A tooth leans towards the tip: the edge swells along it and drops behind it.
        // Every other one is smaller.
        let saw = t * CURRANT_TEETH * long + 0.35 * across.signum() + 0.3 * k as f32;
        let tooth = saw - saw.floor();
        let large = if saw.floor() as i32 % 2 == 0 {
            1.0
        } else {
            0.6
        };
        let rise = if tooth < 0.7 {
            tooth / 0.7
        } else {
            (1.0 - tooth) / 0.3
        };
        let cut = 0.065 * large * (rise - 0.5);
        let half = half + cut * smoothstep(0.1, 0.4, t) * smoothstep(1.0, 0.9, t);
        let d = ((half - x) * 0.75).min(along + 0.02).min(1.0 - along) * long;
        // Its side veins leave the main one at 45 degrees.
        let rung = (along - 0.75 * x) * 5.5;
        let off = (rung - rung.round()).abs();
        let within = along > 0.12 && x < half;
        let ribs = if within {
            off / 5.5 * 1.5 + 0.004
        } else {
            f32::MAX
        };
        let main = if along > 0.0 { x } else { q.length() };
        mains = mains.min(main * long);
        if d > best.d {
            best.d = d;
            best.quilt = if within { 2.0 * off } else { 0.0 };
            best.vein = ribs * long;
        }
    }
    best.main = mains;
    best.vein = best.vein.min(mains);
    best
}

/// One thing on a currant's card.
#[derive(Clone, Copy)]
enum CurrantPiece {
    /// A leaf: where its stalk leaves the wood, where its blade starts, which way that
    /// points, its length, and how much of that and of its width the eye sees.
    Leaf(Vec2, Vec2, Vec2, f32, Vec2),
    /// A stretch of wood: its two ends, half its width, and how old it is, 0 to 1.
    Wood(Vec2, Vec2, f32, f32),
}

#[derive(Clone, Copy)]
struct CurrantPart {
    piece: CurrantPiece,
    up: f32,
    /// A number of its own from 0 to 1.
    own: f32,
    /// All of it and of its shade lies within `reach` of `middle`.
    middle: Vec2,
    reach: f32,
}

/// Sets out a currant's branch end.
struct CurrantBranch {
    parts: Vec<CurrantPart>,
    /// Millimetres on the branch to card lengths.
    scale: f32,
    /// Counts the random numbers drawn.
    drawn: u32,
}

impl CurrantBranch {
    fn own(&mut self) -> f32 {
        self.drawn += 1;
        let k = self.drawn;
        noise(Vec2::new((k % 61) as f32, (k / 61) as f32), (64, 64), 4409)
    }

    fn put(&mut self, piece: CurrantPiece, up: f32) {
        let (middle, reach) = match piece {
            CurrantPiece::Leaf(base, foot, dir, len, _) => {
                let tip = foot + dir * len;
                let reach = (base.distance(tip) * 0.5).max(len * 0.9);
                ((base + tip) * 0.5, reach + len * 0.45)
            }
            CurrantPiece::Wood(a, b, half, _) => ((a + b) * 0.5, a.distance(b) * 0.5 + half),
        };
        let own = self.own();
        self.parts.push(CurrantPart {
            piece,
            up,
            own,
            middle,
            reach: reach + 0.02,
        });
    }

    /// A leaf from `base` whose stalk points `lean` degrees off `up`, to the right when
    /// `side` is 1. Its blade is `size` of a full one and turns a little further down.
    fn leaf(&mut self, base: Vec2, up: Vec2, (lean, side): (f32, f32), size: f32, fresh: f32) {
        let mm = self.scale;
        let (a, b, c, d) = (self.own(), self.own(), self.own(), self.own());
        let stalk = Vec2::from_angle(-side * lean.to_radians()).rotate(up);
        let foot = base + stalk * CURRANT_STALK * mm * size * (0.75 + 0.5 * a);
        let turn = (14.0 + 34.0 * (b - 0.35)).to_radians();
        let dir = Vec2::from_angle(-side * turn).rotate(stalk);
        // No two blades face the eye alike: one looks short, the next one narrow.
        let seen = Vec2::new(0.8 + 0.2 * c, 0.72 + 0.28 * d);
        self.put(
            CurrantPiece::Leaf(base, foot, dir, CURRANT_LEAF * mm * size, seen),
            fresh,
        );
    }
}

/// Sets out the `count` leaves of a currant's card, see [`currant_card`].
fn currant_branch(count: u32) -> CurrantBranch {
    // Set out once to see how far it reaches, then again to fill the card.
    let draft = 0.5 / (count as f32 * CURRANT_STEP + 100.0);
    let reach = currant_laid(count, draft)
        .parts
        .iter()
        .flat_map(|part| match part.piece {
            CurrantPiece::Leaf(_, foot, dir, len, seen) => {
                let out = dir.perp() * len * seen.x;
                let tip = foot + dir * len * seen.y;
                let lobe = foot + dir * len * seen.y * 0.5;
                [
                    tip,
                    lobe + out * 0.8,
                    lobe - out * 0.8,
                    foot + out * 0.5,
                    foot - out * 0.5,
                ]
            }
            CurrantPiece::Wood(_, b, ..) => [b; 5],
        })
        .fold(0.0f32, |most, p| {
            most.max(p.y).max(p.x.abs() * 2.0 / CURRANT_CARD)
        });
    currant_laid(count, draft * 0.965 / reach)
}

/// How many of the `count` leaves of a card stand on the shoot of the year; the rest
/// are tufts on spurs of the older wood below it.
fn currant_shoot(count: u32) -> u32 {
    if count <= 6 { count } else { 4 + count / 4 }
}

/// [`currant_branch`] at `scale`.
fn currant_laid(count: u32, scale: f32) -> CurrantBranch {
    let mut branch = CurrantBranch {
        parts: Vec::new(),
        scale,
        drawn: 0,
    };
    let mm = scale;
    let single = currant_shoot(count);
    let tufted = count - single;
    let spurs = tufted.div_ceil(4);
    // The wood of the years before, with a spur every few centimetres by turns on its
    // two sides, then the shoot of this year.
    let foot = Vec2::new(0.0, 0.004);
    let mut at = foot;
    let mut dir = Vec2::Y;
    let mut nodes = vec![];
    for k in 0..spurs {
        let next = at + dir * mm * (26.0 + 12.0 * branch.own());
        nodes.push((at, next, dir, true));
        at = next;
        dir = Vec2::from_angle(0.1 * (branch.own() - 0.5) + if k % 2 == 0 { 0.06 } else { -0.06 })
            .rotate(dir);
    }
    for k in 0..single {
        let young = single - 1 - k;
        let short = match young {
            0 => 0.35,
            1 => 0.6,
            2 => 0.85,
            _ => 1.0,
        };
        let next = at + dir * mm * CURRANT_STEP * short * (0.85 + 0.3 * branch.own());
        nodes.push((at, next, dir, false));
        at = next;
        dir = Vec2::from_angle(if k % 2 == 0 { -0.09 } else { 0.09 }).rotate(dir);
    }
    // The spurs behind the wood, the wood, then the leaves before it, the youngest on top.
    let mut left = tufted;
    let mut front = vec![];
    for (k, &(_, node, dir, _)) in nodes.iter().take(spurs as usize).enumerate() {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let n = left.div_ceil(spurs - k as u32);
        left -= n;
        let end = node + (dir.perp() * -side * 5.0 + dir * 4.0) * mm;
        branch.put(CurrantPiece::Wood(node, end, 1.7 * mm, 1.0), 0.0);
        for j in 0..n {
            let f = (j as f32 + 0.5) / n as f32;
            let lean = 112.0 - 118.0 * f + 26.0 * (branch.own() - 0.5);
            let size = (0.62 + 0.38 * branch.own()) * if j == 0 { 0.8 } else { 1.0 };
            let leaf = (end, dir, (lean, side), size, 0.1 + 0.15 * branch.own());
            if j % 2 == 0 {
                branch.leaf(leaf.0, leaf.1, leaf.2, leaf.3, leaf.4);
            } else {
                front.push(leaf);
            }
        }
    }
    let total = nodes.len() as f32;
    for (k, &(a, b, _, old)) in nodes.iter().enumerate() {
        let half = mix(1.6, 0.8, k as f32 / total) * mm;
        branch.put(
            CurrantPiece::Wood(a, b, half, if old { 1.0 } else { 0.0 }),
            0.0,
        );
    }
    for leaf in front {
        branch.leaf(leaf.0, leaf.1, leaf.2, leaf.3, leaf.4);
    }
    for (k, &(_, node, dir, _)) in nodes.iter().skip(spurs as usize).enumerate() {
        let young = single - 1 - k as u32;
        let side = if (k + spurs as usize).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let (lean, size, fresh) = match young {
            0 => (8.0, 0.5, 1.0),
            1 => (30.0, 0.68, 0.75),
            2 => (44.0, 0.86, 0.5),
            _ => (58.0, 1.0, 0.2),
        };
        let lean = lean + 22.0 * (branch.own() - 0.5);
        let size = size * (0.88 + 0.24 * branch.own());
        branch.leaf(node, dir, (lean, side), size, fresh);
    }
    branch
}

/// A currant's card of `count` leaves at `q`, in card lengths from its foot. Up to six
/// leaves make one shoot of the year, its leaves 24 mm apart on long stalks and smaller
/// towards its tip. With more it stands on older wood, whose spurs carry the rest in
/// tufts of three or four. A blade is 5 cm long from its stalk to its tip whatever the
/// count.
fn currant_card(count: u32, q: Vec2) -> LaidAt {
    const MOST: usize = CURRANT_MOST as usize + 1;
    static BANDS: [OnceLock<Vec<Vec<CurrantPart>>>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(CURRANT_MOST);
    // A point is tested only against what reaches into its band of the card.
    let bands = BANDS[count as usize].get_or_init(|| {
        let parts = currant_branch(count).parts;
        (0..CURRANT_BANDS)
            .map(|band| {
                let middle = (band as f32 + 0.5) / CURRANT_BANDS as f32;
                let near = |p: &&CurrantPart| {
                    (p.middle.y - middle).abs() <= p.reach + 0.5 / CURRANT_BANDS as f32
                };
                parts.iter().filter(near).copied().collect()
            })
            .collect()
    });
    let mut at = LaidAt::NOTHING;
    let band = (q.y.clamp(0.0, 1.0) * CURRANT_BANDS as f32) as usize;
    for part in &bands[band.min(CURRANT_BANDS - 1)] {
        at.currant(q, part);
    }
    at
}

/// A single currant's leaf at `q`, in card lengths from its foot: the blade, with the net of fine veins between the side veins that shows up close.
fn currant_single(q: Vec2) -> LaidAt {
    let part = CurrantPart {
        piece: CurrantPiece::Leaf(
            // Its stalk is a mesh of its own.
            Vec2::new(0.0, CURRANT_FOOT),
            Vec2::new(0.0, CURRANT_FOOT),
            Vec2::Y,
            CURRANT_BLADE,
            Vec2::ONE,
        ),
        up: 0.3,
        own: 0.5,
        middle: Vec2::new(0.0, 0.5),
        reach: 1.0,
    };
    let mut at = LaidAt::NOTHING;
    at.currant(q, &part);
    if at.d > 0.0 && at.vein > 0.0 {
        let (wall, own) = membrane(q, 22.0);
        at.lit *= 0.98 + 0.04 * own;
        // The net is shallow next to the side veins, and its cells are round on top.
        at.vein = (at.vein * 0.6).min(wall * 2.5 + 0.02);
    }
    at
}

/// The veins of a single currant's leaf as they show from below, at `uv` of its card: a
/// half on the blade between them, up to 1 on the main veins, which stand out pale and
/// downy, and down to 0 on the net of fine ones, dark green lines on the grey blade.
fn currant_below(uv: Vec2) -> f32 {
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let q = Vec2::new(p.x * LeafShape::Palmate.aspect() * 0.5, p.y);
    let local = (q - Vec2::new(0.0, CURRANT_FOOT)) / CURRANT_BLADE;
    let at = currant_blade(local);
    // A main vein is thickest at the stalk and gone at the tip of its lobe.
    let width = mix(0.02, 0.005, local.length().min(1.0));
    let main = 1.0 - smoothstep(width * 0.5, width, at.main);
    let side = 0.7 * (1.0 - smoothstep(0.004, 0.014, at.vein));
    let raised = main.max(side);
    // The net the top has, and a finer one in its cells.
    let line = |cells: f32, wide: f32| {
        let (wall, _) = membrane(q, cells);
        1.0 - smoothstep(wide * 0.3, wide, wall)
    };
    let net = line(22.0, 0.0032).max(0.4 * line(50.0, 0.002));
    let grain = noise(q * 0.6, (256, 256), 83) - 0.5;
    0.5 + 0.5 * raised - (0.42 * net - 0.12 * grain) * (1.0 - raised)
}

/// On the card of a bramble's leaf: where its stalk ends and the leaflets start.
const BRAMBLE_FOOT: f32 = 0.3;
/// The leaflets of one half of a leaf, the one at the end first: which way each points
/// from the end of the leaf's stalk in degrees, then the length of its own stalk, that of
/// its blade, and half the width of that, all in card lengths.
pub(crate) const BRAMBLE_LEAFLETS: [(f32, f32, f32, f32); 3] = [
    (0.0, 0.2, 0.48, 0.18),
    (70.0, 0.08, 0.44, 0.155),
    (142.0, 0.03, 0.33, 0.103),
];
/// See [`LeafShape::outline`].
const BRAMBLE_OUTLINE: [(f32, f32); 12] = [
    (0.01, 0.44),
    (0.13, 0.47),
    (0.2, 0.47),
    (0.25, 0.74),
    (0.35, 0.89),
    (0.47, 0.98),
    (0.55, 0.75),
    (0.59, 0.34),
    (0.7, 0.38),
    (0.8, 0.36),
    (0.9, 0.21),
    (0.98, 0.02),
];
const BRAMBLE_OUTLINE_THREE: [(f32, f32); 10] = [
    (0.21, 0.5),
    (0.25, 0.74),
    (0.35, 0.89),
    (0.47, 0.98),
    (0.55, 0.75),
    (0.59, 0.34),
    (0.7, 0.38),
    (0.8, 0.36),
    (0.9, 0.21),
    (0.98, 0.02),
];
/// Half the width of the stalks painted on the card, in card lengths.
const BRAMBLE_STALK_WIDE: f32 = 0.0062;
/// How many side veins a leaflet has in one half, and how steeply they rise.
const BRAMBLE_VEINS: f32 = 7.5;
const BRAMBLE_SLANT: f32 = 0.75;
/// The veins as they show from above, and the stalks of a leaf and its leaflets: red where
/// the sun gets to them.
const BRAMBLE_VEIN: Rgb = [0.48, 0.58, 0.24];
const BRAMBLE_STALK: Rgb = [0.4, 0.22, 0.19];

/// What a bramble's leaflet shows at a point, see [`bramble_leaflet`].
struct LeafletAt {
    /// How far inside the outline, from a side vein and from the midrib, in blade lengths.
    d: f32,
    side: f32,
    main: f32,
    /// Where between two side veins it lies: 0 on one to 1 on the next.
    between: f32,
}

/// A leaflet `wide` from its midrib to its edge at `q`, across and along from its foot, in
/// lengths of its blade. It is an egg that ends in a short point. A straight side vein runs
/// out to every large tooth, with smaller teeth between them.
fn bramble_leaflet(q: Vec2, wide: f32, number: usize) -> LeafletAt {
    // No two leaflets are cut alike: one is fuller at its foot, the next bends aside.
    let own = |k: usize| noise(Vec2::new((number * 7 + k) as f32, 0.0), (64, 64), 97) - 0.5;
    let q = Vec2::new(q.x + 0.12 * own(0) * q.y * (1.0 - q.y), q.y);
    let (x, t) = (q.x.abs(), q.y.clamp(0.0, 1.0));
    // The blade is an egg as far as here, and a drawn-out point beyond.
    let full = (t / 0.93).min(1.0);
    let egg = (std::f32::consts::PI * full.powf(0.93 + 0.16 * own(1)))
        .sin()
        .max(0.0);
    let half = wide * egg.powf(mix(0.6, 0.74, smoothstep(0.5, 0.9, t)));
    let half = half.max(0.5 * (1.0 - t) * smoothstep(0.76, 0.93, t));
    // The two halves are not quite alike.
    let aside = 0.3 * q.x.signum() + own(2);
    let rung = |x: f32| (t - BRAMBLE_SLANT * x * (1.0 + 0.7 * x)) * BRAMBLE_VEINS + aside;
    // A tooth swells towards the tip and drops behind its point.
    let tooth = |at: f32| {
        let f = at - at.floor();
        if f < 0.72 { f / 0.72 } else { (1.0 - f) / 0.28 }
    };
    // Round the foot of the blade no side veins meet the edge, and the teeth follow the
    // way round it.
    let round = smoothstep(0.32, 0.12, t);
    let edge = mix(rung(half), -3.4 * half.atan2(t), round);
    let cut = 0.036 * (tooth(edge + 0.28) - 0.6) + 0.026 * (tooth(edge * 3.0 + 0.1) - 0.5);
    let cut = cut * (1.0 + 0.35 * round);
    let half = half + cut * smoothstep(0.0, 0.06, t) * smoothstep(1.0, 0.9, t);
    let d = ((half - x) * 0.8).min(q.y + 0.004).min(1.0 - q.y);
    let at = rung(x);
    let off = (at - at.round()).abs();
    LeafletAt {
        d,
        side: if q.y > 0.04 {
            off / BRAMBLE_VEINS * 0.8
        } else {
            f32::MAX
        },
        main: if q.y > 0.0 { x } else { q.length() },
        between: at - at.floor(),
    }
}

/// The leaflet of a bramble's leaf that the point `q` belongs to, in card lengths from the
/// end of the leaf's stalk: where it lies on that, its length, and its number.
fn bramble_at(q: Vec2) -> (LeafletAt, Vec2, f32, usize) {
    let side = Vec2::new(q.x.abs(), q.y);
    let mut best: Option<(LeafletAt, Vec2, f32, usize)> = None;
    for (k, (angle, stalk, long, wide)) in BRAMBLE_LEAFLETS.into_iter().enumerate() {
        let dir = Vec2::from_angle((90.0 - angle).to_radians());
        // To the right of the leaflet's own midrib is towards the foot of the leaf.
        let mut local = Vec2::new(side.perp_dot(dir), side.dot(dir) - stalk) / long;
        if k == 0 {
            local.x *= q.x.signum();
        }
        let number = if k == 0 {
            0
        } else {
            2 * k - usize::from(q.x > 0.0)
        };
        let at = bramble_leaflet(local, wide / long, number);
        if best.as_ref().is_none_or(|b| at.d * long > b.0.d * b.2) {
            best = Some((at, local, long, number));
        }
    }
    best.expect("a leaf has leaflets")
}

/// How far `q` is from the stalks of the leaflets, in card lengths.
fn bramble_stalks(q: Vec2) -> f32 {
    let side = Vec2::new(q.x.abs(), q.y);
    BRAMBLE_LEAFLETS
        .into_iter()
        .map(|(angle, stalk, ..)| {
            let dir = Vec2::from_angle((90.0 - angle).to_radians());
            segment(side, Vec2::ZERO, dir * (stalk + 0.01)).0
        })
        .fold(f32::MAX, f32::min)
}

/// A bramble's leaf at `q`, in card lengths from the foot of its card.
fn bramble_single(q: Vec2) -> LaidAt {
    let q = q - Vec2::new(0.0, BRAMBLE_FOOT);
    let mut laid = LaidAt::NOTHING;
    if laid.cover(BRAMBLE_STALK_WIDE - bramble_stalks(q)) {
        laid.wood = Some(BRAMBLE_STALK);
    }
    let (at, local, long, number) = bramble_at(q);
    if !laid.cover(at.d * long) {
        return laid;
    }
    // The blade is folded between its side veins: one flank of each fold rises to the
    // light and the next falls from it. Fine veins join the side veins like rungs.
    let fold = (std::f32::consts::TAU * at.between).sin();
    let arch = (std::f32::consts::PI * at.between).sin();
    let (wall, own) = membrane(q, 34.0);
    let rim = smoothstep(0.0, 0.05, at.d) * smoothstep(0.0, 0.04, at.main);
    laid.vein = (at.side * long * 2.2 + 0.0015)
        .min(at.main * long * 1.5)
        .min(wall * 3.0 + 0.011);
    laid.within = Vec2::new(local.x, local.y.clamp(0.0, 1.0));
    laid.up = 0.3;
    laid.lit = 0.95 + 0.02 * number as f32 + 0.04 * own + 0.045 * fold * rim;
    laid.gloss = 0.06 * smoothstep(0.2, 0.9, fold) * rim;
    laid.bulge = arch * (0.55 + 0.45 * rim) * smoothstep(0.0, 0.05, at.main)
        + 0.24 * smoothstep(0.0, 0.006, wall);
    laid
}

/// The underside of a bramble's leaf at `uv` of its card, as [`currant_below`]: white felt
/// on which every vein stands out, the main ones most.
fn bramble_below(uv: Vec2) -> f32 {
    let q = Vec2::new(uv.x - 0.5, 1.0 - uv.y - BRAMBLE_FOOT);
    if bramble_stalks(q) < BRAMBLE_STALK_WIDE {
        return 1.0;
    }
    let (at, local, long, _) = bramble_at(q);
    let width = mix(0.03, 0.006, local.y.clamp(0.0, 1.0));
    let main = 1.0 - smoothstep(width * 0.45, width, at.main);
    let side = 0.75 * (1.0 - smoothstep(0.005, 0.014, at.side));
    let (wall, _) = membrane(q, 34.0);
    let net = 0.28 * (1.0 - smoothstep(0.001, 0.004, wall));
    let grain = noise(q * 0.8, (256, 256), 89) - 0.5;
    // In the folds between the side veins the felt is in shade.
    let hollow = 0.1 * (std::f32::consts::PI * at.between).sin() * smoothstep(0.0, 0.1, at.d);
    let raised = main.max(side).max(net) * smoothstep(-0.01, 0.0, at.d * long);
    0.5 + 0.5 * raised - (hollow + 0.1 * grain.max(0.0)) * (1.0 - raised)
}

impl LaidAt {
    /// Lays a piece of a currant's card over what is there.
    fn currant(&mut self, q: Vec2, part: &CurrantPart) {
        if q.distance_squared(part.middle) > part.reach * part.reach {
            return;
        }
        match part.piece {
            CurrantPiece::Leaf(base, foot, dir, len, seen) => {
                if self.cover(0.017 * len - segment(q, base, foot).0) {
                    // A stalk is as pale as the main veins.
                    self.vein = 0.0;
                    self.up = part.up;
                }
                let rel = (q - foot) / len;
                let local = Vec2::new(rel.perp_dot(dir), rel.dot(dir)) / seen;
                let at = currant_blade(local);
                let d = at.d * len * seen.min_element();
                if self.cover(d) {
                    self.vein = at.vein * len * 3.0;
                    self.within = Vec2::new(local.x, local.y.clamp(0.0, 1.0));
                    self.up = part.up;
                    self.lit = 0.9 + 0.2 * part.own + 0.1 * at.quilt - 0.05;
                    // The half that rises towards the sky is a little lighter.
                    let sky = dir.perp().dot(Vec2::new(-0.6, 0.8));
                    self.gloss = 0.16 * smoothstep(0.1, 0.45, -local.x * sky) * at.quilt;
                } else {
                    self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.016, -d));
                    self.beside = self.beside.min(-d);
                }
            }
            CurrantPiece::Wood(a, b, half, age) => {
                let (d, _) = segment(q, a, b);
                if self.cover(half - d) {
                    let lit = 1.1 - 0.25 * (q - a).perp_dot((b - a).normalize_or(Vec2::Y)) / half;
                    self.wood = Some(scale3(mix3(CURRANT_SHOOT, CURRANT_WOOD, age), lit));
                }
            }
        }
    }
}

/// Width of a single willow leaf's card, and of a card of several, against its length.
const WILLOW_ASPECT: f32 = 0.24;
const WILLOW_CARD: f32 = 0.45;
/// The most leaves on it.
pub const WILLOW_MOST: u32 = 110;
/// Half the width of a blade against its length, and the length of its stalk.
const WILLOW_HALF: f32 = 0.075;
const WILLOW_STALK: f32 = 0.07;
/// From one leaf to the next along a shoot, in lengths of a leaf: 27 mm to a leaf of 10 cm.
const WILLOW_NODE: f32 = 0.27;

/// A willow's leaf with its stalk at the origin and its tip near (0, 1), swept aside by
/// `bend` at the tip: how far `q` lies inside the blade, and how far from its midrib.
fn willow_blade(q: Vec2, bend: f32) -> (f32, f32) {
    let s = ((q.y - WILLOW_STALK) / (1.0 - WILLOW_STALK)).clamp(0.0, 1.0);
    let x = q.x - bend * s * s;
    // Broadest a third of the way up, a wedge at its foot and long drawn out at its tip.
    let half = 2.95 * WILLOW_HALF * s.powf(0.62) * (1.0 - s).powf(1.05);
    let teeth = 0.05 * WILLOW_HALF * (s * 45.0).fract();
    let d = half - teeth - x.abs();
    let d = if q.y < WILLOW_STALK { -1.0 } else { d };
    (d, x.abs())
}

/// A piece of a willow's card, all of it and of its shade within `reach` of `middle`.
struct WillowPart {
    piece: WillowPiece,
    middle: Vec2,
    reach: f32,
    up: f32,
}

enum WillowPiece {
    /// Where its stalk leaves the shoot, the way it points, its length, how far its tip
    /// sweeps aside, whether it shows its underside, and how brightly it is lit.
    Leaf(Vec2, Vec2, f32, f32, bool, f32),
    /// A stretch of a shoot and half its width.
    Wood(Vec2, Vec2, f32),
}

/// Sets out the `count` leaves of a willow's card, back to front, see [`willow_card`].
fn willow_parts(count: u32) -> Vec<WillowPart> {
    let own = |j: u32, k: u32, s: u32| noise(Vec2::new(j as f32, k as f32), (64, 128), 1409 + s);
    // The shares of its shoots: the one that runs on from card to card, and others to
    // either side of it.
    let shares: &[f32] = match count {
        0..=14 => &[1.0],
        15..=32 => &[0.62, 0.38],
        33..=75 => &[0.42, 0.33, 0.25],
        _ => &[0.31, 0.26, 0.23, 0.2],
    };
    let main = (count as f32 * shares[0]).ceil().max(2.0);
    let len = (1.0 / (WILLOW_NODE * (main - 1.0) + 0.75)).min(0.34);
    let mut parts = Vec::new();
    // The one in the middle hangs in front.
    for (j, share) in shares.iter().enumerate().rev() {
        let j = j as u32;
        let leaves = ((count as f32 * share).round() as u32).max(2);
        let from = [0.0, 0.02, 0.1, 0.05][j as usize];
        let off = if shares.len() > 3 {
            [0.0, 0.09, -0.085, -0.15][j as usize]
        } else {
            [0.0, 0.125, -0.125][j as usize]
        };
        let at = |y: f32| {
            let wave = 0.006 * (y * 17.0 + 2.0 * j as f32).sin() * smoothstep(0.0, 0.1, y);
            Vec2::new(off * smoothstep(from, from + 0.2, y) + wave, y)
        };
        let first = if j == 0 { 0.02 } else { from + 0.08 };
        let step = WILLOW_NODE * len;
        let top = (first + step * (leaves - 1) as f32).min(1.0 - 0.72 * len);
        let step = (top - first) / (leaves - 1) as f32;
        let mut layers = [Vec::new(), Vec::new()];
        for k in 0..leaves {
            let last = k + 1 == leaves;
            let base = at(first + step * k as f32);
            // The leaves stand all round the shoot, two turns to five of them.
            let turn = 0.4 * std::f32::consts::TAU * k as f32 + 0.9 * (own(j, k, 0) - 0.5);
            let (out, near) = turn.sin_cos();
            let long = len * (0.82 + 0.18 * out.abs()) * (0.86 + 0.28 * own(j, k, 1));
            let long = if last { len * 0.7 } else { long };
            let room = ((WILLOW_CARD * 0.5 - off.abs() - 0.012) / long).clamp(0.05, 0.62);
            let most = room.asin().to_degrees();
            let lean = if last {
                4.0
            } else {
                out * (24.0 + 22.0 * own(j, k, 2)).min(most)
            };
            let (sin, cos) = lean.to_radians().sin_cos();
            let dir = Vec2::new(sin, cos);
            // A blade sinks back beside its shoot; its long tip sweeps either way.
            let bend = -0.13 * out + 0.2 * (own(j, k, 3) - 0.5);
            let lit = 0.86 + 0.3 * own(j, k, 5);
            let part = WillowPart {
                piece: WillowPiece::Leaf(base, dir, long, bend, own(j, k, 4) < 0.34, lit),
                middle: base + dir * long * 0.5,
                reach: long * 0.56 + 0.012,
                up: k as f32 / (leaves - 1) as f32,
            };
            layers[usize::from(near > 0.0)].push(part);
        }
        let [behind, front] = layers;
        parts.extend(behind);
        let joints = 14;
        let start = if j == 0 { 0.0 } else { from };
        for k in 0..joints {
            let y = |k: u32| start + (top - start) * k as f32 / joints as f32;
            let (a, b) = (at(y(k)), at(y(k + 1)));
            let thick = if j == 0 { 0.0034 } else { 0.0026 };
            parts.push(WillowPart {
                piece: WillowPiece::Wood(a, b, thick * (1.0 - 0.4 * y(k))),
                middle: (a + b) * 0.5,
                reach: a.distance(b) * 0.5 + 0.01,
                up: 0.5,
            });
        }
        parts.extend(front);
    }
    parts
}

/// A willow's card of `count` leaves at `q`, in card lengths from its foot: a piece of the
/// curtain, up to four golden shoots side by side. The middle one runs on from card to
/// card down a string. The leaves are as long as makes that shoot fill the card: a tenth of a
/// metre on a card of 110 leaves and one metre, or on one of nine leaves and 0.3 metres.
fn willow_card(count: u32, q: Vec2) -> LaidAt {
    const MOST: usize = WILLOW_MOST as usize + 1;
    static PARTS: [OnceLock<Vec<WillowPart>>; MOST] = [const { OnceLock::new() }; MOST];
    let count = count.min(WILLOW_MOST);
    let parts = PARTS[count as usize].get_or_init(|| willow_parts(count));
    let mut at = LaidAt::NOTHING;
    for part in parts {
        at.willow(q, part);
    }
    at
}

impl LaidAt {
    /// Lays a piece of a willow's card over what is there.
    fn willow(&mut self, q: Vec2, part: &WillowPart) {
        if q.distance_squared(part.middle) > part.reach * part.reach {
            return;
        }
        match part.piece {
            WillowPiece::Leaf(base, dir, len, bend, turned, lit) => {
                let turned = f32::from(u8::from(turned));
                if self.cover(0.0018 - segment(q, base, base + dir * len * WILLOW_STALK).0) {
                    // A stalk is as pale as the midrib.
                    self.vein = 0.0;
                    self.up = part.up;
                }
                let rel = (q - base) / len;
                let local = Vec2::new(rel.perp_dot(dir), rel.dot(dir));
                let (d, vein) = willow_blade(local, bend);
                let d = d * len;
                if self.cover(d) {
                    // The midrib is a millimetre wide.
                    self.vein = vein * len * 5.0;
                    let across = (local.x - bend * local.y * local.y) / WILLOW_HALF;
                    self.within = Vec2::new(across, local.y);
                    self.up = part.up;
                    self.lit = lit;
                    self.turned = turned;
                } else {
                    self.shade = self.shade.max(1.0 - smoothstep(0.0, 0.009, -d));
                    self.beside = self.beside.min(-d);
                }
            }
            WillowPiece::Wood(a, b, half) => {
                let (d, _) = segment(q, a, b);
                if self.cover(half - d) {
                    let lit = 1.1 - 0.25 * (q - a).perp_dot((b - a).normalize_or(Vec2::Y)) / half;
                    self.wood = Some(scale3(WILLOW_SHOOT, lit));
                }
            }
        }
    }
}

/// The card of a shape whose leaves are laid over one another, see [`LaidAt`], at `p` of
/// the picture, across it from -1 to 1. `None` for every other shape.
fn laid_spray(shape: LeafShape, count: u32, p: Vec2) -> Option<LaidAt> {
    match shape {
        LeafShape::Cleft => Some(cleft_spray(count, p)),
        LeafShape::Pinnate => Some(rose_card(count, Vec2::new(p.x * ROSE_CARD * 0.5, p.y))),
        LeafShape::Paired => Some(box_card(count, Vec2::new(p.x * BOX_CARD * 0.5, p.y))),
        LeafShape::Spined => Some(holly_card(count, Vec2::new(p.x * HOLLY_CARD * 0.5, p.y))),
        LeafShape::Trailing if count > 1 => {
            Some(willow_card(count, Vec2::new(p.x * WILLOW_CARD * 0.5, p.y)))
        }
        LeafShape::Palmate if count <= 1 => Some(currant_single(Vec2::new(
            p.x * LeafShape::Palmate.aspect() * 0.5,
            p.y,
        ))),
        LeafShape::Digitate => Some(bramble_single(Vec2::new(p.x * 0.5, p.y))),
        LeafShape::Crenate => Some(spindle_single(Vec2::new(p.x * SPINDLE_ASPECT * 0.5, p.y))),
        LeafShape::Lobed => Some(lobed_single(Vec2::new(p.x * LOBED_ASPECT * 0.5, p.y))),
        LeafShape::Serrate => Some(apple_single(Vec2::new(p.x * APPLE_ASPECT * 0.5, p.y))),
        LeafShape::FiveLobed => Some(maple_single(Vec2::new(p.x * MAPLE_ASPECT * 0.5, p.y))),
        LeafShape::DoubleSerrate => Some(cherry_single(Vec2::new(p.x * CHERRY_ASPECT * 0.5, p.y))),
        LeafShape::Palmate => Some(currant_card(
            count,
            Vec2::new(p.x * CURRANT_CARD * 0.5, p.y),
        )),
        _ => None,
    }
}

/// Several leaves on a twig: pairs up the stalk and one at the tip. Toothed leaves
/// stand apart on two sides of a longer, zigzag shoot.
fn spray_outline(shape: LeafShape, count: u32, p: Vec2) -> (f32, f32) {
    let (d, vein, _, _) = spray_leaves(shape, count, p);
    (d, vein)
}

/// [`spray_outline`], how far up the shoot the leaf at `p` sits (0 the lowest and
/// oldest, 1 the one at the tip, which opened last), and where `p` lies in that leaf:
/// across it from -1 to 1 and along it from 0 to 1.
fn spray_leaves(shape: LeafShape, count: u32, p: Vec2) -> (f32, f32, f32, Vec2) {
    if let Some(at) = laid_spray(shape, count, p) {
        return (at.d, at.vein, at.up, at.within);
    }
    let q = Vec2::new(p.x * SPRAY_ASPECT * 0.5, p.y);
    let apart = shape.zigzag();
    let on = stalked(shape);
    let (twig_top, apart_len) = if apart {
        toothed_shoot(shape, count)
    } else {
        (0.6, 0.4)
    };
    let twig = if apart {
        toothed_twig(shape, count, q)
    } else {
        segment(q, Vec2::ZERO, Vec2::new(0.0, twig_top)).0
    };
    let thick = if let Some(on) = &on {
        on.twig
    } else if shape == LeafShape::Oblique {
        0.0045
    } else if apart {
        0.006
    } else {
        0.011
    };
    let mut best = thick - twig;
    let mut vein = f32::MAX;
    let mut up = 0.0;
    let mut within = Vec2::ZERO;
    let aspect = shape.aspect();
    let side_count = count.saturating_sub(1).max(1);
    for i in 0..count {
        // A stalked leaf hangs out on its stalk, and no two hang quite alike: the
        // stalks differ in length and angle and the blades turn on them, as on a
        // real shoot. A heart's larger lobe is the one towards the base of the
        // shoot, on either side.
        let mut stalk = 0.0;
        let mut mirror = 1.0;
        let mut turn = 0.0;
        let (base, dir, len) = if i == 0 {
            if let Some(on) = &on {
                stalk = on.stalk * 0.8;
            }
            (Vec2::new(0.0, twig_top), Vec2::Y, apart_len)
        } else if let Some(on) = &on {
            let (base, sign) = toothed_node(shape, count, i);
            let k = (i - 1) as f32 / side_count as f32;
            let sway = ((i * 7) % 5) as f32 / 2.0 - 1.0;
            let lean = (on.lean.0 - on.lean.1 * k).to_radians() + 0.09 * sway;
            stalk = on.stalk * (1.0 + 0.25 * (((i * 3) % 4) as f32 - 1.5) / 1.5);
            mirror = sign;
            // The blade hangs a little off the line of its stalk, mostly back
            // towards the base of the shoot.
            turn = 0.12 + 0.14 * (((i * 5) % 7) as f32 / 3.0 - 1.0);
            (
                base,
                Vec2::new(sign * lean.sin(), lean.cos()),
                apart_len * (1.0 - 0.07 * ((i - 1) % 3) as f32),
            )
        } else if apart {
            let (base, sign) = toothed_node(shape, count, i);
            let lean = 1.0 - 0.2 * (i - 1) as f32 / side_count as f32;
            // An elm's lowest leaves are little over half the size of the last
            // ones, and the low half of each blade is the one towards the tip.
            let grown = if shape == LeafShape::Oblique {
                mirror = sign;
                0.58 + 0.42 * ((i - 1) as f32 / side_count as f32).powf(0.8)
            } else {
                1.0
            };
            (
                base,
                Vec2::new(sign * lean.sin(), lean.cos()),
                apart_len * grown * (1.0 - 0.08 * ((i - 1) % 3) as f32),
            )
        } else {
            let k = (i - 1) as f32;
            let t = 0.12 + 0.48 * (k / side_count as f32);
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let lean = 0.95 - 0.25 * (k / side_count as f32);
            (
                Vec2::new(0.0, t),
                Vec2::new(sign * lean.sin(), lean.cos()),
                0.4 - 0.05 * (k % 3.0),
            )
        };
        let age = if i == 0 {
            1.0
        } else {
            (i - 1) as f32 / side_count as f32
        };
        let blade = base + dir * stalk * apart_len;
        if stalk > 0.0 {
            let d = 0.0028 - segment(q, base, blade).0;
            if d > best {
                best = d;
                vein = f32::MAX;
                within = Vec2::ZERO;
                up = age;
            }
        }
        let dir = Vec2::from_angle(-mirror * turn).rotate(dir);
        let rel = q - blade;
        let along = rel.dot(dir) / len;
        let across = mirror * (rel.x * dir.y - rel.y * dir.x) / len;
        let local = Vec2::new(across / (aspect * 0.5), along);
        if !(0.0..=1.0).contains(&local.y) || local.x.abs() > 1.0 {
            continue;
        }
        let (d, v) = leaf_outline(shape, local);
        if d * len > best {
            best = d * len;
            vein = v * len;
            within = local;
            up = age;
        }
    }
    (best, vein.min(twig + 0.004), up, within)
}

/// The outline and veins of a leaf texture at `uv`, see [`leaf_outline`], and with
/// `cells` the walls of its cells among the veins: the value of the cell is the third.
fn leaf_lines(shape: LeafShape, spray: u32, cells: f32, uv: Vec2) -> (f32, f32, Option<f32>) {
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let (d, vein) = if spray > 1 {
        spray_outline(shape, spray_count(shape, spray), p)
    } else {
        leaf_outline(shape, p)
    };
    if cells <= 0.0 {
        return (d, vein, None);
    }
    let aspect = leaf_card_aspect(shape, spray);
    let (wall, own) = membrane(Vec2::new(p.x * aspect * 0.5, p.y), cells);
    // A wall is a finer line than a vein.
    (d, vein.min(wall * 2.2 + 0.001), Some(own))
}
/// A hawthorn's, a dog rose's, a box's, a holly's or a currant's card, see
/// [`laid_spray`]. Its leaves lie over one another and its veins are a texel wide, so a
/// texel near a rim or a vein is the mean of four samples. The blades are glossy and flat: with any height, a step from leaf to leaf shows as a row of beads.
fn laid_texel(
    shape: LeafShape,
    color: Rgb,
    accent: Rgb,
    count: u32,
    uv: Vec2,
    texel: f32,
) -> Texel {
    let mottle = fbm(uv, (9, 9), 3, 17);
    let mut sum = [0.0; 3];
    let (mut seen, mut alpha) = (0.0, 0.0);
    let sample = |x: f32, y: f32| {
        let at = uv + Vec2::new(x, y) * texel;
        let p = Vec2::new(at.x * 2.0 - 1.0, 1.0 - at.y);
        laid_spray(shape, count, p).unwrap_or(LaidAt::NOTHING)
    };
    let middle = sample(0.0, 0.0);
    if middle.d < -2.0 * texel {
        return Texel {
            color,
            alpha: 0.0,
            height: mottle * 0.25,
        };
    }
    let plain = middle.rim.min(middle.beside) > 2.0 * texel && middle.vein > 0.016 + 8.0 * texel;
    let quarters = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
    let samples = if plain {
        [middle; 4]
    } else {
        quarters.map(|(x, y)| sample(x, y))
    };
    let taken = if plain { 1 } else { 4 };
    for at in &samples[..taken] {
        let share = smoothstep(-texel, texel, at.d);
        alpha += share;
        if at.d <= 0.0 {
            continue;
        }
        // A narrow blade is no wider than the rim of a broad one.
        let edge = if shape == LeafShape::Trailing {
            0.0
        } else {
            1.0 - smoothstep(0.0, 0.012, at.rim)
        };
        let mut c = mix3(
            scale3(color, 0.82 + 0.36 * mottle),
            accent,
            (edge * 0.35 + (mottle - 0.5) * 0.3).clamp(0.0, 1.0),
        );
        // Veins are paler than the blade.
        let vein = 1.0 - smoothstep(0.002, 0.016, at.vein);
        let pale = [c[0] * 1.5 + 0.06, c[1] * 1.4 + 0.08, c[2] * 1.3 + 0.03];
        c = if shape == LeafShape::Spined {
            let rim = 1.0 - smoothstep(0.0008, 0.003, at.rim);
            mix3(c, HOLLY_RIM, (vein * 0.75).max(rim * 0.8))
        } else if shape == LeafShape::Digitate {
            mix3(c, BRAMBLE_VEIN, vein * 0.42)
        } else if shape == LeafShape::Crenate {
            // The midrib stands out pale from the stalk to the tip, the side veins hardly.
            let main = 0.009 * (1.0 - 0.8 * at.within.y);
            let main = 1.0 - smoothstep(main * 0.5, main + 0.004, at.within.x.abs());
            let rim = 1.0 - smoothstep(0.0, 0.004, at.rim);
            mix3(
                mix3(c, accent, (vein * 0.4).max(rim * 0.45)),
                SPINDLE_VEIN,
                main * 0.85,
            )
        } else if shape == LeafShape::Lobed {
            // The midrib is yellow-green and thins towards the tip, the veins to the
            // lobes are finer and fade into the blade.
            let main = 0.0105 * (1.0 - 0.72 * at.within.y);
            let main = 1.0 - smoothstep(main * 0.5, main + 0.003, at.within.x.abs());
            mix3(mix3(c, LOBED_VEIN, vein * 0.4), LOBED_VEIN, main * 0.85)
        } else if shape == LeafShape::Serrate {
            // The midrib is pale and thins towards the tip, the side veins are sunken lines
            // darker than the blade. The stalk is flushed red at its foot.
            let main = 0.0095 * (1.0 - 0.7 * at.within.y);
            let main = 1.0 - smoothstep(main * 0.5, main + 0.003, at.within.x.abs());
            let red = smoothstep(APPLE_FOOT, 0.02, at.within.y);
            let line = mix3(APPLE_VEIN, APPLE_STALK, red);
            mix3(scale3(c, 1.0 - 0.24 * vein), line, main * 0.7)
        } else if shape == LeafShape::DoubleSerrate {
            // The midrib and the side veins are fine pale lines. The stalk is yellow-green with a flush of
            // red.
            let main = 0.0068 * (1.0 - 0.7 * at.within.y);
            let main = 1.0 - smoothstep(main * 0.5, main + 0.003, at.within.x.abs());
            let red = smoothstep(CHERRY_FOOT + 0.06, CHERRY_FOOT - 0.04, at.within.y);
            let line = mix3(CHERRY_VEIN, CHERRY_STALK, red);
            mix3(mix3(c, CHERRY_VEIN, 0.3 * vein), line, main * 0.85)
        } else if shape == LeafShape::FiveLobed {
            // The five main veins are yellow-green, or yellow in autumn, and thin towards
            // the tips; the finer ones keep more of the blade's colour. So does the stalk.
            let main = 0.0085 * (1.15 - 0.85 * at.within.y);
            let main = 1.0 - smoothstep(main * 0.45, main + 0.003, at.within.x.abs());
            let line = mix3(MAPLE_VEIN, scale3(c, 1.35), 0.4);
            mix3(mix3(c, line, vein * 0.4), line, main * 0.8)
        } else {
            mix3(c, pale, vein * 0.4)
        };
        // The oldest leaves have darkened, the last few are still pale and yellower.
        let fresh = smoothstep(0.2, 0.9, at.up);
        c = mix3(scale3(c, 0.86), mix3(c, accent, 0.75), fresh);
        // One half of a blade faces the light a little more than the other, and a leaf
        // throws a soft shade on what it lies over.
        let half = at.within.x;
        c = scale3(
            c,
            1.0 + 0.08 * half.signum() * smoothstep(0.0, 0.05, half.abs()),
        );
        if at.turned > 0.0 {
            c = [c[0] * 1.15 + 0.03, c[1] * 1.02 + 0.04, c[2] * 1.5 + 0.1];
        }
        c = mix3(scale3(c, at.lit), SKY_ON_LEAF, at.gloss);
        c = scale3(at.wood.unwrap_or(c), 1.0 - 0.4 * at.shade);
        seen += share;
        for (sum, c) in sum.iter_mut().zip(c) {
            *sum += c * share;
        }
    }
    Texel {
        // Outside the outline the leaf colour stays, so that filtering does not darken
        // the edge.
        color: if seen > 0.0 {
            scale3(sum, 1.0 / seen)
        } else {
            color
        },
        alpha: alpha / taken as f32,
        // A leaf alone on its card is wrinkled: the blade bulges between sunken veins.
        height: if shape == LeafShape::Palmate && count <= 1 {
            mottle * 0.25 + 0.28 * smoothstep(0.0, 0.05, middle.vein)
        } else if matches!(
            shape,
            LeafShape::Digitate
                | LeafShape::Crenate
                | LeafShape::Lobed
                | LeafShape::Serrate
                | LeafShape::FiveLobed
                | LeafShape::DoubleSerrate
        ) {
            mottle * 0.1 + 0.27 * middle.bulge
        } else {
            mottle * 0.25
        },
    }
}

fn leaf(
    shape: LeafShape,
    color: Rgb,
    accent: Rgb,
    spray: u32,
    cells: f32,
    uv: Vec2,
    texel: f32,
) -> Texel {
    let laid = matches!(
        shape,
        LeafShape::Cleft
            | LeafShape::Pinnate
            | LeafShape::Paired
            | LeafShape::Spined
            | LeafShape::Trailing
    );
    let alone = matches!(
        shape,
        LeafShape::Palmate
            | LeafShape::Digitate
            | LeafShape::Crenate
            | LeafShape::Lobed
            | LeafShape::Serrate
            | LeafShape::FiveLobed
            | LeafShape::DoubleSerrate
    );
    if laid && spray > 1 || alone && cells <= 0.0 {
        return laid_texel(shape, color, accent, spray_count(shape, spray), uv, texel);
    }
    let (d, vein, cell) = leaf_lines(shape, spray, cells, uv);
    let alpha = smoothstep(-texel, texel, d);
    let vein_line = 1.0 - smoothstep(0.002, 0.012, vein);
    // A birch's blade is smooth, its veins fine and level with it.
    let (vein_line, raised) = if shape == LeafShape::Deltoid {
        (vein_line * 0.45, vein_line * 0.08)
    } else {
        (vein_line, vein_line * 0.6)
    };
    let mottle = fbm(uv, (9, 9), 3, 17);
    let edge = 1.0 - smoothstep(0.0, 0.07, d);
    let mut c = scale3(color, 0.82 + 0.36 * mottle);
    if let Some(own) = cell {
        // Every cell is a pane of its own: a little lighter or darker, some of them
        // towards the accent.
        c = mix3(c, accent, smoothstep(0.55, 1.0, own) * 0.35);
        c = scale3(c, 0.88 + 0.24 * own);
    }
    c = mix3(
        c,
        accent,
        (edge * 0.55 + (mottle - 0.5) * 0.5).clamp(0.0, 1.0) * 0.6,
    );
    // Veins are paler than the blade.
    c = mix3(
        c,
        [c[0] * 1.5 + 0.06, c[1] * 1.4 + 0.08, c[2] * 1.3 + 0.03],
        vein_line * 0.55,
    );
    let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
    let mut fold = 0.0;
    // A hornbeam's blade is folded between its side veins: the flank that rises from
    // a vein catches the light, the one that falls to the next is in its shade. An
    // alder's is quilted the same way, an eighth as deep, and an elm's a quarter as deep.
    let folds = match shape {
        LeafShape::Pleated => Some((PLEATS, 1.0)),
        LeafShape::Notched => Some((NOTCHED_VEINS, 0.12)),
        LeafShape::Oblique => Some((OBLIQUE_VEINS, 0.25)),
        _ => None,
    };
    if let Some((veins, deep)) = folds {
        let within = if spray > 1 {
            spray_leaves(shape, spray_count(shape, spray), p).3
        } else {
            p
        };
        fold = deep * (std::f32::consts::TAU * pleat(veins, within)).sin();
        c = scale3(c, 1.0 + 0.2 * fold * (1.0 - vein_line));
    }
    if shape.zigzag() && spray > 1 {
        // A shoot's leaves open one after another from its base. The oldest have
        // darkened and hardened; the last few are still thin, pale and yellower, in
        // the accent colour.
        let (_, _, up, _) = spray_leaves(shape, spray_count(shape, spray), p);
        let fresh = smoothstep(0.2, 0.9, up);
        c = mix3(scale3(c, 0.86), mix3(c, accent, 0.75), fresh);
        // The shoot itself is a brown twig.
        let q = Vec2::new(p.x * spray_aspect(shape) * 0.5, p.y);
        let wood = 1.0
            - smoothstep(
                0.004,
                0.008,
                toothed_twig(shape, spray_count(shape, spray), q),
            );
        let bark = stalked(shape).map_or(SHOOT_BROWN, |on| on.bark);
        c = mix3(c, bark, wood);
    }
    // Pixels outside the outline keep the leaf colour so that filtering does not darken
    // the edge.
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: raised + mottle * 0.25 + (1.0 - edge) * 0.3 + fold * 0.2,
    }
}

/// The colour of a shoot in its first years, before its bark has formed.
pub const SHOOT_BROWN: Rgb = [0.3, 0.2, 0.13];
/// The colour of a linden's shoot of the year.
const LIME_SHOOT: Rgb = [0.36, 0.15, 0.1];
/// The colour of an alder's: green at first, then brown, reddish in the sun.
const ALDER_SHOOT: Rgb = [0.31, 0.21, 0.14];
/// A black poplar's shoot of the year: ochre, shining.
const POPLAR_SHOOT: Rgb = [0.5, 0.4, 0.2];
/// A birch's: dark red-brown, shining.
pub const BIRCH_SHOOT: Rgb = [0.21, 0.1, 0.07];
/// The bark a flake of an old willow left behind.
const WILLOW_FRESH: Rgb = [0.52, 0.32, 0.17];
/// A golden weeping willow's: yellow, shining.
pub const WILLOW_SHOOT: Rgb = [0.7, 0.55, 0.16];
/// The skin of its stem and limbs in their first years, before they turn white.
const SKIN_BIRCH: Rgb = [0.23, 0.1, 0.06];
/// The cork that breaks through the white skin of an old stem.
const BIRCH_CORK: Rgb = [0.36, 0.33, 0.3];

/// How many needles of different shades sit side by side in a single-needle texture:
/// a needle picks its own with [`needle_shade_u`].
pub const NEEDLE_SHADES: u32 = 6;

/// The `u` range of shade `shade` (wrapped) in a single-needle texture.
pub fn needle_shade_u(shade: u32) -> (f32, f32) {
    let w = 1.0 / NEEDLE_SHADES as f32;
    let c = (shade % NEEDLE_SHADES) as f32;
    (c * w, (c + 1.0) * w)
}

/// The green of the needles a shoot grew this year, and of their tips.
const YOUNG_NEEDLE: Rgb = [0.27, 0.56, 0.17];
const YOUNG_NEEDLE_TIP: Rgb = [0.38, 0.68, 0.24];

/// A single-needle texture: [`NEEDLE_SHADES`] needles side by side, from fresh
/// through silvery, pale and dark to yellowing and dead, so that no two neighbours
/// on a shoot need be the same green.
fn needle(color: Rgb, accent: Rgb, cells: f32, uv: Vec2, texel: f32) -> Texel {
    let n = NEEDLE_SHADES as f32;
    let column = (uv.x * n).floor().clamp(0.0, n - 1.0);
    let local = Vec2::new(uv.x * n - column, uv.y);
    let grey = [0.5, 0.55, 0.52];
    let (c, a) = match column as u32 {
        // Fresh: this year's needles at the end of a shoot, a brighter, more vivid
        // green than the rest, with no yellow in it.
        0 => (
            scale3(mix3(color, YOUNG_NEEDLE, 0.5), 1.1),
            mix3(accent, YOUNG_NEEDLE_TIP, 0.5),
        ),
        // Silvery: the waxy bloom of a pine's needles.
        1 => (
            mix3(mix3(color, accent, 0.55), grey, 0.3),
            mix3(accent, grey, 0.4),
        ),
        // Pale sage.
        2 => (scale3(mix3(color, accent, 0.3), 1.12), accent),
        // Dark, in shade.
        3 => (scale3(color, 0.68), scale3(accent, 0.8)),
        // Yellowing.
        4 => (
            mix3(color, [0.5, 0.46, 0.2], 0.5),
            mix3(accent, [0.62, 0.55, 0.3], 0.5),
        ),
        // Dead and brown.
        _ => (mix3(color, [0.45, 0.3, 0.15], 0.8), [0.55, 0.42, 0.25]),
    };
    let mut out = leaf(LeafShape::Needle, c, a, 1, cells, local, texel * n);
    // A needle is paler at its sheath and greener at its tip.
    out.color = mix3(
        out.color,
        scale3(a, 1.05),
        smoothstep(0.75, 1.0, uv.y) * 0.35,
    );
    out
}

/// How many strands of foil one picture of tinsel has in each of its layers.
const TINSEL_STRANDS: f32 = 56.0;
/// How far the strands of each layer lean along the string by their tips, as a share
/// of the picture's length: a brush whose bristles cross, not a comb.
const TINSEL_LEAN: [f32; 3] = [0.0, 0.2, -0.26];
/// Foil that faces the light squarely: the light's colour more than its own.
const TINSEL_GLINT: Rgb = [1.0, 0.93, 0.62];

fn tinsel(color: Rgb, uv: Vec2, texel: f32) -> Texel {
    let from_string = (uv.x * 2.0 - 1.0).abs();
    let side = if uv.x < 0.5 { 0.0 } else { 1.0 };
    let soft = texel * TINSEL_STRANDS;
    let mut out = Texel {
        color,
        alpha: 0.0,
        height: 0.5,
    };
    for (layer, lean) in TINSEL_LEAN.into_iter().enumerate() {
        let along = (uv.y + lean * from_string).rem_euclid(1.0) * TINSEL_STRANDS;
        let strand = along.floor();
        let within = along - strand - 0.5;
        // A number of the strand's own, 0 to 1, for each thing that differs between
        // them.
        let own = |what: f32| {
            let seed = strand * 12.9898 + what * 78.233 + (layer as f32 * 2.0 + side) * 37.719;
            (seed.sin() * 43758.547).rem_euclid(1.0)
        };
        // How far it reaches from the string, and how much of its place it fills.
        // Strands lie one on the other by the string and stand apart at their tips,
        // some of them short: a garland is solid in its middle and a ragged fringe at
        // its edge, from near and far.
        let reach = 1.0 - 0.55 * own(1.0).powi(2);
        let wide = mix(0.5, 0.12 + 0.14 * own(2.0), (from_string / reach).min(1.0));
        let foil = (1.0 - smoothstep(wide - soft, wide + soft, within.abs()))
            * (1.0 - smoothstep(reach - 2.0 * texel, reach + 2.0 * texel, from_string));
        if foil <= out.alpha {
            continue;
        }
        // A strand is a strip of foil that twists: it turns to the light and from it
        // along its length, and where it faces the light squarely it glints.
        let turn = (from_string * (5.0 + 9.0 * own(5.0)) + own(6.0) * std::f32::consts::TAU).sin();
        let mut c = scale3(color, 0.5 + 0.5 * own(3.0) + 0.4 * turn);
        let glint = smoothstep(0.55, 0.95, turn) * smoothstep(0.45, 0.75, own(4.0));
        c = mix3(c, TINSEL_GLINT, 0.8 * glint);
        out.color = c;
        out.alpha = foil;
    }
    let string = 1.0 - smoothstep(0.08, 0.08 + 2.0 * texel, from_string);
    if string > out.alpha {
        out.color = scale3(color, 0.7);
        out.alpha = string;
    }
    out
}

/// Where the window shows on a glass ball: how far round it and how far down it.
const GLASS_WINDOW: (f32, f32) = (0.3, 0.3);

fn glass_ball(color: Rgb, uv: Vec2) -> Texel {
    let down = uv.y;
    let band = |at: f32, wide: f32| (-((down - at) / wide).powi(2)).exp();
    // The sky above, the line where it meets the ground, the floor below.
    let sky = band(0.27, 0.17);
    let line = band(0.6, 0.08);
    let floor = band(0.82, 0.1);
    let mut c = scale3(color, 0.82 - 0.42 * line + 0.2 * floor);
    c = mix3(c, [1.0, 1.0, 1.0], 0.3 * sky);
    // The window, and its fainter twin from the other side of the room.
    for (round, strength) in [(GLASS_WINDOW.0, 0.9), (GLASS_WINDOW.0 + 0.5, 0.35)] {
        let across = ((uv.x - round + 0.5).rem_euclid(1.0) - 0.5) / 0.045;
        let along = (down - GLASS_WINDOW.1) / 0.06;
        let spot = 1.0 - smoothstep(0.6, 1.0, across.hypot(along));
        c = mix3(c, [1.0, 1.0, 1.0], strength * spot);
    }
    Texel {
        color: c,
        alpha: 1.0,
        height: 0.5,
    }
}

/// Where snow looks for needles round a place on a spray's picture, and how much each
/// look counts: the place itself and two rings round it. A heap lies where the spray
/// is dense and buries the needles there; the tips of the spray stand out of it.
const SNOW_LOOKS: [(f32, f32, f32); 13] = {
    // Half the square root of three: the rings are hexagons, the outer one turned.
    const H: f32 = 0.866;
    const NEAR: f32 = 0.05;
    const FAR: f32 = 0.1;
    [
        (0.0, 0.0, 0.16),
        (NEAR, 0.0, 0.08),
        (-NEAR, 0.0, 0.08),
        (NEAR * 0.5, NEAR * H, 0.08),
        (-NEAR * 0.5, NEAR * H, 0.08),
        (NEAR * 0.5, -NEAR * H, 0.08),
        (-NEAR * 0.5, -NEAR * H, 0.08),
        (0.0, FAR, 0.06),
        (0.0, -FAR, 0.06),
        (FAR * H, FAR * 0.5, 0.06),
        (-FAR * H, FAR * 0.5, 0.06),
        (FAR * H, -FAR * 0.5, 0.06),
        (-FAR * H, -FAR * 0.5, 0.06),
    ]
};
/// How far out of focus snow sees the needles, as a share of their picture.
const SNOW_BLUR: f32 = 0.05;
/// The share of the places round it that needles must fill for snow to lie, and how
/// much a patch of deep or shallow snow moves that.
const SNOW_FROM: (f32, f32) = (0.33, 0.22);

/// How much of the picture round `uv` the needles fill, by `needles`, their picture's
/// cover at a place. Each place of the picture, `texel` wide, turns the looks its own
/// way: looks that all lay the same way would see the rows of needles as stripes, and
/// the edge of a heap would be a comb.
fn snow_cover(needles: impl Fn(Vec2) -> f32, uv: Vec2, texel: f32) -> f32 {
    let place = (uv / texel.max(1e-5)).floor();
    let own = |what: f32| {
        ((place.x * 12.9898 + place.y * 78.233 + what * 37.719).sin() * 43758.547).rem_euclid(1.0)
    };
    let (sin, cos) = (own(1.0) * std::f32::consts::TAU).sin_cos();
    let far = 0.7 + 0.6 * own(2.0);
    SNOW_LOOKS
        .into_iter()
        .map(|(x, y, counts)| {
            let to = Vec2::new(x * cos - y * sin, x * sin + y * cos) * far;
            counts * needles((uv + to).clamp(Vec2::ZERO, Vec2::ONE))
        })
        .sum()
}

/// Snow on a spray: `cover` is how much of the spray lies under and round this place.
fn snow(color: Rgb, cover: f32, uv: Vec2) -> Texel {
    // It lies in heaps: deep in the middle of one, rounded down at its edge, gone
    // between.
    let lie = 0.7 * noise(uv * 4.0, (4, 4), 71) + 0.3 * noise(uv * 13.0, (13, 13), 72);
    let deep = cover + SNOW_FROM.1 * (lie - 0.5) - SNOW_FROM.0;
    let heap = smoothstep(0.0, 0.05, deep);
    // The edge of a heap turns from the sky and is in its own shade; a grain of ice
    // glints here and there.
    let edge = 1.0 - smoothstep(0.03, 0.22, deep);
    let grain = noise(uv * 40.0, (40, 40), 73);
    let shade = [color[0] * 0.7, color[1] * 0.79, color[2] * 0.95];
    let c = scale3(mix3(color, shade, 0.8 * edge), 0.95 + 0.07 * grain);
    Texel {
        color: c,
        alpha: heap,
        height: 0.2 + 0.8 * smoothstep(0.0, 0.4, deep),
    }
}

fn blade(base: Rgb, tip: Rgb, dry: Rgb, uv: Vec2) -> Texel {
    let t = 1.0 - uv.y;
    let is_dry = uv.x >= 0.5;
    let u = (uv.x * 2.0).fract();
    let streak = noise(Vec2::new(uv.x * 28.0, uv.y * 2.0), (28, 2), 5);
    let rib = 1.0 - smoothstep(0.0, 0.12, (u - 0.5).abs());
    let mut c = mix3(base, tip, smoothstep(0.0, 1.0, t));
    if is_dry {
        c = mix3(c, dry, smoothstep(0.0, 0.35, t));
    }
    c = scale3(c, 0.86 + 0.24 * streak + 0.12 * rib);
    Texel {
        color: c,
        alpha: 1.0,
        height: rib * 0.7 + streak * 0.3,
    }
}

fn petal(color: Rgb, inner: Rgb, pointed: f32, uv: Vec2, texel: f32) -> Texel {
    let x = uv.x * 2.0 - 1.0;
    let s = 1.0 - uv.y;
    let tip_power = mix(0.28, 1.1, pointed.clamp(0.0, 1.0));
    let raw = s.powf(0.5) * (1.0 - s).powf(tip_power);
    // Normalise so the widest point reaches the card edge.
    let peak_s = 0.5 / (0.5 + tip_power);
    let peak = peak_s.powf(0.5) * (1.0 - peak_s).powf(tip_power);
    // The foot of the petal keeps some width, so that it visibly joins the flower.
    let hw = (0.96 * raw / peak.max(1e-4)).max(0.2 * (1.0 - s));
    let d = (hw - x.abs()) * 0.5;
    let alpha = smoothstep(-texel, texel, d);
    let streak = noise(
        Vec2::new(x / hw.max(0.15) * 7.0 + 20.0, s * 2.0),
        (64, 4),
        3,
    );
    let mut c = mix3(inner, color, smoothstep(0.02, 0.45, s));
    c = scale3(c, 0.86 + 0.26 * streak);
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: streak * 0.5 + (1.0 - x.abs() / hw.max(0.05)).clamp(0.0, 1.0) * 0.5,
    }
}

fn blossom(color: Rgb, centre_color: Rgb, petals: u32, uv: Vec2, texel: f32) -> Texel {
    let p = uv - Vec2::splat(0.5);
    let r = p.length();
    let theta = p.y.atan2(p.x);
    let n = petals.clamp(3, 12) as f32;
    let lobe = (theta * n * 0.5).cos().abs();
    let radius = 0.47 * (0.3 + 0.7 * lobe.powf(0.45));
    let d = radius - r;
    let alpha = smoothstep(-texel, texel, d);
    let heart = 1.0 - smoothstep(0.07, 0.1, r);
    let fade = smoothstep(0.08, 0.34, r);
    let mut c = mix3(scale3(color, 0.78), color, fade);
    // The seam between neighbouring petals is a little darker.
    c = scale3(c, 0.82 + 0.18 * smoothstep(0.0, 0.35, lobe));
    let dots = noise(uv * 48.0, (48, 48), 9);
    c = mix3(c, scale3(centre_color, 0.75 + 0.5 * dots), heart);
    if alpha < 0.02 {
        c = color;
    }
    Texel {
        color: c,
        alpha,
        height: heart * 0.6 + lobe * 0.4,
    }
}

/// The threads of a wild rose's stamens, and the styles in its middle.
const ROSE_THREAD: Rgb = [0.93, 0.8, 0.3];
const ROSE_STYLES: Rgb = [0.62, 0.62, 0.2];

/// An open blossom of a wild rose, seen from above: broad petals, narrow at the foot and
/// notched at the end, each lying over the next. They are white near the heart and
/// `color` towards the rim, with fine darker veins. In the middle stand the styles and
/// round them some seventy-five stamens, yellow threads with anthers of `centre_color`.
fn open_rose(
    color: Rgb,
    centre_color: Rgb,
    petals: u32,
    notch: f32,
    uv: Vec2,
    texel: f32,
) -> Texel {
    let q = uv - Vec2::splat(0.5);
    let n = petals.clamp(3, 12);
    let own = |k: u32, s: u32| noise(Vec2::new(k as f32, s as f32), (64, 64), 733);
    let pale = mix3(color, [0.99, 0.98, 0.95], 0.88);
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    let around = std::f32::consts::TAU / n as f32;
    for k in 0..n {
        let angle = (k as f32 + 0.16 * (own(k, 0) - 0.5)) * around;
        let (along, across) = (Vec2::from_angle(angle), Vec2::from_angle(angle).perp());
        let (u, v) = (q.dot(along), q.dot(across));
        if u < -0.02 || v.abs() > 0.3 {
            continue;
        }
        let full = 0.94 + 0.12 * own(k, 1);
        let wide = 0.235 * (5.0 / n as f32) * full;
        let half = 0.012 + wide * (1.0 - (-(u.max(0.0) / 0.19).powf(1.25)).exp());
        // The notch lies a little to one side, and the rim waves.
        let off = (v - 0.05 * (own(k, 2) - 0.5)) / 0.055;
        let rim = 0.485 * (0.93 + 0.07 * own(k, 3))
            - 0.2 * (v / 0.235).abs().powf(2.8)
            - notch * 0.11 * (-off * off).exp()
            - 0.006 * (v * 70.0 + 9.0 * own(k, 4)).sin();
        // Its corners are round.
        let (flank, end) = (half - v.abs(), (rim - u) * 0.8);
        let near = (0.06 - (flank - end).abs()).max(0.0) / 0.06;
        let d = flank.min(end) - 0.015 * near * near;
        let alpha = smoothstep(-texel, texel, d);
        // It throws a soft shade on the petal it lies over.
        if at.alpha > 0.0 && d < 0.0 {
            at.color = scale3(at.color, 1.0 - 0.16 * smoothstep(0.03, 0.0, -d));
        }
        if alpha <= 0.0 {
            continue;
        }
        let deep = smoothstep(0.12, 0.44, u + 0.1 * (own(k, 5) - 0.5) + 0.3 * v.abs());
        let mut c = mix3(pale, color, deep);
        let fan = (v / (u + 0.16) * 85.0 + 2.0 * noise(uv * 9.0, (9, 9), 91)).sin();
        let vein = smoothstep(0.5, 1.0, fan) * smoothstep(0.1, 0.25, u) * deep;
        c = scale3(c, 1.0 - 0.045 * vein);
        // The two halves of the petal rise to its sides.
        c = scale3(
            c,
            1.0 - 0.07 * smoothstep(0.05, 0.0, (v - 0.01).abs()) * deep,
        );
        at.color = if at.alpha <= 0.0 {
            c
        } else {
            mix3(at.color, c, alpha)
        };
        at.alpha = at.alpha.max(alpha);
        at.height = 0.25 * deep;
    }
    let r = q.length();
    if r > 0.2 {
        return at;
    }
    // The heart is yellow under the stamens, and whole: the petals meet under it.
    at.alpha = at.alpha.max(smoothstep(texel, -texel, r - 0.06));
    at.color = mix3(at.color, ROSE_THREAD, 0.5 * smoothstep(0.11, 0.03, r));
    const STAMENS: u32 = 76;
    for k in 0..STAMENS {
        let angle = k as f32 * 2.399_963;
        let out = Vec2::from_angle(angle + 0.25 * (own(k, 11) - 0.5));
        let long = 0.085 + 0.085 * own(k, 12);
        let tip = out * long;
        let thread = 0.0022 - segment(q, out * 0.03, tip).0;
        let shown = smoothstep(-texel, texel, thread);
        at.color = mix3(
            at.color,
            scale3(ROSE_THREAD, 0.85 + 0.2 * own(k, 13)),
            shown,
        );
        let far = q - tip;
        let anther = 0.0105 - far.dot(out).hypot(far.perp_dot(out) * 0.7);
        let shown = smoothstep(-texel, texel, anther);
        at.color = mix3(
            at.color,
            scale3(centre_color, 0.75 + 0.5 * own(k, 14)),
            shown,
        );
        at.height = at.height.max(0.8 * shown);
    }
    let styles = smoothstep(texel, -texel, r - 0.028);
    at.color = mix3(at.color, scale3(ROSE_STYLES, 1.15 - 10.0 * r), styles);
    at.height = at.height.max(styles);
    at
}

/// The anthers of a hawthorn's blossom, pink until they open, and the stalks of its head.
const ANTHER: Rgb = [0.42, 0.15, 0.19];
const CORYMB_STALK: Rgb = [0.34, 0.45, 0.15];
/// The pink of a holly's buds, and the anthers of its open flowers.
const BUD_BLUSH: Rgb = [0.8, 0.5, 0.45];
const STAR_ANTHER: Rgb = [0.82, 0.74, 0.42];
/// The outside of an apple's petals, and its open anthers.
const PINK: Rgb = [0.88, 0.32, 0.45];
const POLLEN: Rgb = [0.86, 0.72, 0.28];

/// The shut buds of a cherry, the stalks of its flowers, the cups they sit in and the scales
/// of the bud they all came out of.
const CHERRY_BUD: Rgb = [0.86, 0.36, 0.48];
const CHERRY_PEDICEL: Rgb = [0.42, 0.44, 0.2];
const CHERRY_CUP: Rgb = [0.46, 0.2, 0.17];
const CHERRY_SCALES: Rgb = [0.3, 0.19, 0.11];
const CHERRY_ANTHER: Rgb = [0.8, 0.52, 0.16];

/// The sizes of a cherry's blossom in widths of the picture of an [`TextureSpec::Umbel`]:
/// the radius of an open flower, its stalk, and the tube of the calyx between the two. The
/// real ones measure 16, 22 and 7 mm.
const UMBEL_FLOWER: f32 = 0.122;
const UMBEL_STALK: f32 = 0.155;
const UMBEL_TUBE: f32 = 0.052;
/// How many spurs bear them, and how far from the middle each stands.
const UMBEL_SPURS: u32 = 3;
const UMBEL_APART: f32 = 0.18;
/// The most flowers in the picture.
const UMBEL_MOST: u32 = 60;

/// What one part of an umbel shows at a texel: how near it is, its colour and cover, and
/// the shade it throws on what lies behind it.
#[derive(Clone, Copy)]
struct Seen {
    near: f32,
    color: Rgb,
    cover: f32,
    shade: f32,
}

/// The blossom of three spurs, see [`TextureSpec::Umbel`]. The flowers stand in space: a texel
/// looks through all of them and shows the nearest, so that they hide each other, turn
/// their backs or their sides, and lie in the shade of those before them, as a cluster in
/// the hand does.
fn umbel(
    color: Rgb,
    centre_color: Rgb,
    (petals, count): (u32, u32),
    (notch, blush): (f32, f32),
    uv: Vec2,
    texel: f32,
) -> Texel {
    let q = Vec2::new(uv.x - 0.5, 0.5 - uv.y);
    let n = count.clamp(3, UMBEL_MOST);
    let soft = texel * 0.7;
    let mut seen = [Seen {
        near: 0.0,
        color,
        cover: 0.0,
        shade: 0.0,
    }; UMBEL_MOST as usize * 4 + UMBEL_SPURS as usize];
    let mut many = 0;
    let mut show = |near: f32, color: Rgb, cover: f32, shade: f32| {
        if (cover > 0.0 || shade > 0.0) && many < seen.len() {
            seen[many] = Seen {
                near,
                color,
                cover,
                shade,
            };
            many += 1;
        }
    };
    // A stretch of stalk, round, from one place to another.
    let rod = |a: Vec3, b: Vec3, thick: (f32, f32)| {
        let (d, t) = segment(q, a.truncate(), b.truncate());
        let half = mix(thick.0, thick.1, t);
        let round = (1.0 - (d / half).min(1.0).powi(2)).sqrt();
        (
            mix(a.z, b.z, t) + half * round,
            smoothstep(-soft, soft, half - d),
            round,
        )
    };
    let spur = |k: u32| {
        let turn = k as f32 * std::f32::consts::TAU / UMBEL_SPURS as f32 + 0.5;
        Vec2::from_angle(turn) * UMBEL_APART + Vec2::Y * 0.02
    };
    for k in 0..UMBEL_SPURS {
        let inside = 0.02 - q.distance(spur(k));
        show(0.0, CHERRY_SCALES, smoothstep(-soft, soft, inside), 0.0);
    }
    for k in 0..n {
        // They look to all sides but straight away from the eye, a golden angle apart.
        let (spray, i) = (k % UMBEL_SPURS, k / UMBEL_SPURS);
        let share = (i as f32 + 0.3 + 0.3 * spray as f32) * UMBEL_SPURS as f32 / n as f32;
        let z = 1.0 - 1.4 * share.min(1.0).powf(1.25);
        let turn = i as f32 * 2.399_963 + spray as f32 * 2.3 + 0.6;
        let flat = (1.0 - z * z).sqrt();
        let bud = spur(spray);
        // Those of one spur lean away from the next.
        let dir = Vec3::new(turn.cos() * flat, turn.sin() * flat, z) + bud.extend(0.0) * 2.5;
        let dir = dir.normalize();
        // No part of a flower lies farther from its stalk than this.
        if segment(q, bud, bud + dir.truncate() * (UMBEL_STALK + UMBEL_TUBE)).0 > UMBEL_FLOWER * 1.5
        {
            continue;
        }
        let own = |s: u32| noise(Vec2::new(k as f32, 5.0), (64, 64), 1711 + s);
        let foot = bud.extend(0.0);
        let shut = k % 9 == 4;
        let long = UMBEL_STALK * (0.72 + 0.46 * own(0)) * if shut { 0.95 } else { 1.0 };
        let end = foot + dir * long;
        let stray = Vec3::new(own(1), own(2), own(3)) - Vec3::splat(0.5);
        let axis = (dir + stray * 0.9).normalize_or(dir);
        let hub = end + axis * UMBEL_TUBE;
        if q.distance(hub.truncate()) > UMBEL_FLOWER * 1.35
            && segment(q, foot.truncate(), hub.truncate()).0 > 0.04
        {
            continue;
        }
        let (near, cover, round) = rod(foot, end, (0.0045, 0.0055));
        let green = mix3(CHERRY_PEDICEL, CHERRY_CUP, 0.5 * own(4));
        show(near, scale3(green, 0.6 + 0.4 * round), cover, 0.0);
        let (near, cover, round) = rod(end, hub - axis * 0.017, (0.0105, 0.015));
        show(near, scale3(CHERRY_CUP, 0.6 + 0.5 * round), cover, 0.0);
        if shut {
            // A bud: an egg of deep pink, its petals wrapped over each other.
            let (near, cover, round) = rod(hub + axis * 0.008, hub + axis * 0.033, (0.026, 0.021));
            let wrap = ((q - hub.truncate()).perp_dot(axis.truncate()) * 140.0).sin();
            let c = mix3(CHERRY_BUD, color, 0.15 + 0.5 * own(5) + 0.1 * wrap);
            show(near, scale3(c, 0.62 + 0.38 * round), cover, 0.0);
            continue;
        }
        // The open flower is a cup, `deep` radii high at its rim. Where the line of sight
        // meets it is the root of a square.
        let size = UMBEL_FLOWER * (0.9 + 0.18 * own(6));
        let deep = 0.22 + 0.4 * own(7).powi(2);
        let side = perpendicular(axis);
        let other = axis.cross(side);
        let rel = q - hub.truncate();
        let bend = deep / size;
        let (a, b) = (rel.dot(axis.truncate()), axis.z);
        let two = bend * (1.0 - b * b);
        let one = -(b + 2.0 * a * b * bend);
        let none = bend * (rel.length_squared() - a * a) - a;
        let under = one * one - 4.0 * two * none;
        if under < 0.0 {
            continue;
        }
        let meets = if two < 1e-3 {
            [-none / if one.abs() < 1e-4 { 1e-4 } else { one }, f32::NAN]
        } else {
            [
                (-one + under.sqrt()) / (2.0 * two),
                (-one - under.sqrt()) / (2.0 * two),
            ]
        };
        for away in meets.into_iter().filter(|s| s.is_finite()) {
            let at = rel.extend(away);
            let up = at.dot(axis);
            let v = at - axis * up;
            let far = v.length() / size;
            if far > 1.4 {
                continue;
            }
            let out = v.normalize_or(side);
            // The face of the cup, and whether the eye sees its inside.
            let normal = (axis - out * 2.0 * deep * far).normalize();
            let inside = normal.z > 0.0;
            let edge = soft / size / normal.z.abs().max(0.3);
            let step = std::f32::consts::TAU / petals.clamp(3, 12) as f32;
            let theta = v.dot(other).atan2(v.dot(side)) + own(8) * 6.0;
            let which = (theta / step).round();
            let turn = theta - which * step;
            let leaf = |s: u32| {
                let i = which.rem_euclid(petals.max(1) as f32);
                noise(Vec2::new(k as f32, i), (64, 16), 1741 + s)
            };
            // A petal has a narrow foot, is widest past its middle and cut in at its end.
            let reach = 0.93 + 0.1 * leaf(0);
            let (along, across) = (far * turn.cos() / reach, far * turn.sin());
            let on = ((along - 0.07) / 0.93).clamp(0.0, 1.0);
            let half = (0.97 + 0.14 * leaf(1)) * on.powf(1.08) * (1.0 - on).powf(0.48);
            let cut = 0.13 * notch.clamp(0.0, 1.0) * (1.0 - across.abs() / 0.08).max(0.0);
            let petal = (half - across.abs()).min(1.0 - cut - along);
            let mut d = petal.max(0.1 - far);
            let vein = 0.5 + 0.5 * (across / half.max(0.05) * 9.0).cos();
            // Pinker towards the rim and in a flower that opened first.
            let rosy = blush * (0.1 + 0.7 * own(9).powi(2)) * smoothstep(0.35, 1.0, far);
            let mut c = mix3(color, CHERRY_BUD, 0.5 * rosy);
            // Each petal is a shallow trough of its own.
            let trough = 1.0 - 0.13 * smoothstep(0.35, 1.0, across.abs() / half.max(0.05));
            c = scale3(c, trough * (0.965 + 0.035 * vein));
            if inside {
                // The sepals show between the feet of the petals.
                let gap = theta - ((theta / step - 0.5).round() + 0.5) * step;
                let sepal = 0.1 * (1.0 - far / 0.36) - (far * gap.sin()).abs();
                if petal < sepal {
                    c = mix3(c, CHERRY_PEDICEL, 0.8);
                    d = d.max(sepal);
                }
                c = mix3(centre_color, c, smoothstep(0.0, 0.26, far).powf(0.4));
                // Some thirty stamens, less than half as long as the petals.
                for (ring, long) in [(0.0, 0.42), (0.5, 0.27)] {
                    let rays = 15.0;
                    let ray = theta / std::f32::consts::TAU * rays + ring;
                    let which = ray.round();
                    let stray = noise(
                        Vec2::new(which.rem_euclid(rays), k as f32 + ring * 40.0),
                        (32, 64),
                        631,
                    );
                    let to = long + 0.2 * (stray - 0.5);
                    let off = (ray - which) / rays * std::f32::consts::TAU * far;
                    let thread = (0.009 - off.abs()).min(to - far);
                    let anther = 0.034 - off.hypot(far - to);
                    let pale = mix3(centre_color, color, smoothstep(0.05, 0.6, far));
                    c = mix3(c, pale, 0.6 * smoothstep(-edge, edge, thread));
                    c = mix3(c, CHERRY_ANTHER, 0.9 * smoothstep(-edge, edge, anther));
                    d = d.max(thread).max(anther);
                }
            } else {
                // From behind: the petals are pinker, and the sepals lie on them as a star.
                c = mix3(c, CHERRY_BUD, 0.12);
                let gap = theta - ((theta / step - 0.5).round() + 0.5) * step;
                let sepal = 0.13 * (1.0 - far / 0.42) - (far * gap.sin()).abs();
                c = mix3(
                    c,
                    CHERRY_CUP,
                    smoothstep(-edge, edge, sepal.max(0.13 - far)),
                );
                d = d.max(sepal);
            }
            // Petals let light through: a face that turns away dims a little.
            c = scale3(c, 0.8 + 0.2 * normal.z.abs());
            let cover = smoothstep(-edge, edge, d);
            // None right at the rim of the cup, where the sight line only grazes it.
            let shade = 0.26 * smoothstep(-0.2, 0.05, d) * smoothstep(0.0, 0.25, normal.z.abs());
            show(hub.z + away, c, cover, shade);
        }
    }
    let seen = &mut seen[..many];
    seen.sort_unstable_by(|a, b| a.near.total_cmp(&b.near));
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    for part in seen {
        // What lies deep in the cluster gets less light.
        let lit = mix(0.8, 1.0, smoothstep(-0.14, 0.18, part.near));
        at.color = scale3(at.color, 1.0 - part.shade);
        let c = scale3(part.color, lit);
        if part.cover > 0.0 {
            at.color = if at.alpha <= 0.0 {
                c
            } else {
                mix3(at.color, c, part.cover)
            };
            let high = 0.5 + 1.4 * part.near;
            at.height = mix(at.height, high.clamp(0.05, 1.0), part.cover);
            at.alpha = at.alpha.max(part.cover);
        }
    }
    if at.alpha <= 0.0 {
        at.color = color;
    }
    at
}

/// The most blossoms in a picture of a flower head.
const FLORETS_MOST: u32 = 120;

/// A flower head of `florets` blossoms and some buds, seen from above: the outer ones
/// lie lowest, lean outwards and show their stalks between them. Each has round petals
/// that just touch, a heart of `centre_color` and a ring of dark anthers on pale
/// threads. `notch` and `blush` are those of [`TextureSpec::Blossom`].
fn corymb(
    color: Rgb,
    centre_color: Rgb,
    petals: u32,
    florets: u32,
    (notch, blush): (f32, f32),
    uv: Vec2,
    texel: f32,
) -> Texel {
    let blush = blush.clamp(0.0, 1.0);
    let rosy = blush > 0.0;
    let notch = notch.clamp(0.0, 1.0);
    let starry = notch > 0.0 && !rosy;
    let q = uv - Vec2::splat(0.5);
    let n = florets.clamp(2, FLORETS_MOST);
    let round = petals.clamp(3, 12) as f32;
    // The blossoms cover most of the head: each overlaps its neighbours a little.
    let size = (0.55 / (n as f32).sqrt()).min(0.2);
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    // What nothing covers keeps the petals' colour, so that filtering does not fringe
    // them.
    let lay = |at: &mut Texel, c: Rgb, a: f32, h: f32| {
        if a <= 0.0 {
            return;
        }
        at.color = if at.alpha <= 0.0 {
            c
        } else {
            mix3(at.color, c, a)
        };
        at.height = mix(at.height, h, a);
        at.alpha = at.alpha.max(a);
    };
    let place = |k: u32| {
        // From the rim inwards, so that the inner ones lie on top.
        let t = ((n - 1 - k) as f32 + 0.5) / n as f32;
        let a = k as f32 * 2.399_963 + 0.7;
        let out = Vec2::new(a.cos(), a.sin());
        (out, out * t.sqrt() * (0.49 - size), t)
    };
    for k in 0..n {
        let (_, pos, _) = place(k);
        let d = segment(q, Vec2::ZERO, pos).0;
        lay(
            &mut at,
            CORYMB_STALK,
            smoothstep(0.006 + texel, 0.006, d),
            0.1,
        );
    }
    for k in 0..n {
        let (out, pos, t) = place(k);
        let own = |s: u32| noise(Vec2::new(k as f32, 3.0), (64, 64), 611 + s);
        let rel = q - pos;
        // A blossom at the rim leans outwards and looks narrower that way.
        let lean = 1.0 + 0.35 * t;
        let r = Vec2::new(rel.dot(out) * lean, rel.perp_dot(out)) / size;
        let far = r.length();
        if far > 1.3 {
            continue;
        }
        let soft = texel / size;
        // Every sixth: a golden angle six times over is a third of a turn, nearly.
        if rosy && (k % 6 == 0 || k % 6 == 2) {
            // A bud, half open or shut: petals wrapped over each other, pink outside.
            let d = 0.5 + 0.1 * own(0) - far;
            let wrap = (r.x * 5.0 + 3.0 * r.y * r.y + 6.0 * own(1)).sin().abs();
            let deep = blush * (0.95 - 0.5 * own(2)) * (0.55 + 0.45 * wrap);
            let c = scale3(mix3(color, PINK, deep), 0.78 + 0.22 * wrap);
            let c = scale3(c, 1.0 - 0.9 * (far * far).min(0.4));
            lay(&mut at, c, smoothstep(-soft, soft, d), 0.7 - far * 0.6);
            continue;
        }
        if !rosy && (k % 6 == 0 || (starry && k % 6 == 2)) {
            // A bud: a white ball in a green cup.
            let d = 0.42 + 0.08 * own(0) - far;
            let white = if starry {
                mix3(color, BUD_BLUSH, 0.25 + 0.5 * own(2))
            } else {
                color
            };
            let lit = scale3(white, 0.8 + 0.2 * (1.0 - far * far * 4.0).max(0.0));
            let cup = mix3(lit, CORYMB_STALK, smoothstep(0.3, 0.44, far) * 0.7);
            lay(&mut at, cup, smoothstep(-soft, soft, d), 0.7 - far * 0.6);
            continue;
        }
        // It throws a soft shade on what lies below it.
        if at.alpha > 0.0 {
            at.color = scale3(at.color, 1.0 - 0.3 * smoothstep(1.25, 0.95, far));
        }
        let theta = r.y.atan2(r.x) + own(1) * 6.0;
        let step = std::f32::consts::TAU / round;
        let turn = (theta / step - (theta / step).round()) * step;
        if rosy {
            // Petals with a narrow foot, widest past their middle, rounded at the end.
            let (along, across) = (far * turn.cos(), far * turn.sin());
            let on = ((along - 0.08) / 0.92).clamp(0.0, 1.0);
            let half = 0.8 * on.powf(0.7) * (1.0 - on).powf(0.42);
            let petal = half - across.abs();
            let edge = smoothstep(0.16, 0.0, petal) * 0.35 + smoothstep(0.45, 1.0, far) * 0.5;
            let tint = blush * edge * (0.35 + 0.65 * own(2));
            let vein = 0.5 + 0.5 * (across / half.max(0.05) * 14.0).cos();
            let mut c = mix3(color, PINK, tint);
            c = scale3(c, 0.84 + 0.12 * smoothstep(0.1, 0.5, far) + 0.04 * vein);
            c = mix3(centre_color, c, smoothstep(0.08, 0.2, far));
            // Some twenty stamens in a loose tuft round the heart.
            let ray = theta / std::f32::consts::TAU * 15.0;
            let which = ray.round();
            let stray = noise(Vec2::new(which.rem_euclid(15.0), k as f32), (16, 64), 631);
            let to = 0.17 + 0.17 * stray;
            let side = (ray - which) / 15.0 * std::f32::consts::TAU * far;
            let thread = (0.014 - side.abs()).min(to - far);
            let anther = 0.042 - side.hypot(far - to);
            let shown = smoothstep(-soft, soft, thread);
            c = mix3(c, scale3(color, 0.97), shown * smoothstep(0.06, 0.12, far));
            let dot = smoothstep(-soft, soft, anther);
            c = mix3(c, POLLEN, dot);
            let d = petal.max(thread).max(anther).max(0.11 - far);
            let h = 0.5 + 0.25 * (1.0 - t) + 0.15 * dot - 0.12 * smoothstep(0.5, 0.0, far);
            lay(&mut at, c, smoothstep(-soft, soft, d), h);
            continue;
        }
        if starry {
            // Narrow petals that part nearly to the heart, and a stamen in each gap.
            let middle = (turn * round * 0.5).cos().max(0.0);
            let reach = 1.0 - 0.75 * notch * (1.0 - middle.powf(0.8));
            let gap = (step * 0.5 - turn.abs()) * far;
            let thread = (0.045 - gap).min(0.68 - far);
            let anther = 0.1 - gap.hypot(far - 0.68);
            let mut c = scale3(color, 0.8 + 0.2 * smoothstep(0.15, 0.75, far));
            c = scale3(c, 0.9 + 0.1 * smoothstep(0.0, 0.12, turn.abs() * far));
            c = mix3(centre_color, c, smoothstep(0.17, 0.25, far));
            let petal = reach - far;
            if petal < thread.max(anther) {
                c = if anther > 0.0 { STAR_ANTHER } else { color };
            }
            let d = petal.max(thread).max(anther);
            lay(
                &mut at,
                c,
                smoothstep(-soft, soft, d),
                0.55 + 0.25 * (1.0 - t),
            );
            continue;
        }
        // Each petal is round: between two of them the light shows a quarter of the way
        // in from the rim.
        let reach = 0.76 + 0.24 * (turn * round * 0.5).cos().max(0.0).powf(0.6);
        let d = reach - far;
        let seam = smoothstep(0.0, 0.3, (turn * round * 0.5).cos().abs());
        let deep = smoothstep(0.1, 0.6, far);
        let mut c = scale3(color, (0.86 + 0.14 * deep) * (0.88 + 0.12 * seam));
        c = mix3(centre_color, c, smoothstep(0.1, 0.3, far));
        // Threads and anthers, sixteen of them, each of its own length and a little
        // out of line.
        let ray = theta / std::f32::consts::TAU * 16.0;
        let which = ray.round();
        let stray = |s: u32| {
            let at = Vec2::new(which.rem_euclid(16.0), k as f32);
            noise(at, (16, 64), 631 + s)
        };
        let to = 0.3 + 0.32 * stray(0);
        let side = (ray - which - 0.5 * (stray(1) - 0.5)) / 16.0 * std::f32::consts::TAU * far;
        let thread = smoothstep(0.035, 0.012, side.abs()) * smoothstep(to, to - 0.05, far);
        c = mix3(
            c,
            [0.95, 0.95, 0.82],
            0.5 * thread * smoothstep(0.15, 0.25, far),
        );
        let anther = smoothstep(0.068, 0.034, side.hypot(far - to));
        c = mix3(c, ANTHER, 0.9 * anther);
        let h = 0.55 + 0.25 * (1.0 - t) + 0.12 * anther - 0.1 * (1.0 - deep);
        lay(&mut at, c, smoothstep(-soft, soft, d), h);
    }
    at
}

fn fruit(color: Rgb, blush: Rgb, uv: Vec2) -> Texel {
    let mottle = fbm(uv, (4, 4), 3, 23);
    let speck = smoothstep(0.78, 0.9, noise(uv * 40.0, (40, 40), 41));
    // `v` runs from the stalk end (0) to the far end (1).
    let ripen = smoothstep(0.25, 0.95, uv.y * 0.6 + mottle * 0.6);
    let mut c = mix3(blush, color, ripen);
    c = scale3(c, 0.88 + 0.24 * mottle);
    c = mix3(c, [c[0] + 0.25, c[1] + 0.22, c[2] + 0.15], speck * 0.45);
    Texel {
        color: c,
        alpha: 1.0,
        height: mottle * 0.3 + speck * 0.2,
    }
}

/// The share of the picture of a [`TextureSpec::Pome`], from its top, that the stalk wears.
pub(crate) const POME_STALK: f32 = 0.05;
/// A stalk, the rust in the hollow it stands in, and the withered eye.
const POME_WOOD: Rgb = [0.36, 0.27, 0.16];
const POME_RUSSET: Rgb = [0.5, 0.4, 0.18];
const POME_EYE: Rgb = [0.17, 0.13, 0.08];

/// The skin of an apple, see [`TextureSpec::Pome`].
fn pome(color: Rgb, blush: Rgb, uv: Vec2) -> Texel {
    if uv.y < POME_STALK {
        return Texel {
            color: scale3(POME_WOOD, 0.85 + 0.3 * noise(uv * 64.0, (64, 64), 1301)),
            alpha: 1.0,
            height: 0.5,
        };
    }
    let down = (uv.y - POME_STALK) / (1.0 - POME_STALK);
    let mottle = fbm(uv, (4, 3), 3, 1303);
    // The sun reddens the shoulder of one side. The red breaks up into streaks that run
    // from the stalk to the eye where it ends.
    let sunny = 0.5 - 0.5 * (uv.x * std::f32::consts::TAU).cos();
    let streak = noise(uv * Vec2::new(56.0, 3.0), (56, 3), 1307);
    let fine = noise(uv * Vec2::new(120.0, 5.0), (120, 5), 1319);
    let red = 0.95 * sunny + 0.3 * (0.55 - down) + 0.5 * (mottle - 0.5) + 0.3 * (streak - 0.5);
    let red = smoothstep(0.42, 0.95, red);
    let mut c = scale3(blush, 0.9 + 0.2 * mottle);
    let flush = scale3(color, 0.88 + 0.22 * streak + 0.16 * fine);
    c = mix3(c, flush, red * (0.88 + 0.12 * fine));
    // Pale pores, closer together towards the eye.
    let at = Vec2::new(uv.x, down);
    let pores = dots(at * Vec2::new(2.0, 1.0), 12, 1321);
    c = mix3(
        c,
        mix3(c, [0.9, 0.82, 0.55], 0.6),
        0.55 * smoothstep(0.35, 0.8, pores),
    );
    let russet = smoothstep(0.17, 0.05, down + 0.08 * (streak - 0.5));
    c = mix3(c, POME_RUSSET, 0.75 * russet);
    let eye = smoothstep(0.945, 0.975, down + 0.02 * (streak - 0.5));
    c = mix3(c, POME_EYE, eye);
    Texel {
        color: c,
        alpha: 1.0,
        height: 0.5 + 0.12 * mottle - 0.35 * eye,
    }
}

/// Width of the card of a spindle's leaf next to its length.
const SPINDLE_ASPECT: f32 = 0.46;
/// Half the width of its blade, in lengths of the blade.
pub(crate) const SPINDLE_WIDE: f32 = 0.208;
/// Side veins to a blade length along the midrib, and how steeply they leave it.
const SPINDLE_VEINS: f32 = 10.0;
const SPINDLE_SLANT: f32 = 0.6;
/// The teeth along one edge.
const SPINDLE_TEETH: f32 = 34.0;
/// The midrib from above, and the stalk.
const SPINDLE_VEIN: Rgb = [0.46, 0.56, 0.24];
/// The skin of a twig and of an older stem, and the cork on both.
const SPINDLE_GREEN: Rgb = [0.31, 0.4, 0.17];
const SPINDLE_SKIN: Rgb = [0.31, 0.37, 0.22];
const SPINDLE_CORK: Rgb = [0.5, 0.39, 0.28];
/// See [`LeafShape::outline`].
const SPINDLE_OUTLINE: [(f32, f32); 13] = [
    (0.0, 0.07),
    (0.08, 0.33),
    (0.17, 0.6),
    (0.27, 0.82),
    (0.38, 0.94),
    (0.5, 0.97),
    (0.6, 0.92),
    (0.7, 0.79),
    (0.78, 0.63),
    (0.85, 0.46),
    (0.91, 0.3),
    (0.96, 0.18),
    (1.0, 0.03),
];

/// A spindle's blade at `q`, across and along from its foot, in lengths of the blade.
fn spindle_blade(q: Vec2) -> LeafletAt {
    let (x, t) = (q.x.abs(), q.y.clamp(0.0, 1.0));
    // Both ends run to a point, the one at the tip drawn out further.
    let full = (t / 0.95).min(1.0);
    let half = SPINDLE_WIDE
        * (std::f32::consts::PI * full.powf(0.96))
            .sin()
            .max(0.0)
            .powf(mix(0.9, 0.82, smoothstep(0.4, 0.8, t)));
    let half = half.max(0.42 * (1.0 - t) * smoothstep(0.8, 0.94, t));
    // Small blunt teeth that lean towards the tip. The lowest part of the edge has none.
    let f = (t * SPINDLE_TEETH + 0.5 * f32::from(q.x > 0.0)).fract();
    let tooth = if f < 0.7 { f / 0.7 } else { (1.0 - f) / 0.3 };
    let cut = 0.009 * (tooth.powf(0.7) - 0.6);
    let half = half + cut * smoothstep(0.08, 0.2, t) * smoothstep(1.0, 0.93, t);
    // The blade goes on into its stalk.
    let half = half.max(0.011 * smoothstep(0.2, 0.1, t));
    let d = (half - x).min(q.y + 0.004).min(1.0 - q.y);
    // A side vein leaves at a wide angle, bends towards the tip and fades into the next one
    // before the edge.
    let rung = (t - SPINDLE_SLANT * x * (1.0 + 2.6 * x)) * SPINDLE_VEINS + 0.35 * q.x.signum();
    let off = (rung - rung.round()).abs() / SPINDLE_VEINS;
    let lost = smoothstep(0.05, 0.015, d);
    LeafletAt {
        d,
        side: if rung > 0.4 && rung < 8.9 {
            off + 0.03 * lost
        } else {
            f32::MAX
        },
        main: x,
        between: rung - rung.floor(),
    }
}

/// A spindle's leaf at `q`, in card lengths from the foot of its card.
fn spindle_single(q: Vec2) -> LaidAt {
    let mut laid = LaidAt::NOTHING;
    let at = spindle_blade(q);
    if !laid.cover(at.d) {
        return laid;
    }
    let arch = (std::f32::consts::PI * at.between).sin();
    let flank = (std::f32::consts::TAU * at.between).sin();
    let (wall, own) = membrane(q, 30.0);
    let rim = smoothstep(0.0, 0.05, at.d) * smoothstep(0.0, 0.04, at.main);
    laid.vein = (at.side * 1.6 + 0.002).min(wall * 3.5 + 0.012);
    laid.within = Vec2::new(q.x, q.y.clamp(0.0, 1.0));
    laid.up = 0.3;
    laid.lit = 0.96 + 0.07 * own + 0.018 * flank * rim;
    // The blade is a little leathery: what stands towards the light shines.
    laid.gloss = 0.03 * smoothstep(0.1, 0.9, flank) * rim;
    laid.bulge = arch * rim * 0.3 + 0.25 * smoothstep(0.0, 0.006, wall);
    laid
}

/// The underside of a spindle's leaf at `uv` of its card, as [`currant_below`]: matt, with a
/// strong midrib, thin side veins and a faint net.
fn spindle_below(uv: Vec2) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * SPINDLE_ASPECT, 1.0 - uv.y);
    let at = spindle_blade(q);
    let width = mix(0.016, 0.003, q.y.clamp(0.0, 1.0));
    let main = 1.0 - smoothstep(width * 0.5, width, at.main);
    let side = 0.6 * (1.0 - smoothstep(0.0025, 0.008, at.side));
    let (wall, _) = membrane(q, 30.0);
    let net = 1.0 - smoothstep(0.0008, 0.0026, wall);
    let grain = noise(q * 0.8, (256, 256), 89) - 0.5;
    let raised = main.max(side) * smoothstep(-0.01, 0.0, at.d);
    0.5 + 0.5 * raised - (0.2 * net - 0.08 * grain) * (1.0 - raised)
}

/// Width of the card of an oak's leaf next to its length.
pub(crate) const LOBED_ASPECT: f32 = 0.74;
/// The midrib and the stalk of an oak's leaf from above.
const LOBED_VEIN: Rgb = [0.56, 0.62, 0.26];
/// See [`LeafShape::outline`].
const LOBED_OUTLINE: [(f32, f32); 11] = [
    (0.0, 0.14),
    (0.08, 0.16),
    (0.18, 0.32),
    (0.27, 0.5),
    (0.4, 0.74),
    (0.55, 0.92),
    (0.66, 0.92),
    (0.78, 0.78),
    (0.88, 0.58),
    (0.95, 0.4),
    (1.0, 0.1),
];
/// The right edge of an oak's leaf, up from the foot of its stalk, in lengths of the card:
/// a small ear, then the lobes, which grow to the third and shrink again. A round curve
/// runs through the points.
const LOBED_RIM: [(f32, f32); 35] = [
    (0.007, -0.01),
    (0.008, 0.035),
    (0.03, 0.034),
    (0.044, 0.055),
    (0.036, 0.082),
    (0.03, 0.115),
    (0.052, 0.158),
    (0.104, 0.198),
    (0.138, 0.232),
    (0.144, 0.27),
    (0.118, 0.292),
    (0.098, 0.315),
    (0.126, 0.35),
    (0.192, 0.382),
    (0.238, 0.422),
    (0.244, 0.468),
    (0.205, 0.492),
    (0.166, 0.503),
    (0.176, 0.532),
    (0.245, 0.565),
    (0.3, 0.605),
    (0.31, 0.655),
    (0.264, 0.686),
    (0.206, 0.69),
    (0.2, 0.714),
    (0.246, 0.752),
    (0.268, 0.802),
    (0.242, 0.842),
    (0.19, 0.844),
    (0.166, 0.864),
    (0.182, 0.902),
    (0.158, 0.94),
    (0.112, 0.944),
    (0.068, 0.976),
    (0.0, 0.99),
];
/// The veins on the right half: one to the end of each lobe, bent towards the tip, and two
/// fainter ones that end in a bay.
const LOBED_VEINS: [&[(f32, f32)]; 7] = [
    &[(0.0, 0.155), (0.055, 0.2), (0.13, 0.252)],
    &[(0.0, 0.255), (0.1, 0.35), (0.23, 0.447)],
    &[(0.0, 0.395), (0.15, 0.54), (0.29, 0.637)],
    &[(0.0, 0.555), (0.13, 0.69), (0.253, 0.8)],
    &[(0.0, 0.7), (0.085, 0.81), (0.166, 0.91)],
    &[(0.0, 0.325), (0.08, 0.412), (0.15, 0.49)],
    &[(0.0, 0.475), (0.1, 0.59), (0.19, 0.69)],
];

/// An oak's leaf at a point of its card.
struct LobedAt {
    /// How far inside the edge it is, and how far from a side vein, faint ones further.
    d: f32,
    side: f32,
    /// Where it lies: across from the midrib and along it.
    at: Vec2,
}

/// The curve through [`LOBED_RIM`], in short straight pieces.
fn lobed_rim() -> &'static [Vec2] {
    static RIM: std::sync::OnceLock<Vec<Vec2>> = std::sync::OnceLock::new();
    RIM.get_or_init(|| rounded(&LOBED_RIM, &[]))
}

/// The curve through the points of one half of a leaf's edge, in short straight pieces. It
/// has a corner at the points numbered in `sharp` and is round at the others.
fn rounded(rim: &[(f32, f32)], sharp: &[usize]) -> Vec<Vec2> {
    const PIECES: usize = 3;
    let last = rim.len() - 1;
    // Past the tip the curve goes on into the other half.
    let at = |k: usize| match k.checked_sub(last) {
        Some(over) => Vec2::from(rim[last - over]) * Vec2::new(-1.0, 1.0),
        None => Vec2::from(rim[k]),
    };
    let mut curve = Vec::with_capacity(rim.len() * PIECES);
    for k in 0..last {
        let (mut a, b, c, mut d) = (at(k.saturating_sub(1)), at(k), at(k + 1), at(k + 2));
        if sharp.contains(&k) {
            a = b;
        }
        if sharp.contains(&(k + 1)) {
            d = c;
        }
        for piece in 0..PIECES {
            let t = piece as f32 / PIECES as f32;
            // Catmull and Rom's cubic from `b` to `c`.
            curve.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t),
            );
        }
    }
    curve.push(at(last));
    curve
}

/// An oak's leaf at `q`, in card lengths from the foot of its card.
fn lobed_blade(q: Vec2) -> LobedAt {
    const MARGIN: f32 = 0.06;
    // The two halves differ: the lobes of the left stand between those of the right, and
    // are a little shorter. The midrib winds with them.
    let wind = 0.008 * (q.y * 9.5).sin() * smoothstep(0.0, 0.3, q.y);
    let x = q.x - wind;
    let y = if x < 0.0 {
        q.y + 0.042 * (std::f32::consts::PI * q.y.clamp(0.0, 1.0)).sin()
    } else {
        q.y
    };
    let q = Vec2::new(if x < 0.0 { -x * 1.05 } else { x }, y);
    let at = Vec2::new(x, y);
    let mut off = 2.0 * MARGIN;
    let near = |a: Vec2, b: Vec2, than: f32| {
        a.x.min(b.x) - q.x < than
            && q.x - a.x.max(b.x) < than
            && a.y.min(b.y) - q.y < than
            && q.y - a.y.max(b.y) < than
    };
    // Inside if the edge crosses the line away from the midrib an odd number of times.
    let mut inside = false;
    for pair in lobed_rim().windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if near(a, b, off) {
            off = off.min(segment(q, a, b).0);
        }
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    if !inside {
        return LobedAt {
            d: -off,
            side: f32::MAX,
            at,
        };
    }
    let mut side = f32::MAX;
    for (k, line) in LOBED_VEINS.iter().enumerate() {
        let faint = if k < 5 { 0.0 } else { 0.0045 };
        for pair in line.windows(2) {
            let (a, b) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
            if near(a, b, side) {
                side = side.min(segment(q, a, b).0 + faint);
            }
        }
    }
    LobedAt { d: off, side, at }
}

/// An oak's leaf at `q`, in card lengths from the foot of its card.
fn lobed_single(q: Vec2) -> LaidAt {
    let mut laid = LaidAt::NOTHING;
    let on = lobed_blade(q);
    if !laid.cover(on.d) {
        return laid;
    }
    let (wall, own) = membrane(q, 34.0);
    let rim = smoothstep(0.0, 0.04, on.d);
    let far = smoothstep(0.0, 0.05, on.side.min(on.at.x.abs()));
    laid.vein = (on.side * 1.5 + 0.002).min(wall * 3.5 + 0.0125);
    laid.within = Vec2::new(on.at.x, on.at.y.clamp(0.0, 1.0));
    laid.up = 0.3;
    // The blade bulges between its veins, so one flank of each bulge is lit.
    laid.lit = 0.95 + 0.08 * own + 0.05 * far * rim;
    laid.gloss = 0.035 * far * rim;
    laid.bulge = 0.75 * far * rim + 0.2 * smoothstep(0.0, 0.006, wall);
    laid
}

/// The underside of an oak's leaf at `uv` of its card, as [`currant_below`]: matt, with a
/// strong pale midrib, a raised vein to each lobe and a faint net.
fn lobed_below(uv: Vec2) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * LOBED_ASPECT, 1.0 - uv.y);
    let on = lobed_blade(q);
    let width = mix(0.017, 0.004, q.y.clamp(0.0, 1.0));
    let main = 1.0 - smoothstep(width * 0.5, width, on.at.x.abs());
    let side = 0.75 * (1.0 - smoothstep(0.0025, 0.0085, on.side));
    let (wall, _) = membrane(q, 34.0);
    let net = 1.0 - smoothstep(0.0008, 0.0026, wall);
    let grain = noise(q * 0.8, (256, 256), 89) - 0.5;
    let raised = main.max(side) * smoothstep(-0.01, 0.0, on.d);
    0.5 + 0.5 * raised - (0.18 * net - 0.08 * grain) * (1.0 - raised)
}

/// Width of the card of an apple's leaf next to its length.
pub(crate) const APPLE_ASPECT: f32 = 0.54;
/// How far up its card the blade starts: the stalk is a third as long as the blade.
const APPLE_FOOT: f32 = 0.25;
/// Half the width of the blade in lengths of the card, and where up the blade it is widest.
const APPLE_WIDE: f32 = 0.236;
const APPLE_WIDEST: f32 = 0.46;
/// Side veins to a blade length along the midrib, how steeply they leave it and how much
/// steeper they get on their way out.
const APPLE_VEINS: f32 = 6.6;
const APPLE_SLANT: (f32, f32) = (0.36, 5.2);
/// The teeth along one edge.
const APPLE_TEETH: f32 = 38.0;
/// The midrib from above, and the stalk at its foot.
const APPLE_VEIN: Rgb = [0.5, 0.58, 0.28];
const APPLE_STALK: Rgb = [0.5, 0.33, 0.22];
/// See [`LeafShape::outline`].
const APPLE_OUTLINE: [(f32, f32); 12] = [
    (0.0, 0.08),
    (0.22, 0.09),
    (0.27, 0.42),
    (0.33, 0.68),
    (0.42, 0.87),
    (0.55, 0.95),
    (0.68, 0.93),
    (0.78, 0.8),
    (0.86, 0.6),
    (0.92, 0.38),
    (0.97, 0.18),
    (1.0, 0.04),
];

/// An apple's leaf at `q`, in card lengths from the foot of its card.
fn apple_blade(q: Vec2) -> LeafletAt {
    let long = 0.99 - APPLE_FOOT;
    let up = (q.y - APPLE_FOOT) / long;
    let (x, t) = (q.x.abs(), up.clamp(0.0, 1.0));
    let round = if t < APPLE_WIDEST {
        (std::f32::consts::FRAC_PI_2 * t / APPLE_WIDEST)
            .sin()
            .powf(0.62)
    } else {
        let past = (t - APPLE_WIDEST) / (1.0 - APPLE_WIDEST);
        (std::f32::consts::FRAC_PI_2 * past)
            .cos()
            .max(0.0)
            .powf(0.86)
    };
    // The left half is a little narrower than the right.
    let half = APPLE_WIDE * round * if q.x < 0.0 { 0.95 } else { 1.0 };
    // A short point is drawn out of the round end.
    let half = half.max(0.27 * (1.0 - t) * smoothstep(0.86, 0.95, t));
    // Fine teeth that lean towards the tip. The rounded foot has none.
    let f = (t * APPLE_TEETH + 0.5 * f32::from(q.x > 0.0)).fract();
    let tooth = if f < 0.78 { f / 0.78 } else { (1.0 - f) / 0.22 };
    let cut = 0.0085 * (tooth - 0.6);
    let half = half + cut * smoothstep(0.1, 0.22, t) * smoothstep(1.0, 0.93, t);
    let blade = (half - x)
        .min((q.y - APPLE_FOOT + 0.002).max(-1.0))
        .min(0.99 - q.y);
    let stalk = if q.y < APPLE_FOOT + 0.1 {
        (mix(0.0125, 0.0095, (q.y / APPLE_FOOT).clamp(0.0, 1.0)) - x).min(q.y + 0.004)
    } else {
        -1.0
    };
    // A side vein leaves at a wide angle, arches towards the tip and is lost just before
    // the edge.
    let (slant, bent) = APPLE_SLANT;
    let across = x / long;
    let rung = (t - slant * across * (1.0 + bent * across)) * APPLE_VEINS + 0.3 * q.x.signum();
    let off = (rung - rung.round()).abs() / APPLE_VEINS * long;
    let lost = smoothstep(0.03, 0.008, blade);
    LeafletAt {
        d: blade.max(stalk),
        side: if blade > 0.0 && rung > 0.35 && rung < 6.1 {
            off + 0.02 * lost
        } else {
            f32::MAX
        },
        main: x,
        between: rung - rung.floor(),
    }
}

/// An apple's leaf at `q`, in card lengths from the foot of its card.
fn apple_single(q: Vec2) -> LaidAt {
    quilted_single(q, apple_blade(q))
}

/// The leaf whose blade at `q` is `at`: it bulges between its side veins.
fn quilted_single(q: Vec2, at: LeafletAt) -> LaidAt {
    let mut laid = LaidAt::NOTHING;
    if !laid.cover(at.d) {
        return laid;
    }
    let arch = (std::f32::consts::PI * at.between).sin();
    let flank = (std::f32::consts::TAU * at.between).sin();
    let (wall, own) = membrane(q, 34.0);
    let rim = smoothstep(0.0, 0.05, at.d) * smoothstep(0.0, 0.035, at.main);
    laid.vein = (at.side * 1.5 + 0.002).min(wall * 3.5 + 0.0125);
    laid.within = Vec2::new(q.x, q.y.clamp(0.0, 1.0));
    laid.up = 0.3;
    // The blade is quilted: it rises between its sunken veins, and one flank of each
    // rise is lit.
    laid.lit = 0.93 + 0.08 * own + 0.045 * flank * rim + 0.04 * arch * rim;
    laid.gloss = 0.035 * smoothstep(0.1, 0.9, flank) * rim;
    laid.bulge = 0.6 * arch * rim + 0.22 * smoothstep(0.0, 0.006, wall);
    laid
}

/// The underside of an apple's leaf at `uv` of its card, as [`currant_below`]: downy and
/// matt, with a strong pale midrib, raised side veins and a fine net.
fn apple_below(uv: Vec2) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * APPLE_ASPECT, 1.0 - uv.y);
    quilted_below(q, apple_blade(q))
}

/// The underside of the leaf whose blade at `q` is `at`.
fn quilted_below(q: Vec2, at: LeafletAt) -> f32 {
    let width = mix(0.016, 0.004, q.y.clamp(0.0, 1.0));
    let main = 1.0 - smoothstep(width * 0.5, width, at.main);
    let side = 0.75 * (1.0 - smoothstep(0.0025, 0.0085, at.side));
    let (wall, _) = membrane(q, 34.0);
    let net = 1.0 - smoothstep(0.0008, 0.0026, wall);
    let grain = noise(q * 0.8, (256, 256), 89) - 0.5;
    let raised = main.max(side) * smoothstep(-0.01, 0.0, at.d);
    0.56 + 0.44 * raised - (0.18 * net - 0.12 * grain) * (1.0 - raised)
}

/// Width of the card of a cherry's leaf next to its length.
pub(crate) const CHERRY_ASPECT: f32 = 0.49;
/// How far up its card the blade starts: the stalk is 1 to 1.5 cm long, the blade 8 to 12.
const CHERRY_FOOT: f32 = 0.14;
/// Half the width of the blade in lengths of the card, and where up the blade it is widest.
/// It is twice as long as it is wide.
const CHERRY_WIDE: f32 = 0.213;
const CHERRY_WIDEST: f32 = 0.44;
/// Side veins to a blade length along the midrib, how steeply they leave it and how much
/// steeper they get on their way out: nine or so to a side, each an arch towards the tip.
const CHERRY_VEINS: f32 = 10.6;
const CHERRY_SLANT: (f32, f32) = (0.6, 2.6);
/// How far the tip leans to one side.
const CHERRY_LEAN: f32 = 0.022;
/// The midrib from above, and the stalk.
const CHERRY_VEIN: Rgb = [0.56, 0.66, 0.3];
const CHERRY_STALK: Rgb = [0.52, 0.36, 0.17];
/// See [`LeafShape::outline`].
const CHERRY_OUTLINE: [(f32, f32); 12] = [
    (0.0, 0.07),
    (0.13, 0.08),
    (0.17, 0.42),
    (0.25, 0.72),
    (0.36, 0.92),
    (0.5, 0.97),
    (0.64, 0.95),
    (0.75, 0.8),
    (0.84, 0.56),
    (0.9, 0.36),
    (0.95, 0.2),
    (1.0, 0.13),
];

/// `q` measured from the midrib of a cherry's leaf, whose tip leans to one side.
fn from_midrib(q: Vec2) -> Vec2 {
    Vec2::new(q.x - CHERRY_LEAN * smoothstep(0.72, 1.05, q.y), q.y)
}

/// A cherry's leaf at `q`, in card lengths from the foot of its card and from its midrib.
fn cherry_blade(q: Vec2) -> LeafletAt {
    let long = 0.99 - CHERRY_FOOT;
    let up = (q.y - CHERRY_FOOT) / long;
    let t = up.clamp(0.0, 1.0);
    let x = q.x.abs();
    let round = if t < CHERRY_WIDEST {
        (std::f32::consts::FRAC_PI_2 * t / CHERRY_WIDEST)
            .sin()
            .powf(0.55)
    } else {
        let past = (t - CHERRY_WIDEST) / (1.0 - CHERRY_WIDEST);
        // Full shoulders, then the sides curve in and run out in a long narrow point.
        (0.5 + 0.5 * (std::f32::consts::PI * past.powf(1.33)).cos()).powf(0.95)
    };
    let half = CHERRY_WIDE * round * if q.x < 0.0 { 0.96 } else { 1.0 };
    let half = half.max(0.2 * (1.0 - t) * smoothstep(0.75, 0.9, t));
    // A side vein leaves at a wide angle and bends more and more towards the tip.
    let (slant, bent) = CHERRY_SLANT;
    let across = x / long;
    let rung = (t - slant * across * (1.0 + bent * across)) * CHERRY_VEINS + 0.3 * q.x.signum();
    // The teeth are sharp and fine and lean towards the tip, every second one smaller.
    let saw = |f: f32| if f < 0.76 { f / 0.76 } else { (1.0 - f) / 0.24 };
    let rim = (t - 0.12) * CHERRY_VEINS * 2.3 + 0.5 * f32::from(q.x > 0.0);
    let cut = 0.008 * (saw(rim.rem_euclid(1.0)) - 0.55)
        + 0.0055 * (saw((rim * 2.0).rem_euclid(1.0)) - 0.5);
    let half = half + cut * smoothstep(0.03, 0.1, t) * smoothstep(1.0, 0.92, t);
    let blade = (half - x)
        .min((q.y - CHERRY_FOOT + 0.002).max(-1.0))
        .min(0.99 - q.y);
    let stalk = if q.y < CHERRY_FOOT + 0.1 {
        // Two small glands sit at its top.
        let gland = 0.011 - Vec2::new(x - 0.011, q.y - CHERRY_FOOT + 0.014).length();
        (mix(0.0105, 0.008, (q.y / CHERRY_FOOT).clamp(0.0, 1.0)) - x)
            .min(q.y + 0.004)
            .max(gland)
    } else {
        -1.0
    };
    // The distance to a vein is shorter than along the midrib where the vein is steep.
    let steep = slant * (1.0 + 2.0 * bent * across);
    let off =
        (rung - rung.round()).abs() / CHERRY_VEINS * long / (1.0 + 0.6 * steep * steep).sqrt();
    let lost = smoothstep(0.014, 0.002, blade);
    LeafletAt {
        d: blade.max(stalk),
        side: if blade > 0.0 && rung > 0.35 && rung < 9.6 {
            off + 0.012 * lost
        } else {
            f32::MAX
        },
        main: x,
        between: rung - rung.floor(),
    }
}

/// A cherry's leaf at `q`, in card lengths from the foot of its card.
fn cherry_single(q: Vec2) -> LaidAt {
    let q = from_midrib(q);
    quilted_single(q, cherry_blade(q))
}

/// The underside of a cherry's leaf at `uv` of its card, as [`currant_below`]: a little
/// paler, with a raised midrib and side veins.
fn cherry_below(uv: Vec2) -> f32 {
    let q = from_midrib(Vec2::new((uv.x - 0.5) * CHERRY_ASPECT, 1.0 - uv.y));
    quilted_below(q, cherry_blade(q))
}

/// Width of the card of a sugar maple's leaf next to its length.
pub(crate) const MAPLE_ASPECT: f32 = 0.98;
/// How far up its card the stalk ends and the five main veins start.
pub(crate) const MAPLE_HUB: f32 = 0.3;
/// The main veins from above, and the stalk.
const MAPLE_VEIN: Rgb = [0.72, 0.66, 0.3];
/// See [`LeafShape::outline`].
const MAPLE_OUTLINE: [(f32, f32); 13] = [
    (0.0, 0.05),
    (0.14, 0.06),
    (0.18, 0.56),
    (0.22, 0.82),
    (0.4, 0.88),
    (0.48, 0.98),
    (0.6, 0.98),
    (0.76, 0.96),
    (0.82, 0.7),
    (0.84, 0.28),
    (0.88, 0.24),
    (0.95, 0.07),
    (1.0, 0.03),
];
/// The right edge of the blade, from the end of the stalk round to the tip, in lengths of
/// the card: the small lobe at the foot, a round bay, the large side lobe with a tooth
/// below its point and one above, the second bay, and the middle lobe with parallel sides.
/// Traced from the underside of a pressed leaf; the mean of its two halves.
const MAPLE_RIM: [(f32, f32); 37] = [
    (0.0, 0.3),
    (0.031, 0.2772),
    (0.0931, 0.2431),
    (0.1707, 0.2193),
    (0.2328, 0.209),
    (0.2793, 0.2317),
    (0.3559, 0.24),
    (0.3103, 0.2897),
    (0.2845, 0.329),
    (0.2566, 0.3559),
    (0.2441, 0.3807),
    (0.271, 0.4324),
    (0.331, 0.4914),
    (0.3931, 0.5193),
    (0.4603, 0.5255),
    (0.4179, 0.5814),
    (0.3972, 0.629),
    (0.4159, 0.6848),
    (0.451, 0.7614),
    (0.3745, 0.6848),
    (0.329, 0.6641),
    (0.3166, 0.6972),
    (0.271, 0.6869),
    (0.2193, 0.6517),
    (0.1738, 0.6083),
    (0.1366, 0.5917),
    (0.1055, 0.6145),
    (0.089, 0.6683),
    (0.0828, 0.7448),
    (0.089, 0.8069),
    (0.1138, 0.8524),
    (0.0745, 0.8503),
    (0.0434, 0.871),
    (0.0393, 0.9),
    (0.0207, 0.9269),
    (0.0093, 0.9621),
    (0.0, 0.99),
];
/// The points of [`MAPLE_RIM`] that are corners: tips and teeth.
const MAPLE_SHARP: [usize; 9] = [0, 6, 14, 16, 18, 21, 30, 33, 36];
/// The three main veins on the right half: the midrib, and one to the point of each lobe.
const MAPLE_MAIN: [&[(f32, f32)]; 3] = [
    &[(0.0, 0.3), (0.0, 0.99)],
    &[
        (0.0, 0.3),
        (0.1241, 0.4366),
        (0.2793, 0.6021),
        (0.451, 0.7614),
    ],
    &[
        (0.0, 0.3),
        (0.1345, 0.2959),
        (0.2638, 0.269),
        (0.3559, 0.24),
    ],
];
/// The finer veins that leave them: one to each tooth, and one towards each bay.
const MAPLE_VEINS: [&[(f32, f32)]; 12] = [
    &[(0.0, 0.6414), (0.06, 0.7552), (0.1138, 0.8524)],
    &[(0.0, 0.7862), (0.0393, 0.9)],
    &[(0.0, 0.8793), (0.0166, 0.9331)],
    &[(0.0, 0.4759), (0.06, 0.5462), (0.1076, 0.6021)],
    &[(0.1397, 0.4531), (0.2224, 0.5771), (0.3166, 0.6972)],
    &[(0.1914, 0.5079), (0.3259, 0.5214), (0.4603, 0.5255)],
    &[(0.271, 0.5938), (0.3414, 0.6103), (0.3972, 0.629)],
    &[(0.0879, 0.3962), (0.1738, 0.4034), (0.2421, 0.3786)],
    &[(0.3103, 0.631), (0.3517, 0.6745)],
    &[(0.1138, 0.2969), (0.2069, 0.3228), (0.271, 0.3352)],
    &[(0.1448, 0.2938), (0.2069, 0.2503), (0.2359, 0.2131)],
    &[(0.0621, 0.299), (0.1034, 0.2628), (0.1241, 0.2359)],
];

/// A sugar maple's leaf at a point of its card.
struct MapleAt {
    /// How far inside the edge it is, and how far from a finer vein.
    d: f32,
    side: f32,
    /// How far from the nearest main vein, below 0 on its lower side, and how far out
    /// along the blade from the end of the stalk, 0 to 1.
    main: f32,
    out: f32,
}

/// A sugar maple's leaf at `q`, in card lengths from the foot of its card.
fn maple_blade(q: Vec2) -> MapleAt {
    static RIM: std::sync::OnceLock<Vec<Vec2>> = std::sync::OnceLock::new();
    let rim = RIM.get_or_init(|| rounded(&MAPLE_RIM, &MAPLE_SHARP));
    // The lobes of the right half hang lower than those of the left, which are narrower.
    let x = q.x.abs();
    let q = if q.x < 0.0 {
        Vec2::new(x * 1.05, q.y - 0.07 * x)
    } else {
        Vec2::new(x, q.y + 0.07 * x)
    };
    let mut off = f32::MAX;
    let mut inside = false;
    for pair in rim.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        off = off.min(segment(q, a, b).0);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    let stalk = if q.y < MAPLE_HUB + 0.02 {
        let foot = smoothstep(0.05, 0.0, q.y);
        (0.0078 + 0.005 * foot - x).min(q.y + 0.004)
    } else {
        -1.0
    };
    let hub = Vec2::new(0.0, MAPLE_HUB);
    let out = (q.distance(hub) / (0.99 - MAPLE_HUB)).min(1.0);
    if !inside {
        return MapleAt {
            d: stalk.max(-off),
            side: f32::MAX,
            main: x,
            out,
        };
    }
    let mut main = x;
    for line in &MAPLE_MAIN[1..] {
        for pair in line.windows(2) {
            let (a, b) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
            let far = segment(q, a, b).0;
            if far < main.abs() {
                main = far.copysign((b - a).perp_dot(q - a));
            }
        }
    }
    let mut side = f32::MAX;
    for line in MAPLE_VEINS {
        for pair in line.windows(2) {
            side = side.min(segment(q, Vec2::from(pair[0]), Vec2::from(pair[1])).0);
        }
    }
    MapleAt {
        d: off.max(stalk),
        side,
        main,
        out,
    }
}

/// A sugar maple's leaf at `q`, in card lengths from the foot of its card.
fn maple_single(q: Vec2) -> LaidAt {
    let mut laid = LaidAt::NOTHING;
    let on = maple_blade(q);
    if !laid.cover(on.d) {
        return laid;
    }
    let (wall, own) = membrane(q, 30.0);
    let rim = smoothstep(0.0, 0.035, on.d);
    let far = smoothstep(0.0, 0.045, on.side.min(on.main.abs()));
    laid.vein = (on.side * 1.5 + 0.002).min(wall * 3.5 + 0.0125);
    laid.within = Vec2::new(on.main, on.out);
    laid.up = 0.3;
    // The blade is puckered: it rises between its sunken veins.
    laid.lit = 0.94 + 0.08 * own + 0.06 * far * rim;
    laid.gloss = 0.03 * far * rim;
    laid.bulge = 0.75 * far * rim + 0.2 * smoothstep(0.0, 0.006, wall);
    laid
}

/// The underside of a sugar maple's leaf at `uv` of its card, as [`currant_below`]: matt,
/// with five strong pale veins that fan out from the stalk, finer ones and a net.
fn maple_below(uv: Vec2) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * MAPLE_ASPECT, 1.0 - uv.y);
    let on = maple_blade(q);
    let width = mix(0.016, 0.005, on.out);
    let main = 1.0 - smoothstep(width * 0.5, width, on.main.abs());
    let side = 0.75 * (1.0 - smoothstep(0.0025, 0.008, on.side));
    let (wall, _) = membrane(q, 30.0);
    let net = 1.0 - smoothstep(0.0008, 0.0026, wall);
    let grain = noise(q * 0.8, (256, 256), 89) - 0.5;
    let raised = main.max(side) * smoothstep(-0.01, 0.0, on.d);
    0.5 + 0.5 * raised - (0.18 * net - 0.08 * grain) * (1.0 - raised)
}

/// The underside of an ash's leaf, see [`currant_below`]: the stalk and the midrib of
/// every leaflet stand out pale, the side veins faintly.
fn ash_below(uv: Vec2) -> f32 {
    feather_below(uv, LeafShape::PinnatePointed.aspect(), &ASH)
}

/// The underside of a rowan's leaf: as an ash's.
fn rowan_below(uv: Vec2) -> f32 {
    feather_below(uv, LeafShape::PinnateNarrow.aspect(), &ROWAN)
}

/// The underside of a black locust's leaf: as an ash's.
fn locust_below(uv: Vec2) -> f32 {
    feather_below(uv, LeafShape::PinnateRound.aspect(), &ROBINIA)
}

/// The underside of a pinnate leaf on a card `aspect` wide, see [`ash_below`].
fn feather_below(uv: Vec2, aspect: f32, leaflets: &Leaflets) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * aspect, 1.0 - uv.y);
    veins_below(q, compound(q, aspect, leaflets), (0.0015, 0.006))
}

/// The underside of a horse chestnut's leaf: the stalk and the midrib of every leaflet
/// stand out pale, and so do the straight side veins, which are the ribs of the blade
/// there. They are drawn wider than an ash's midribs, or they would be thinner than a
/// texel and break up into dots.
fn palm_below(uv: Vec2) -> f32 {
    let q = Vec2::new((uv.x - 0.5) * PALM_ASPECT, 1.0 - uv.y);
    veins_below(q, palmate(q, PALM_ASPECT), (0.0057, 0.0132))
}

/// The underside of a compound leaf at `q` of its card, see [`currant_below`], where
/// the leaf's edge is `d` away and its nearest vein `vein`: a vein stands out in full
/// up to `wide.0` from its middle and not at all from `wide.1`.
fn veins_below(q: Vec2, (d, vein): (f32, f32), wide: (f32, f32)) -> f32 {
    let raised = (1.0 - smoothstep(wide.0, wide.1, vein)) * smoothstep(-0.006, 0.0, d);
    let grain = noise(q * 0.8, (256, 256), 97) - 0.5;
    0.5 + 0.5 * raised + 0.08 * grain * (1.0 - raised)
}

/// How many skins a picture of [`TextureSpec::Capsules`] holds: of a pale capsule that is
/// still closed, a ripe one, one that has begun to split and an open one, and of a seed.
pub const CAPSULES: u32 = 5;
/// A capsule before it turns pink.
const CAPSULE_PALE: Rgb = [0.86, 0.5, 0.33];

/// Capsules side by side, see [`TextureSpec::Capsules`]. The four furrows of each are at the
/// quarters of its width, the first on the seam.
fn capsules(color: Rgb, blush: Rgb, uv: Vec2) -> Texel {
    let many = CAPSULES as f32;
    let ripe = (uv.x * many).floor().clamp(0.0, many - 1.0);
    let (around, down) = (uv.x * many - ripe, uv.y.clamp(0.0, 1.0));
    if ripe > 3.5 {
        // A seed in its wet orange coat.
        let cloud = fbm(uv, (30, 6), 2, 1307);
        return Texel {
            color: scale3(blush, (0.86 + 0.24 * cloud) * mix(1.06, 0.8, down)),
            alpha: 1.0,
            height: 0.5 + 0.1 * cloud,
        };
    }
    let lobe = around * 4.0;
    // 0 in a furrow, 1 on the back of a lobe.
    let back = 1.0 - 2.0 * (lobe - lobe.floor() - 0.5).abs();
    let cloud = fbm(uv, (24, 6), 3, 1301);
    let grain = fbm(uv, (120, 30), 2, 1303);
    let mut c = if ripe < 0.5 {
        mix3(
            CAPSULE_PALE,
            color,
            smoothstep(0.35, 0.7, cloud + 0.25 * (back - 0.5)),
        )
    } else {
        scale3(
            mix3(color, [0.98, 0.6, 0.62], 0.3 * smoothstep(0.4, 0.75, cloud)),
            1.0,
        )
    };
    c = scale3(
        c,
        (0.9 + 0.2 * grain) * mix(0.5, 1.0, smoothstep(0.0, 0.34, back)),
    );
    // A fine line runs down the back of each lobe, where it will split.
    c = scale3(
        c,
        1.0 - 0.14 * smoothstep(0.93, 0.99, back) * smoothstep(0.15, 0.3, down),
    );
    // The dry calyx round the stalk.
    c = mix3(c, [0.3, 0.2, 0.13], 1.0 - smoothstep(0.03, 0.055, down));
    let mut height = 0.5 + 0.3 * back;
    // The seeds show first along the split, then all over the open end.
    let (edge, show) = if ripe < 1.5 {
        (2.0, 0.0)
    } else if ripe < 2.5 {
        let split = 0.95 - 0.4 * smoothstep(0.72, 1.0, back);
        (split, smoothstep(split - 0.015, split + 0.015, down))
    } else {
        let rim = 0.68 - 0.06 * back;
        (rim, smoothstep(rim - 0.012, rim + 0.012, down))
    };
    if show > 0.0 {
        let shine =
            (1.0 - ((back - 0.62) / 0.16).powi(2) - ((down - 0.83) / 0.05).powi(2)).max(0.0);
        let deep = mix(0.5, 1.0, smoothstep(0.0, 0.07, down - edge))
            * mix(0.55, 1.0, smoothstep(0.05, 0.4, back));
        let seed = scale3(mix3(blush, scale3(blush, 0.82), cloud), deep);
        c = mix3(c, mix3(seed, [1.0, 0.9, 0.75], 0.6 * shine), show);
        height = mix(height, 0.2 + 0.4 * back, show);
    } else if ripe > 1.5 {
        // The rim of the valves is paler.
        c = mix3(
            c,
            [0.98, 0.66, 0.68],
            0.4 * smoothstep(edge - 0.06, edge - 0.02, down),
        );
    }
    Texel {
        color: c,
        alpha: 1.0,
        height,
    }
}

/// A spindle's flower, see [`TextureSpec::Cross`].
fn cross(color: Rgb, centre: Rgb, uv: Vec2, texel: f32) -> Texel {
    let p = uv - Vec2::splat(0.5);
    // Everything comes four times: turn the point into the quarter round the first petal.
    let quarter = std::f32::consts::FRAC_PI_2;
    let turn = (p.y.atan2(p.x) / quarter).round() * quarter;
    let q = Vec2::from_angle(-turn).rotate(p);
    let t = ((q.x - 0.06) / 0.42).clamp(0.0, 1.0);
    let wide = 0.095
        * (std::f32::consts::PI * t.powf(0.8))
            .sin()
            .max(0.0)
            .powf(0.6);
    let petal = (wide - q.y.abs()).min(0.48 - q.x);
    let disc = 0.125 - p.x.abs().max(p.y.abs()) - 0.25 * (p.length() - 0.125).max(0.0);
    // A stamen stands at each corner of the disc, between two petals.
    let s = Vec2::new(p.x.abs(), p.y.abs());
    let thread = 0.011 - segment(s, Vec2::splat(0.07), Vec2::splat(0.14)).0;
    let anther = 0.03 - s.distance(Vec2::splat(0.15));
    let d = petal.max(disc).max(thread).max(anther);
    let alpha = smoothstep(-texel, texel, d);
    let mut c = mix3(scale3(color, 0.8), color, smoothstep(0.1, 0.35, t));
    c = scale3(c, 1.0 - 0.16 * (1.0 - smoothstep(0.0, 0.012, q.y.abs())));
    if disc > 0.0 {
        c = scale3(centre, 0.8 + 0.4 * smoothstep(0.0, 0.05, p.length()));
    }
    if thread > 0.0 {
        c = mix3(color, [0.95, 0.96, 0.85], 0.5);
    }
    if anther > 0.0 {
        c = [0.93, 0.86, 0.5];
    }
    Texel {
        color: if alpha < 0.02 { color } else { c },
        alpha,
        height: smoothstep(0.0, 0.03, disc.max(anther)),
    }
}

/// How many berries of different ripeness a picture of [`TextureSpec::Drupes`] holds.
pub const RIPENESS: u32 = 4;
/// The drupelets in each ring round a berry, from its stalk to its far end.
const DRUPELETS: [u32; 6] = [5, 8, 9, 8, 6, 2];
/// A berry that has only just set.
const DRUPE_GREEN: Rgb = [0.36, 0.44, 0.16];
/// What is left of the sepals, bent back at the stalk: grey-green felt, dry at the tips.
const SEPAL: Rgb = [0.46, 0.46, 0.33];
/// A bramble's cane where it is in the shade.
const CANE_GREEN: Rgb = [0.36, 0.4, 0.16];
const SEPAL_DRY: Rgb = [0.4, 0.27, 0.16];

/// Blackberries of every ripeness side by side, see [`TextureSpec::Drupes`].
fn drupes(color: Rgb, blush: Rgb, uv: Vec2) -> Texel {
    use std::f32::consts::{PI, TAU};
    let many = RIPENESS as f32;
    let ripe = (uv.x * many).floor().clamp(0.0, many - 1.0);
    let (around, down) = (uv.x * many - ripe, uv.y.clamp(0.0, 1.0));
    // The point on a ball, and the nearest drupelet on it.
    let on = |around: f32, down: f32| {
        let (sin, cos) = (down * PI).sin_cos();
        let (y, x) = (around * TAU).sin_cos();
        glam::Vec3::new(sin * x, cos, sin * y)
    };
    let here = on(around, down);
    let rings = DRUPELETS.len() as f32;
    let (mut near, mut next, mut which) = (f32::MAX, f32::MAX, 0.0);
    for (ring, count) in DRUPELETS.into_iter().enumerate() {
        for k in 0..count {
            let own = noise(
                Vec2::new((ring * 10) as f32 + k as f32, ripe),
                (64, 64),
                1201,
            );
            let turn = (k as f32 + 0.5 * (ring % 2) as f32 + 0.25 * (own - 0.5)) / count as f32;
            let d = here.distance(on(turn, (ring as f32 + 0.55) / rings));
            if d < near {
                (near, next, which) = (d, near, own);
            } else {
                next = next.min(d);
            }
        }
    }
    // Each is a small ball pressed against its neighbours.
    let seam = smoothstep(0.0, 0.16, next - near);
    let ball = (1.0 - (near / 0.46).powi(2)).max(0.0).sqrt();
    let dark = mix3(blush, color, 0.6);
    let own = match ripe as u32 {
        0 => mix3(DRUPE_GREEN, blush, 0.25 * which),
        1 => mix3(blush, dark, 0.35 * which),
        // Half way, some drupelets are ahead of the others.
        2 => mix3(blush, color, 0.35 + 0.6 * which),
        _ => mix3(color, dark, 0.2 * which),
    };
    let mut c = scale3(own, mix(0.45, 1.0, seam) * (0.8 + 0.3 * ball));
    // The stub of the style.
    c = mix3(c, SEPAL_DRY, 0.6 * (1.0 - smoothstep(0.025, 0.045, near)));
    let star = 0.15 + 0.09 * (around * TAU * 5.0).cos();
    let sepal = 1.0 - smoothstep(star - 0.012, star, down);
    c = mix3(
        c,
        mix3(SEPAL, SEPAL_DRY, smoothstep(0.08, 0.22, down)),
        sepal,
    );
    Texel {
        color: c,
        alpha: 1.0,
        height: mix(ball * mix(0.5, 1.0, seam), 1.0, sepal),
    }
}

/// The width of a cluster of `count` berries, in berries: they lie in two layers, close
/// together.
pub(crate) fn berry_cluster(count: u32) -> f32 {
    1.25 + 1.02 * (count.clamp(1, BERRIES_MOST) as f32).sqrt()
}

/// The most berries in a picture of them.
const BERRIES_MOST: u32 = 100;

/// Berries packed round a twig: balls that lie over one another, those in the middle on
/// top, each with a light spot where it mirrors the sky, and most with the small dark
/// star that is left of the flower at its end.
fn berries(color: Rgb, blush: Rgb, count: u32, uv: Vec2, texel: f32) -> Texel {
    let q = (uv - Vec2::splat(0.5)) * Vec2::new(1.0, -1.0);
    let n = count.clamp(1, BERRIES_MOST);
    let ball = 0.5 / berry_cluster(n);
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    for k in 0..n {
        // From the rim inwards, so that the inner ones lie on top.
        let t = ((n - 1 - k) as f32 + 0.5) / n as f32;
        let own = |s: u32| noise(Vec2::new(k as f32, 5.0), (64, 64), 911 + s);
        let a = k as f32 * 2.399_963 + 0.6 * own(0);
        let size = ball * (0.84 + 0.2 * own(1));
        let pos = Vec2::from_angle(a) * t.sqrt() * (0.49 - ball * 1.04);
        let r = (q - pos) / size;
        let far = r.length();
        if far > 1.5 {
            continue;
        }
        // It throws a soft shade on those below it.
        if at.alpha > 0.0 {
            at.color = scale3(at.color, 1.0 - 0.45 * smoothstep(1.45, 0.95, far));
        }
        let soft = texel / size;
        let cover = smoothstep(-soft, soft, 1.0 - far);
        if cover <= 0.0 {
            continue;
        }
        let bulge = (1.0 - far * far).max(0.0).sqrt();
        let lit = r.dot(Vec2::new(-0.45, 0.6)) + 0.66 * bulge;
        let mut c = mix3(
            blush,
            color,
            smoothstep(0.0, 0.6, lit + 0.4 * (own(2) - 0.5)),
        );
        c = scale3(c, 0.5 + 0.62 * smoothstep(-0.3, 0.95, lit));
        let eye = Vec2::new(own(3) - 0.5, own(4) - 0.6) * 1.3;
        let star = (r - eye).length() / (0.4 + 0.6 * bulge);
        c = mix3(c, BERRY_STAR, 0.75 * smoothstep(0.17, 0.1, star));
        let spot = (r - Vec2::new(-0.34, 0.42)).length();
        c = mix3(c, [1.0, 0.94, 0.9], 0.75 * smoothstep(0.24, 0.08, spot));
        at.color = if at.alpha <= 0.0 {
            c
        } else {
            mix3(at.color, c, cover)
        };
        at.height = mix(at.height, 0.25 + 0.65 * bulge - 0.15 * t, cover);
        at.alpha = at.alpha.max(cover);
    }
    at
}

/// How wide a currant's string is, in widths of one berry.
pub(crate) const STRIG_WIDE: f32 = 2.7;
/// The stalk of a string.
const STRIG_STALK: Rgb = [0.42, 0.5, 0.17];
/// The length of the bare stalk over its first berry, in widths of a berry.
const STRIG_BARE: f32 = 1.3;

/// A currant's string of `count` berries, `long` berries in length, hanging from the middle
/// of the picture's top edge: each on a short stalk of its own, to one side and the other
/// by turns and before the string, smaller towards its end. A berry has thin skin: it
/// is lit from within on the side away from the sun, pale lines run down it, and the dry
/// flower hangs from its end. With `petals` they are flowers, shallow cups that face out.
fn strig(
    color: Rgb,
    blush: Rgb,
    (count, long, petals): (u32, f32, u32),
    uv: Vec2,
    texel: f32,
) -> Texel {
    // In widths of a berry, from the top of the string down.
    let q = Vec2::new((uv.x - 0.5) * STRIG_WIDE, uv.y * long);
    // A texel is as tall as `long / STRIG_WIDE` of its width.
    let soft = texel * long.max(STRIG_WIDE) * 0.6;
    let bend = |y: f32| 0.16 * (y / long * 4.0).sin();
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    let mut lay = |d: f32, c: Rgb, height: f32| {
        let cover = smoothstep(-soft, soft, d);
        if cover > 0.0 {
            at.color = if at.alpha <= 0.0 {
                c
            } else {
                mix3(at.color, c, cover)
            };
            at.height = mix(at.height, height, cover);
            at.alpha = at.alpha.max(cover);
        }
    };
    let n = count.max(1);
    let last = long - 0.62;
    if q.y < last {
        lay(0.055 - (q.x - bend(q.y)).abs(), STRIG_STALK, 0.2);
    }
    // From the tip up, those behind the string first: an upper one lies over the next.
    for front in [false, true] {
        for k in (0..n).rev() {
            if (k % 3 == 2) != front {
                continue;
            }
            let own = |s: u32| noise(Vec2::new(k as f32, 7.0), (64, 64), 1301 + s);
            let t = k as f32 / (n - 1).max(1) as f32;
            let size = (1.0 - 0.32 * t * t) * (0.92 + 0.12 * own(0));
            let first = STRIG_BARE + 0.2;
            let y = mix(first, last, t) + if k + 1 < n { 0.2 * (own(1) - 0.5) } else { 0.0 };
            let side = match k % 3 {
                0 => -1.0,
                1 => 1.0,
                _ => 0.5 * (own(2) - 0.5),
            };
            let x = bend(y)
                + if k + 1 < n {
                    side * (0.5 + 0.14 * own(3))
                } else {
                    0.0
                };
            let pos = Vec2::new(x, y);
            let node = Vec2::new(bend(y - 0.42), (y - 0.42).max(0.0));
            lay(0.04 - segment(q, node, pos).0, STRIG_STALK, 0.2);
            let r = (q - pos) / (size * 0.5);
            let far = r.length();
            if far > 1.8 {
                continue;
            }
            if petals > 0 {
                // The string opens from the top down: its tip is still in bud.
                let shade = 0.82 + 0.2 * own(5);
                if t > 0.78 {
                    let c = mix3(scale3(color, shade), BUD_PINK, 0.45);
                    lay((0.62 - far) * size * 0.5, scale3(c, 1.1 - 0.5 * far), 0.4);
                    continue;
                }
                // A wide cup that faces the eye more or less. Its petals are broad, touch
                // each other and curl back at the rim, where they are palest.
                let turn = own(4) * std::f32::consts::TAU;
                let lean = Vec2::from_angle(own(6) * std::f32::consts::TAU);
                let r = r + lean * r.dot(lean) * (0.7 * own(7));
                let far = r.length();
                let theta = r.y.atan2(r.x) + turn;
                let wave = (theta * petals as f32 * 0.5).cos().abs();
                let rim = 0.8 + 0.18 * wave.powf(0.5);
                let petal = mix3(
                    scale3(color, shade),
                    BUD_PINK,
                    0.35 * own(5) * smoothstep(0.95, 0.7, far / rim),
                );
                let gap = smoothstep(0.22, 0.05, wave) * smoothstep(0.4, 0.6, far);
                let petal = scale3(petal, 1.0 - 0.4 * gap);
                let cup = smoothstep(0.56, 0.46, far);
                let mut c = mix3(petal, scale3(blush, 0.8 + 0.5 * far), cup);
                // A stamen stands before each petal.
                let step = std::f32::consts::TAU / petals as f32;
                let near = (theta / step).round() * step - theta;
                let tip = Vec2::new(far * near.cos() - 0.33, far * near.sin()).length();
                c = mix3(c, [0.9, 0.85, 0.66], smoothstep(0.12, 0.06, tip));
                lay((rim - far) * size * 0.5, c, 0.4);
                continue;
            }
            let bulge = (1.0 - far * far).max(0.0).sqrt();
            let lit = r.dot(Vec2::new(-0.45, -0.6)) + 0.62 * bulge;
            // Light that came through the berry leaves it on its lower side.
            let through = smoothstep(0.1, 0.9, r.dot(Vec2::new(0.45, 0.75)));
            let mut c = scale3(color, 0.5 + 0.6 * smoothstep(-0.5, 0.9, lit));
            c = mix3(c, blush, 0.55 * through);
            let line = ((r.x - 0.25 * (own(5) - 0.5)) / bulge.max(0.25) * 4.0)
                .cos()
                .abs();
            c = mix3(c, blush, 0.28 * smoothstep(0.93, 1.0, line) * bulge);
            let spot = (r - Vec2::new(-0.32, -0.4)).length();
            c = mix3(c, [1.0, 0.95, 0.92], 0.75 * smoothstep(0.24, 0.08, spot));
            // Each throws a soft shade on those behind it.
            let rim = smoothstep(1.0, 0.8, far);
            c = scale3(c, 0.72 + 0.28 * rim);
            lay((1.0 - far) * size * 0.5, c, 0.3 + 0.6 * bulge);
            let end = Vec2::new(0.35 * (own(6) - 0.5), 0.94);
            lay(0.085 - (r - end).length() * size * 0.5, BERRY_STAR, 0.4);
        }
    }
    at
}

/// How wide a black locust's raceme is, in lengths of one flower.
pub(crate) const RACEME_WIDE: f32 = 2.6;
/// The stalk of a raceme and the stalks of its flowers.
const RACEME_STALK: Rgb = [0.5, 0.55, 0.26];
/// The cup a pea flower sits in.
const RACEME_CUP: Rgb = [0.74, 0.56, 0.4];

/// What a picture of flowers or fruits lays down: `d` is how far inside a shape the
/// texel is, in the picture's units, and `soft` the width of half a texel in them.
fn lay(at: &mut Texel, soft: f32, d: f32, c: Rgb, height: f32) {
    let cover = smoothstep(-soft, soft, d);
    if cover > 0.0 {
        at.color = if at.alpha <= 0.0 {
            c
        } else {
            mix3(at.color, c, cover)
        };
        at.height = mix(at.height, height, cover);
        at.alpha = at.alpha.max(cover);
    }
}

/// A black locust's raceme of `count` pea flowers, `long` flowers in length, hanging
/// from the middle of the picture's top edge. The flowers leave the stalk to one side
/// and the other by turns and before it, each on a short stalk of its own, and face
/// out: a broad upper petal with a blotch of `blotch` at its foot stands over two
/// wings that close on the keel. The raceme opens from its foot, so its tip is in bud.
fn raceme(color: Rgb, blotch: Rgb, (count, long): (u32, f32), uv: Vec2, texel: f32) -> Texel {
    // In lengths of a flower, from the top of the raceme down.
    let q = Vec2::new((uv.x - 0.5) * RACEME_WIDE, uv.y * long);
    let soft = texel * long.max(RACEME_WIDE) * 0.6;
    let bend = |y: f32| 0.13 * (y / long * 3.4).sin();
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    let n = count.max(1);
    let (first, last) = (0.9_f32.min(long * 0.2), long - 0.75);
    if q.y < last {
        lay(
            &mut at,
            soft,
            0.045 - (q.x - bend(q.y)).abs(),
            RACEME_STALK,
            0.2,
        );
    }
    // From the tip up, those behind the stalk first.
    for front in [false, true] {
        for k in (0..n).rev() {
            if (k % 3 == 2) != front {
                continue;
            }
            let own = |s: u32| noise(Vec2::new(k as f32, 11.0), (64, 64), 1409 + s);
            let t = k as f32 / (n - 1).max(1) as f32;
            let size = (1.0 - 0.4 * t * t) * (0.9 + 0.14 * own(0));
            let y = mix(first, last, t) + 0.12 * (own(1) - 0.5);
            let side = match k % 3 {
                0 => -1.0,
                1 => 1.0,
                _ => 0.5 * (own(2) - 0.5),
            };
            let node = Vec2::new(bend(y), y);
            let cup = node + Vec2::new(side * 0.2, 0.16);
            lay(
                &mut at,
                soft,
                0.03 - segment(q, node, cup).0,
                RACEME_STALK,
                0.2,
            );
            let r = (q - cup) / size;
            if r.length() > 1.3 {
                continue;
            }
            // Along the flower, from its cup to the end of its keel, and across it
            // towards the petal that stands up.
            let way = Vec2::new(side * (0.8 + 0.3 * own(3)), 0.3 + 0.5 * own(4)).normalize();
            let up = if way.x >= 0.0 {
                Vec2::new(way.y, -way.x)
            } else {
                Vec2::new(-way.y, way.x)
            };
            let (u, v) = (r.dot(way), r.dot(up));
            let oval = |(cu, cv): (f32, f32), (ru, rv): (f32, f32)| {
                (1.0 - Vec2::new((u - cu) / ru, (v - cv) / rv).length()) * ru.min(rv) * size
            };
            let shade = 0.88 + 0.14 * own(5);
            if t > 0.82 {
                // A bud: the petals still folded, greenish.
                let c = mix3(scale3(color, shade), RACEME_STALK, 0.3);
                lay(&mut at, soft, oval((0.32, 0.0), (0.34, 0.15)), c, 0.45);
                lay(
                    &mut at,
                    soft,
                    oval((0.06, 0.0), (0.15, 0.13)),
                    RACEME_CUP,
                    0.4,
                );
                continue;
            }
            // The upper petal, folded back, shaded towards its foot.
            let banner = scale3(color, shade * mix(0.86, 1.04, smoothstep(0.0, 0.6, v)));
            let spot = Vec2::new((u - 0.27) / 0.17, (v - 0.2) / 0.14).length();
            let banner = mix3(banner, blotch, 0.85 * smoothstep(1.0, 0.45, spot));
            lay(
                &mut at,
                soft,
                oval((0.36, 0.32), (0.36, 0.38)),
                banner,
                0.55,
            );
            // The wings over the keel: a line where they meet, and shade beneath.
            let seam = smoothstep(0.035, 0.0, (v + 0.05).abs()) * smoothstep(0.2, 0.5, u);
            let wings = scale3(
                color,
                shade * (1.0 - 0.16 * seam) * mix(0.8, 1.0, smoothstep(-0.24, 0.0, v)),
            );
            lay(&mut at, soft, oval((0.5, -0.05), (0.44, 0.2)), wings, 0.7);
            lay(
                &mut at,
                soft,
                oval((0.06, 0.0), (0.17, 0.15)),
                RACEME_CUP,
                0.5,
            );
        }
    }
    at
}

/// How wide a horse chestnut's panicle is, in widths of one flower.
pub(crate) const CANDLE_WIDE: f32 = 5.0;
/// The blotch of a flower that has just opened.
const CANDLE_FRESH: Rgb = [0.96, 0.82, 0.2];
/// Its anthers.
const CANDLE_ANTHER: Rgb = [0.72, 0.38, 0.2];

/// A horse chestnut's panicle of `count` flowers, `long` flowers in height, standing
/// on the middle of the picture's top edge and rising down the picture: a stout green
/// stalk, bare at its foot, with flowers all round it on short side branches, widest
/// a quarter of the way up and narrowing to a tip that is still in bud. A flower has
/// frilled white petals and a blotch at their foot, yellow when it opens and `blotch`
/// once it has been visited, and its stamens reach out past the petals.
fn candle(color: Rgb, blotch: Rgb, (count, long): (u32, f32), uv: Vec2, texel: f32) -> Texel {
    // In widths of a flower, from the foot of the panicle up.
    let q = Vec2::new((uv.x - 0.5) * CANDLE_WIDE, uv.y * long);
    let soft = texel * long.max(CANDLE_WIDE) * 0.6;
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    let top = long - 0.5;
    if q.y < top {
        let thick = 0.11 * (1.0 - 0.6 * q.y / long);
        lay(&mut at, soft, thick - q.x.abs(), RACEME_STALK, 0.2);
    }
    let n = count.max(1);
    // How far from the stalk the flowers reach at `t` of its height.
    let reach = |t: f32| {
        (CANDLE_WIDE * 0.5 - 0.55) * smoothstep(-0.05, 0.22, t) * (1.0 - 0.72 * t.powf(1.3))
    };
    // Those nearest the stalk lie behind those further out, and the tip over all.
    for front in [false, true] {
        for k in 0..n {
            let own = |s: u32| noise(Vec2::new(k as f32, 23.0), (64, 64), 2203 + s);
            let t = (k as f32 + 0.5) / n as f32;
            // Side to side by the golden section, so that no two rows line up.
            let side = (k as f32 * 0.618_034).fract() * 2.0 - 1.0;
            if (side.abs() > 0.45) != front {
                continue;
            }
            let y = mix(long * 0.13, top, t) + 0.25 * (own(1) - 0.5);
            let centre = Vec2::new(side * reach(t), y);
            // Its side branch, from lower down the stalk.
            let stalk = 0.035 - segment(q, Vec2::new(0.0, y - 0.35), centre).0;
            lay(&mut at, soft, stalk, RACEME_STALK, 0.2);
            let size = (1.0 - 0.3 * t) * (0.9 + 0.2 * own(0));
            let r = (q - centre) / size;
            let far = r.length();
            if far > 1.1 {
                continue;
            }
            let shade = 0.9 + 0.12 * own(2);
            if t > 0.86 {
                // A bud: a pale green knob.
                let c = mix3(scale3(color, shade), RACEME_STALK, 0.45);
                lay(&mut at, soft, (0.26 - far) * size, c, 0.45);
                continue;
            }
            // Stamens, arched out and down past the petals.
            for a in 0..3 {
                let turn = (own(3) * 2.0 + a as f32 - 1.0) * 0.5 + side * 0.6;
                let end =
                    centre + Vec2::new(turn.sin(), -0.25 - 0.3 * turn.cos().abs()) * 0.78 * size;
                lay(
                    &mut at,
                    soft,
                    0.022 - segment(q, centre, end).0,
                    scale3(color, 0.93),
                    0.5,
                );
                lay(
                    &mut at,
                    soft,
                    0.035 - (q - end).length(),
                    CANDLE_ANTHER,
                    0.55,
                );
            }
            // Four or five frilled petals.
            let petals = if own(4) < 0.56 { 4.0 } else { 5.0 };
            let turn = r.y.atan2(r.x) + own(5) * std::f32::consts::TAU;
            let lobe = 0.36 + 0.1 * (turn * petals).cos() + 0.025 * (turn * petals * 3.0).cos();
            let fold = 0.92 + 0.08 * (turn * petals).cos();
            let white = scale3(
                color,
                shade * fold * mix(0.9, 1.03, smoothstep(0.1, 0.4, far)),
            );
            // The blotch: yellow on the flowers that opened last, higher up.
            let aged = smoothstep(0.75, 0.35, t + 0.3 * (own(6) - 0.5));
            let spot = mix3(CANDLE_FRESH, blotch, aged);
            let c = mix3(white, spot, 0.9 * smoothstep(0.17, 0.07, far));
            lay(
                &mut at,
                soft,
                (lobe - far) * size,
                c,
                0.6 + 0.2 * (1.0 - far),
            );
        }
    }
    at
}

/// How wide the picture of a bunch of pods is, in widths of one pod.
pub(crate) const PODS_WIDE: f32 = 7.0;
/// How long it is, in lengths of one pod.
pub(crate) const PODS_LONG: f32 = 1.35;
/// The dry stalk that a bunch of pods hangs from.
const POD_STALK: Rgb = [0.36, 0.27, 0.18];

/// A bunch of `count` flat pods, each `long` times as long as it is wide, hanging from
/// what was the stalk of the raceme, which starts at the middle of the picture's top
/// edge: they leave it one after the other, to both sides, and hang apart. A pod runs
/// out to a point, its seeds show as a row of low bumps, and a seam of `blush` runs
/// along its upper edge.
fn pods(color: Rgb, blush: Rgb, (count, long): (u32, f32), uv: Vec2, texel: f32) -> Texel {
    // In widths of a pod, from the top of the bunch down.
    let tall = long * PODS_LONG;
    let q = Vec2::new((uv.x - 0.5) * PODS_WIDE, uv.y * tall);
    let soft = texel * tall.max(PODS_WIDE) * 0.6;
    let mut at = Texel {
        color,
        alpha: 0.0,
        height: 0.0,
    };
    let n = count.max(1);
    let stalk = long * (PODS_LONG - 1.0);
    let bend = |y: f32| 0.25 * (y / stalk * 2.6).sin();
    if q.y < stalk {
        lay(
            &mut at,
            soft,
            0.07 - (q.x - bend(q.y)).abs(),
            POD_STALK,
            0.2,
        );
    }
    // The lowest lies before the rest.
    for k in 0..n {
        let own = |s: u32| noise(Vec2::new(k as f32, 13.0), (64, 64), 1423 + s);
        let t = (k as f32 + 0.5) / n as f32;
        let length = long * (0.7 + 0.29 * own(2));
        // They hang apart as far as the picture has room for.
        let reach = ((PODS_WIDE * 0.5 - 0.7) / length).min(0.6);
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        // The pairs lean out by turns, the first the least.
        let pairs = n.div_ceil(2) as f32;
        let lean = side * reach * (0.2 + 0.8 * ((k / 2) as f32 + 0.2 + 0.6 * own(0)) / pairs);
        let y = stalk * (0.12 + 0.88 * t);
        let from = Vec2::new(bend(y), y);
        let way = Vec2::new(lean, (1.0 - lean * lean).sqrt());
        let (d, s) = segment(q, from, from + way * length);
        // A short stalk, the pod at its full width, then a point.
        let half = 0.5 * smoothstep(0.04, 0.16, s).min(smoothstep(1.0, 0.9, s).sqrt());
        let half = half.max(0.05 * smoothstep(1.0, 0.97, s));
        if d > half + 2.0 * soft {
            continue;
        }
        // -1 on the edge away from the seam, 1 on the seam.
        let rel = q - from;
        let across = (way.x * rel.y - way.y * rel.x) / half.max(0.05);
        let cloud = fbm(
            Vec2::new(s * long * 0.3, across * 0.5 + k as f32),
            (16, 8),
            3,
            1427,
        );
        // Four to eight seeds to a pod.
        let seeds = 5.0 + (3.0 * own(3)).floor();
        let seed = (0.5 - ((s * 0.84 + 0.02) * seeds).fract()).abs() * 2.0;
        let swell = smoothstep(0.15, 0.85, 1.0 - seed) * smoothstep(0.75, 0.2, across.abs());
        let body = smoothstep(0.1, 0.2, s);
        let round = (1.0 - across * across).max(0.0).sqrt();
        let mut c = scale3(
            color,
            (0.72 + 0.4 * cloud) * (0.86 + 0.34 * swell) * (0.7 + 0.3 * round),
        );
        c = mix3(c, blush, 0.75 * smoothstep(0.55, 0.85, across) * body);
        c = mix3(POD_STALK, c, body);
        // Each is a little darker or lighter than the next.
        let c = scale3(c, 0.84 + 0.3 * own(4));
        lay(&mut at, soft, half - d, c, 0.3 + 0.3 * round + 0.25 * swell);
    }
    at
}

/// The tinge of a currant's flower buds and petals.
const BUD_PINK: Rgb = [0.62, 0.36, 0.26];
/// What is left of the flower at a berry's end.
const BERRY_STAR: Rgb = [0.16, 0.08, 0.05];

fn centre(color: Rgb, uv: Vec2) -> Texel {
    let p = uv - Vec2::splat(0.5);
    let r = p.length() * 2.0;
    let theta = p.y.atan2(p.x);
    // Seeds packed in crossing spirals.
    let a = ((theta * 8.0 + r * 18.0).sin() * (theta * 13.0 - r * 18.0).sin()).abs();
    let bump = a.powf(0.6);
    let c = scale3(
        color,
        mix(0.55, 1.0, smoothstep(0.1, 0.9, r)) * (0.75 + 0.4 * bump),
    );
    Texel {
        color: c,
        alpha: 1.0,
        height: bump,
    }
}

/// Where on a surface its glow sits. Each kind of texture draws the patterns it has a
/// shape for and falls back to the nearest one for the rest: bark has no outline, so
/// its edges are its cracks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlowPattern {
    /// No glow.
    #[default]
    Off,
    /// The whole surface, evenly.
    Whole,
    /// Leaf veins, the rib of a blade, lines along a petal, the furrows of bark.
    Veins,
    /// The outline of a leaf or petal.
    Edges,
    /// Scattered dots.
    Spots,
    /// The low places of bark: furrows, marks, the gaps between plates and rings.
    Cracks,
    /// Fading in towards the tip of a leaf, blade or petal.
    Tip,
}

impl GlowPattern {
    pub const ALL: [GlowPattern; 7] = [
        GlowPattern::Off,
        GlowPattern::Whole,
        GlowPattern::Veins,
        GlowPattern::Edges,
        GlowPattern::Spots,
        GlowPattern::Cracks,
        GlowPattern::Tip,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GlowPattern::Off => "Off",
            GlowPattern::Whole => "Whole",
            GlowPattern::Veins => "Veins",
            GlowPattern::Edges => "Edges",
            GlowPattern::Spots => "Spots",
            GlowPattern::Cracks => "Cracks",
            GlowPattern::Tip => "Tip",
        }
    }

    /// Whether the pattern needs a picture; the others are one value everywhere.
    pub fn has_map(self) -> bool {
        !matches!(self, GlowPattern::Off | GlowPattern::Whole)
    }
}

/// The glow map of a texture: how much of the material's glow each texel gives off, as a
/// grey sRGB image the size of the colour texture. `None` for the patterns that are the
/// same everywhere.
///
/// It is drawn apart from [`render`] so that a plant without glow costs nothing and
/// renders exactly what it did before glow existed.
pub fn render_glow(
    spec: &TextureSpec,
    paint: &Paint,
    pattern: GlowPattern,
    size: u32,
) -> Option<Vec<u8>> {
    if !pattern.has_map() {
        return None;
    }
    let size = size.clamp(16, 2048);
    let inv = 1.0 / size as f32;
    let mut out = vec![255u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let uv = Vec2::new((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv);
            let glow = glow_at(spec, paint.cells, pattern, uv, inv).clamp(0.0, 1.0);
            // Stored in sRGB, as glTF reads emission textures.
            let encoded = |glow: f32| {
                let glow = glow.clamp(0.0, 1.0);
                let encoded = if glow <= 0.003_130_8 {
                    glow * 12.92
                } else {
                    1.055 * glow.powf(1.0 / 2.4) - 0.055
                };
                (encoded * 255.0 + 0.5) as u8
            };
            let i = ((y * size + x) * 4) as usize;
            match glass(spec, paint, pattern, uv, inv) {
                // Light through the cells takes their colour; the veins stay white.
                Some(cells) => {
                    for (k, cell) in cells.into_iter().enumerate() {
                        out[i + k] = encoded(glow.max(cell));
                    }
                }
                None => out[i..i + 3].fill(encoded(glow)),
            }
        }
    }
    Some(out)
}

/// The light that comes through the cells of a membrane leaf with lit veins: each cell in
/// its own colour, some brighter than others, like stained glass. `None` for every other
/// texture, whose glow has no colour of its own.
fn glass(
    spec: &TextureSpec,
    paint: &Paint,
    pattern: GlowPattern,
    uv: Vec2,
    texel: f32,
) -> Option<Rgb> {
    let TextureSpec::Leaf { shape, spray, .. } = *spec else {
        return None;
    };
    if paint.cells <= 0.0 || !matches!(pattern, GlowPattern::Veins | GlowPattern::Cracks) {
        return None;
    }
    let (d, _, own) = leaf_lines(shape, spray, paint.cells, uv);
    let inside = smoothstep(-texel, texel, d);
    // Deeper than the leaf's own colour, as glass is with light behind it.
    let color = shade(spec, paint, uv, texel)
        .color
        .map(|c| c.max(0.0).powf(1.5));
    let peak = color[0].max(color[1]).max(color[2]).max(0.02);
    let light = inside * (0.1 + 0.3 * own.unwrap_or(0.5));
    Some(scale3(color, light / peak))
}

/// Round dots of several sizes, about half of `cells` × `cells` of them; tiles.
fn dots(uv: Vec2, cells: i32, seed: u32) -> f32 {
    let p = uv * cells as f32;
    let cell = p.floor();
    let mut best = 0.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + Vec2::new(dx as f32, dy as f32);
            let h = |k: u32| noise(c, (cells, cells), seed + k);
            if h(0) < 0.45 {
                continue;
            }
            let centre = c + Vec2::new(0.3 + 0.4 * h(1), 0.3 + 0.4 * h(2));
            let radius = 0.14 + 0.2 * h(3);
            let d = (p - centre).length();
            best = best.max(1.0 - smoothstep(radius * 0.35, radius, d));
        }
    }
    best
}

fn glow_at(spec: &TextureSpec, cells: f32, pattern: GlowPattern, uv: Vec2, texel: f32) -> f32 {
    use GlowPattern::*;
    match *spec {
        // Cards and cut faces don't glow.
        TextureSpec::Cards(_)
        | TextureSpec::Voxels(_)
        | TextureSpec::EndGrain { .. }
        | TextureSpec::Deadwood { .. } => 0.0,
        // Nothing is drawn on it: it glows all over or not at all.
        TextureSpec::Lacquer { .. }
        | TextureSpec::Tinsel { .. }
        | TextureSpec::Glass { .. }
        | TextureSpec::Snow { .. } => 1.0,
        TextureSpec::Bark {
            style, color, seed, ..
        } => match pattern {
            Spots => dots(uv, 7, seed + 53),
            _ => {
                // The lowest seventh or so of each style's heights: its furrows.
                let (low, high) = match style {
                    BarkStyle::Furrowed => (0.36, 0.5),
                    BarkStyle::Smooth => (0.175, 0.205),
                    BarkStyle::Birch | BarkStyle::BirchFoot => (0.3, 0.7),
                    BarkStyle::Ringed => (0.2, 0.42),
                    BarkStyle::Scaly => (0.1, 0.4),
                    BarkStyle::Scales => (0.12, 0.42),
                    BarkStyle::Striped => (0.2, 0.45),
                    BarkStyle::Crystal => (0.1, 0.4),
                    BarkStyle::Spiral => (0.04, 0.2),
                    BarkStyle::Fluted => (0.12, 0.3),
                    BarkStyle::Wrinkled => (0.62, 0.78),
                    BarkStyle::Plated => (0.1, 0.4),
                    BarkStyle::Netted => (0.1, 0.4),
                    BarkStyle::Ridged => (0.1, 0.4),
                    BarkStyle::Checked => (0.1, 0.4),
                    BarkStyle::Flaked => (0.1, 0.4),
                    BarkStyle::Corky => (0.1, 0.4),
                    BarkStyle::Stringy => (0.1, 0.4),
                    BarkStyle::Sinewy => (0.1, 0.4),
                    BarkStyle::Cobbled => (0.1, 0.45),
                    BarkStyle::Warted => (0.4, 0.56),
                    BarkStyle::Papery => (0.26, 0.42),
                    BarkStyle::Angled => (0.12, 0.3),
                    // The skin between its ridges is smooth, so only the dips in it.
                    BarkStyle::Winged => (0.19, 0.208),
                    BarkStyle::Lenticelled => (0.175, 0.205),
                    BarkStyle::Roped => (0.1, 0.4),
                    BarkStyle::Cleft => (0.1, 0.4),
                    BarkStyle::Braided => (0.1, 0.4),
                    // Below the bare skin, which is no crack.
                    BarkStyle::Crusted => (0.1, 0.22),
                    BarkStyle::Shaggy => (0.06, 0.26),
                    // The rough patches and the dips, not the mouths of the welts.
                    BarkStyle::Welted => (0.4, 0.48),
                };
                1.0 - smoothstep(low, high, bark(style, color, seed, 0.0, uv).height)
            }
        },
        TextureSpec::Leaf { shape, spray, .. } => {
            let p = Vec2::new(uv.x * 2.0 - 1.0, 1.0 - uv.y);
            let (d, vein, _) = leaf_lines(shape, spray, cells, uv);
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    // Wider than the drawn vein, with a faint light in the blade between.
                    Veins | Cracks => 0.04 + 0.96 * (1.0 - smoothstep(0.002, 0.009, vein)),
                    Edges => 1.0 - smoothstep(0.0, 0.035, d),
                    Spots => dots(uv, 9, 71),
                    _ => smoothstep(0.3, 0.95, p.y),
                }
        }
        TextureSpec::Blade { .. } => {
            let u = (uv.x * 2.0).fract();
            let across = (u - 0.5).abs();
            match pattern {
                Veins | Cracks => 1.0 - smoothstep(0.02, 0.14, across),
                Edges => smoothstep(0.3, 0.48, across),
                Spots => dots(Vec2::new(uv.x * 2.0, uv.y), 8, 83),
                _ => smoothstep(0.35, 1.0, 1.0 - uv.y),
            }
        }
        TextureSpec::Petal { pointed, .. } => {
            let x = uv.x * 2.0 - 1.0;
            let s = 1.0 - uv.y;
            let tip_power = mix(0.28, 1.1, pointed.clamp(0.0, 1.0));
            let raw = s.powf(0.5) * (1.0 - s).powf(tip_power);
            let peak_s = 0.5 / (0.5 + tip_power);
            let peak = peak_s.powf(0.5) * (1.0 - peak_s).powf(tip_power);
            let hw = (0.96 * raw / peak.max(1e-4)).max(0.2 * (1.0 - s));
            let d = (hw - x.abs()) * 0.5;
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    Veins | Cracks => {
                        // Lines that fan out from the foot and follow the outline.
                        let k = x / hw.max(0.08) * 3.5;
                        let line = (k - k.round()).abs() * hw.max(0.08) / 3.5;
                        0.05 + 0.95 * (1.0 - smoothstep(0.006, 0.03, line))
                    }
                    Edges => 1.0 - smoothstep(0.0, 0.04, d),
                    Spots => dots(uv, 7, 97),
                    _ => smoothstep(0.3, 0.95, s),
                }
        }
        TextureSpec::Blossom {
            color,
            centre,
            petals,
            notch,
            florets: 0..=1,
            ..
        } if notch > 0.0 => {
            // Its ring of stamens stands out of the petals.
            let at = open_rose(color, centre, petals, notch, uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Blossom {
            color,
            centre,
            petals,
            florets,
            notch,
            blush,
        } if florets > 1 => {
            // The blossoms' own relief: their hearts stand out of them.
            let at = corymb(color, centre, petals, florets, (notch, blush), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Blossom { petals, .. } => {
            let p = uv - Vec2::splat(0.5);
            let r = p.length();
            let theta = p.y.atan2(p.x);
            let n = petals.clamp(3, 12) as f32;
            let lobe = (theta * n * 0.5).cos().abs();
            let d = 0.47 * (0.3 + 0.7 * lobe.powf(0.45)) - r;
            let inside = smoothstep(-texel, texel, d);
            inside
                * match pattern {
                    Veins | Cracks => {
                        // The middle of every petal, and the heart they meet in.
                        let step = std::f32::consts::TAU / n;
                        let middle = (theta / step).round() * step;
                        let line = (r * (theta - middle).sin()).abs();
                        let heart = 1.0 - smoothstep(0.05, 0.09, r);
                        (1.0 - smoothstep(0.004, 0.02, line)).max(heart)
                    }
                    Edges => 1.0 - smoothstep(0.0, 0.035, d),
                    Spots => dots(uv, 8, 103),
                    _ => smoothstep(0.1, 0.42, r),
                }
        }
        // The berries' own relief: they glow where they bulge.
        TextureSpec::Berries {
            color,
            blush,
            count,
        } => {
            let at = berries(color, blush, count, uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Strig {
            color,
            blush,
            count,
            long,
            petals,
        } => {
            let at = strig(color, blush, (count, long, petals), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Raceme {
            color,
            blotch,
            count,
            long,
        } => {
            let at = raceme(color, blotch, (count, long), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Candle {
            color,
            blotch,
            count,
            long,
        } => {
            let at = candle(color, blotch, (count, long), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Umbel {
            color,
            centre,
            petals,
            count,
            notch,
            blush,
        } => {
            let at = umbel(color, centre, (petals, count), (notch, blush), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Pods {
            color,
            blush,
            count,
            long,
        } => {
            let at = pods(color, blush, (count, long), uv, texel);
            at.alpha * at.height
        }
        TextureSpec::Drupes { color, blush } => drupes(color, blush, uv).height,
        TextureSpec::Capsules { color, blush } => capsules(color, blush, uv).height,
        TextureSpec::Cross { color, centre } => cross(color, centre, uv, texel).height,
        TextureSpec::Fruit { .. } | TextureSpec::Pome { .. } => match pattern {
            Spots | Veins | Cracks => dots(uv, 6, 109),
            // A fruit has no outline; its far end glows instead.
            _ => smoothstep(0.25, 0.95, uv.y),
        },
        TextureSpec::Centre { .. } => {
            let p = uv - Vec2::splat(0.5);
            let r = p.length() * 2.0;
            let theta = p.y.atan2(p.x);
            match pattern {
                Edges => smoothstep(0.6, 0.95, r),
                Tip => 1.0 - smoothstep(0.1, 0.9, r),
                _ => ((theta * 8.0 + r * 18.0).sin() * (theta * 13.0 - r * 18.0).sin())
                    .abs()
                    .powf(1.5),
            }
        }
    }
}

/// All mip levels of a square RGBA image, largest first, concatenated. Alpha is nudged
/// up on the smaller levels so cut-out foliage keeps its density in the distance.
pub fn mip_chain(rgba: &[u8], size: u32, masked: bool) -> (Vec<u8>, u32) {
    let mut out = rgba.to_vec();
    let mut level = rgba.to_vec();
    let mut s = size;
    let mut count = 1;
    while s > 1 {
        let half = s / 2;
        let mut next = vec![0u8; (half * half * 4) as usize];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at = |dx: u32, dy: u32| {
                        level[(((y * 2 + dy) * s + x * 2 + dx) * 4 + c) as usize] as u32
                    };
                    let mut v = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4;
                    if masked && c == 3 {
                        v = (v + v / 6).min(255);
                    }
                    next[((y * half + x) * 4 + c) as usize] = v as u8;
                }
            }
        }
        out.extend_from_slice(&next);
        level = next;
        s = half;
        count += 1;
    }
    (out, count)
}

/// The mip levels of a picture whose first levels are drawn ([`TextureData::levels`]):
/// `drawn` are those, the picture itself first, each half the size of the one before.
/// The levels under the last drawn are averaged from it as [`mip_chain`] does.
pub fn mip_chain_from(drawn: &[&[u8]], size: u32, masked: bool) -> (Vec<u8>, u32) {
    let Some((last, larger)) = drawn.split_last() else {
        return (Vec::new(), 0);
    };
    let mut out: Vec<u8> = larger.concat();
    let (rest, count) = mip_chain(last, size >> larger.len(), masked);
    out.extend_from_slice(&rest);
    (out, count + larger.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relief::{Cut, Relief};

    #[test]
    fn the_strokes_of_a_part_tell_all_that_those_of_its_cell_do() {
        for card in [comb_card(), rosette_card(), brush_card(), whorl_card()] {
            let mut rng = crate::rng::Rng::new(3);
            for _ in 0..40_000 {
                let q = Vec2::new((rng.f32() * 2.0 - 1.0) * card.half, rng.f32());
                let Some(few) = card.parts.at(q, card.half) else {
                    continue;
                };
                let all = card.listed(q);
                assert!(few.len() <= all.len());
                for texel in [1.0 / 512.0, 1.0 / 32.0] {
                    let of = |strokes| {
                        let hit = card_hit_among(card, strokes, q, texel);
                        let on = hit.on.map(|(s, t, side)| {
                            (std::ptr::from_ref(s), t.to_bits(), side.to_bits())
                        });
                        (hit.d.to_bits(), hit.twig.to_bits(), on)
                    };
                    assert_eq!(of(few), of(all), "at {q}");
                }
            }
        }
    }

    #[test]
    fn a_picture_is_the_same_on_one_thread_and_on_many() {
        for size in [ALONE, ALONE + 1, 100, 256] {
            let mut out = vec![Vec2::ZERO; (size * size) as usize];
            each_texel(&mut out, size, |uv| uv);
            for (i, &uv) in out.iter().enumerate() {
                let (x, y) = (i as u32 % size, i as u32 / size);
                let inv = 1.0 / size as f32;
                assert_eq!(
                    uv,
                    Vec2::new((x as f32 + 0.5) * inv, (y as f32 + 0.5) * inv)
                );
            }
        }
    }

    /// The threads that a picture of 256 texels is drawn on now.
    fn drawn_on() -> std::collections::HashSet<std::thread::ThreadId> {
        let mut out = vec![None; 256 * 256];
        each_texel(&mut out, 256, |_| Some(std::thread::current().id()));
        out.into_iter().flatten().collect()
    }

    #[test]
    fn a_picture_is_drawn_on_no_more_threads_than_allowed() {
        let own = std::collections::HashSet::from([std::thread::current().id()]);
        // None at all is no way to draw a picture: the calling thread always does.
        for few in [0, 1] {
            assert_eq!(on_threads(few, drawn_on), own);
        }
        assert!(on_threads(2, drawn_on).len() <= 2);
        on_threads(1, || {
            on_threads(2, drawn_on);
            assert_eq!(drawn_on(), own, "the inner number stayed");
        });
        assert_eq!(THREADS.get(), usize::MAX);
        let failed = std::panic::catch_unwind(|| on_threads(1, || panic!("on purpose")));
        assert!(failed.is_err());
        assert_eq!(THREADS.get(), usize::MAX, "a panic left the number behind");
    }

    #[test]
    fn a_currant_leafs_underside_shows_its_veins() {
        let leaf = |shape, spray| TextureSpec::Leaf {
            shape,
            color: [0.2, 0.4, 0.12],
            accent: [0.4, 0.5, 0.2],
            spray,
        };
        let size = 256;
        let data = render(&leaf(LeafShape::Palmate, 1), size);
        let texel = |u: f32, v: f32| {
            let i = ((v * size as f32) as u32 * size + (u * size as f32) as u32) as usize * 4;
            (data.rgba[i + 3], data.normal[i + 3])
        };
        // A main vein is pale all along, and so is the stalk, which takes its colour there.
        let (foot, top) = LeafShape::Palmate.stalk_paint();
        for i in 0..=10 {
            let (alpha, vein) = texel(0.5, mix(foot, top, i as f32 / 10.0));
            assert!(
                alpha == 255 && vein > 240,
                "{alpha}, {vein} on the main vein"
            );
        }
        // Most of the blade is blade, with a net of thin dark lines in it.
        let alpha =
            |picture: &[u8]| -> Vec<u8> { picture.iter().skip(3).step_by(4).copied().collect() };
        let blade: Vec<u8> = std::iter::zip(alpha(&data.rgba), alpha(&data.normal))
            .filter_map(|(solid, veins)| (solid == 255).then_some(veins))
            .collect();
        let share = |from: u8, to: u8| {
            let within = blade.iter().filter(|n| (from..=to).contains(n)).count();
            within as f32 / blade.len() as f32
        };
        assert!(share(105, 150) > 0.4, "{:.2} is blade", share(105, 150));
        assert!(
            (0.04..0.3).contains(&share(0, 75)),
            "{:.2} is net",
            share(0, 75)
        );
        assert!(
            (0.04..0.3).contains(&share(190, 255)),
            "{:.2} is veins",
            share(190, 255)
        );
        // Every other picture's normal map is opaque.
        for (shape, spray) in [(LeafShape::Palmate, 8), (LeafShape::Maple, 1)] {
            let data = render(&leaf(shape, spray), 64);
            assert!(alpha(&data.normal).iter().all(|a| *a == 255));
        }
    }

    /// The underside of a single compound leaf is that leaf's own: the stalk and the
    /// midribs stand out on it, and nothing does off the veins. A card of several such
    /// leaves shows no underside, and is not as pale as a leaf that does.
    #[test]
    fn a_compound_leafs_underside_is_its_own() {
        for shape in LeafShape::COMPOUND {
            let leaf = |spray| TextureSpec::Leaf {
                shape,
                color: [0.2, 0.4, 0.12],
                accent: [0.4, 0.5, 0.2],
                spray,
            };
            let aspect = shape.aspect();
            let own = |q: Vec2| match shape {
                LeafShape::PinnatePointed => compound(q, aspect, &ASH),
                LeafShape::PinnateNarrow => compound(q, aspect, &ROWAN),
                LeafShape::PinnateRound => compound(q, aspect, &ROBINIA),
                _ => palmate(q, aspect),
            };
            assert!(leaf(1).veined_below(), "{shape:?}");
            let size = 256;
            let data = render(&leaf(1), size);
            let mut ribs = 0;
            for y in 0..size {
                for x in 0..size {
                    let (u, v) = (
                        (x as f32 + 0.5) / size as f32,
                        (y as f32 + 0.5) / size as f32,
                    );
                    let (d, vein) = own(Vec2::new((u - 0.5) * aspect, 1.0 - v));
                    let below = data.normal[((y * size + x) * 4 + 3) as usize];
                    if d > 0.006 && vein < 0.001 {
                        ribs += 1;
                        assert!(below > 200, "{shape:?}: {below} on a rib at {u:.2}, {v:.2}");
                    }
                    if vein > 0.015 {
                        assert!(
                            below < 175,
                            "{shape:?}: {below} off the veins at {u:.2}, {v:.2}"
                        );
                    }
                }
            }
            assert!(ribs > 50, "{shape:?}: {ribs} texels of rib");
            assert!(!leaf(2).veined_below(), "{shape:?}");
            assert_eq!(leaf(2).pale_below(), 0.16, "{shape:?}");
        }
    }

    #[test]
    fn a_single_currant_leaf_lies_within_its_outline() {
        let outline = LeafShape::Palmate.outline();
        let aspect = LeafShape::Palmate.aspect();
        let relief = Relief::of(LeafShape::Palmate, aspect, Cut::Full);
        let width = |up: f32| {
            outline
                .windows(2)
                .find(|w| (w[0].0..=w[1].0).contains(&up))
                .map_or(0.0, |w| {
                    w[0].1 + (w[1].1 - w[0].1) * (up - w[0].0) / (w[1].0 - w[0].0)
                })
        };
        for i in 0..200 {
            for j in 0..200 {
                let (u, up) = ((i as f32 + 0.5) / 200.0, (j as f32 + 0.5) / 200.0);
                let side = (u * 2.0 - 1.0).abs();
                let at = laid_spray(LeafShape::Palmate, 1, Vec2::new(u * 2.0 - 1.0, up));
                if at.is_none_or(|at| at.d < 0.0) {
                    continue;
                }
                assert!(
                    side <= width(up) + 0.03,
                    "the leaf shows at {side:.2} of the card's half width, {up:.2} up"
                );
                let off = Vec2::new((u - 0.5) * LeafShape::Palmate.aspect(), up - CURRANT_FOOT);
                assert!(
                    relief.within(off, 0.013),
                    "the leaf shows at {off}, beside its mesh"
                );
            }
        }
    }

    /// A horse chestnut's leaf shows nowhere beyond its outline, which the planner
    /// goes by, nor beside its mesh, which would cut it off. The stalk below the hub
    /// has a mesh of its own.
    #[test]
    fn a_single_palmate_leaf_lies_within_its_outline() {
        let shape = LeafShape::PalmateCompound;
        let (outline, aspect) = (shape.outline(), shape.aspect());
        let relief = Relief::of(shape, aspect, Cut::Full);
        let width = |up: f32| {
            outline
                .windows(2)
                .find(|w| (w[0].0..=w[1].0).contains(&up))
                .map_or(0.0, |w| {
                    w[0].1 + (w[1].1 - w[0].1) * (up - w[0].0) / (w[1].0 - w[0].0)
                })
        };
        let mut shown = 0;
        for i in 0..400 {
            for j in 0..400 {
                let (u, up) = ((i as f32 + 0.5) / 400.0, (j as f32 + 0.5) / 400.0);
                let at = Vec2::new((u - 0.5) * aspect, up);
                if palmate(at, aspect).0 < 0.0 {
                    continue;
                }
                shown += 1;
                let side = (u * 2.0 - 1.0).abs();
                assert!(
                    side <= width(up) + 0.03,
                    "the leaf shows at {side:.2} of the card's half width, {up:.2} up"
                );
                let off = at - Vec2::new(0.0, PALM_HUB);
                assert!(
                    off.y < 0.0 && off.x.abs() < 0.012 || relief.within(off, 0.013),
                    "the leaf shows at {off} from its hub, beside its mesh"
                );
            }
        }
        // Seven broad leaflets cover about half of the card.
        let share = shown as f32 / 160_000.0;
        assert!((0.42..0.6).contains(&share), "the leaf covers {share:.2}");
    }

    #[test]
    fn a_single_feather_leaf_lies_within_its_outline() {
        for (shape, leaflets) in [
            (LeafShape::PinnatePointed, &ASH),
            (LeafShape::PinnateNarrow, &ROWAN),
            (LeafShape::PinnateRound, &ROBINIA),
        ] {
            let outline = shape.outline();
            let aspect = shape.aspect();
            let relief = Relief::of(shape, aspect, Cut::Full);
            let width = |up: f32| {
                outline
                    .windows(2)
                    .find(|w| (w[0].0..=w[1].0).contains(&up))
                    .map_or(0.0, |w| {
                        w[0].1 + (w[1].1 - w[0].1) * (up - w[0].0) / (w[1].0 - w[0].0)
                    })
            };
            let mut shown = 0;
            for i in 0..200 {
                for j in 0..200 {
                    let (u, up) = ((i as f32 + 0.5) / 200.0, (j as f32 + 0.5) / 200.0);
                    let side = (u * 2.0 - 1.0).abs();
                    let (d, _) = compound(Vec2::new((u - 0.5) * aspect, up), aspect, leaflets);
                    if d < 0.0 {
                        continue;
                    }
                    shown += 1;
                    assert!(
                        side <= width(up) + 0.03,
                        "{shape:?}: the leaf shows at {side:.2} of the card's half width, \
                         {up:.2} up"
                    );
                    // The card's foot is a point, where the stalk of the mesh ends.
                    let off = Vec2::new((u - 0.5) * aspect, up);
                    assert!(
                        up < 0.03 || relief.within(off, 0.013),
                        "{shape:?}: the leaf shows at {off}, beside its mesh"
                    );
                }
            }
            assert!(
                shown > 4000,
                "{shape:?}: the leaf covers {shown} of 40 000 points"
            );
        }
    }

    /// The colour of a tuft texel halfway along needle `i`.
    fn on_needle(i: u32, color: Rgb, accent: Rgb) -> Rgb {
        let aspect = LeafShape::Tuft.aspect();
        let (tip, _) = tuft_needle(i, aspect);
        let q = TUFT_ROOT.lerp(tip, 0.5);
        let uv = Vec2::new((q.x / (aspect * 0.5) + 1.0) * 0.5, 1.0 - q.y);
        tuft_texel(color, accent, 0.0, uv, 0.001).color
    }

    #[test]
    fn a_tufts_young_needles_are_greener_and_withered_ones_stay_brown() {
        let age = |i: u32| tuft_needle(i, LeafShape::Tuft.aspect()).1;
        let by_age = |a: &u32, b: &u32| age(*a).total_cmp(&age(*b));
        let middle = (0..TUFT_NEEDLES).min_by(by_age).unwrap();
        let side = (0..TUFT_NEEDLES).max_by(by_age).unwrap();
        assert!(age(middle) < 0.1 && age(side) > 0.9);
        // A green tuft: the young needles are brighter and greener.
        let (green, accent) = ([0.2, 0.33, 0.27], [0.3, 0.42, 0.33]);
        let (young, old) = (
            on_needle(middle, green, accent),
            on_needle(side, green, accent),
        );
        let vivid = |c: Rgb| c[1] - c[0].max(c[2]);
        assert!(
            vivid(young) > vivid(old) + 0.03,
            "{young:?} against {old:?}"
        );
        assert!(young[1] > old[1]);
        // A withered tuft gets no green in it.
        let (rust, edge) = ([0.48, 0.3, 0.14], [0.56, 0.4, 0.18]);
        for i in [middle, side] {
            let c = on_needle(i, rust, edge);
            assert!(c[0] > c[1] && c[1] > c[2], "needle {i}: {c:?}");
        }
    }

    /// The colour of the fir's card at point `q` of it.
    fn on_comb(q: Vec2, color: Rgb, accent: Rgb) -> Texel {
        let half = LeafShape::Comb.aspect() * 0.5;
        let uv = Vec2::new((q.x / half + 1.0) * 0.5, 1.0 - q.y);
        comb_texel(color, accent, 0.0, uv, 0.0005)
    }

    #[test]
    fn a_firs_card_is_needles_on_twigs_inside_the_card() {
        let card = comb_card();
        let half = LeafShape::Comb.aspect() * 0.5;
        let (mut twigs, mut needles, mut buds) = (0, 0, 0);
        for s in &card.strokes {
            for p in [s.a, s.b] {
                assert!(
                    p.x.abs() <= half && (0.0..=1.0).contains(&p.y),
                    "a stroke leaves the card at {p}"
                );
            }
            let mm = (s.b - s.a).length() / COMB_MM;
            match s.part {
                CombPart::Twig => twigs += 1,
                CombPart::Bud => buds += 1,
                // Published: 15 to 30 mm, shorter in the upper rank.
                CombPart::Lower => {
                    needles += 1;
                    assert!((3.0..23.0).contains(&mm), "a needle of {mm} mm");
                }
                CombPart::Upper => assert!((2.0..13.0).contains(&mm), "an upper needle of {mm} mm"),
            }
        }
        // Five years of leading shoot, and side shoots that fork every year: tens of
        // shoots, each ending in a bud, and thousands of needles.
        assert!(
            twigs > 40 && buds > 15 && needles > 2000,
            "{twigs} {buds} {needles}"
        );
    }

    #[test]
    fn a_firs_young_needles_are_lighter_and_a_withered_card_stays_brown() {
        let (green, accent) = ([0.05, 0.15, 0.05], [0.22, 0.36, 0.14]);
        let (rust, edge) = ([0.48, 0.3, 0.14], [0.56, 0.4, 0.18]);
        let (mut young, mut old) = ((0.0, 0), (0.0, 0));
        for s in &comb_card().strokes {
            let q = s.a.lerp(s.b, 0.8);
            let withered = on_comb(q, rust, edge);
            if withered.alpha > 0.5 {
                let c = withered.color;
                assert!(c[0] > c[1] && c[1] > c[2], "{c:?} at {q}");
            }
            if s.part != CombPart::Lower {
                continue;
            }
            let live = on_comb(q, green, accent);
            let sum = if s.year == 0 {
                &mut young
            } else if s.year >= 3 {
                &mut old
            } else {
                continue;
            };
            *sum = (sum.0 + luma(live.color), sum.1 + 1);
        }
        let (young, old) = (young.0 / young.1 as f32, old.0 / old.1 as f32);
        assert!(young > old * 1.15, "{young} against {old}");
    }

    /// The larch's card at point `q` of it.
    fn on_rosettes(q: Vec2, color: Rgb, accent: Rgb) -> Texel {
        let half = LeafShape::Rosettes.aspect() * 0.5;
        let uv = Vec2::new((q.x / half + 1.0) * 0.5, 1.0 - q.y);
        rosette_texel(color, accent, 0.0, uv, 0.0005)
    }

    #[test]
    fn a_larchs_card_is_branchlets_of_rosettes_hung_from_its_foot() {
        let card = rosette_card();
        let half = LeafShape::Rosettes.aspect() * 0.5;
        let mm = |s: &CombStroke| (s.b - s.a).length() / ROSETTE_MM;
        let needle = |s: &&CombStroke| matches!(s.part, CombPart::Lower | CombPart::Upper);
        for s in &card.strokes {
            for p in [s.a, s.b] {
                assert!(
                    p.x.abs() <= half && (0.0..=1.0).contains(&p.y),
                    "a stroke leaves the card at {p}"
                );
            }
        }
        // Six branchlets leave the card's foot, which lies along the branch, where
        // `ROSETTE_STRINGS` says, and each ends in this year's long shoot and its bud.
        let mut feet: Vec<f32> = card
            .strokes
            .iter()
            .filter(|s| s.part == CombPart::Twig && s.a.y == 0.0)
            .map(|s| s.a.x)
            .collect();
        feet.sort_by(f32::total_cmp);
        assert_eq!(feet.len(), ROSETTE_STRINGS.len());
        for (x, (u, _)) in feet.iter().zip(ROSETTE_STRINGS) {
            assert!((x - (u * 2.0 - 1.0) * half).abs() < 1e-5, "a foot at {x}");
        }
        let buds = card
            .strokes
            .iter()
            .filter(|s| s.part == CombPart::Bud && s.year == 0)
            .count();
        assert!(buds >= ROSETTE_STRINGS.len(), "{buds} end buds");
        // Wood of earlier years bears short shoots, each a knob with its rosette.
        // Published: 30 to 40 needles of 23 to 35 mm. The card's are that long where
        // they lie in its plane and shorter where they point at the eye.
        let knobs = card
            .strokes
            .iter()
            .filter(|s| s.part == CombPart::Bud && s.year > 0)
            .count();
        let rosette: Vec<f32> = card
            .strokes
            .iter()
            .filter(needle)
            .filter(|s| s.year > 0)
            .map(mm)
            .collect();
        let each = rosette.len() as f32 / knobs as f32;
        assert!(
            knobs > 100 && (28.0..38.0).contains(&each),
            "{knobs} rosettes of {each:.1} needles"
        );
        let longest = rosette.iter().copied().fold(0.0, f32::max);
        let full = rosette.iter().filter(|&&l| l > 14.0).count();
        assert!(
            (26.0..28.5).contains(&longest) && full * 10 > rosette.len() * 9,
            "the longest needle is {longest:.1} mm, {full} of {} over 14 mm",
            rosette.len()
        );
        // A long shoot's needles stand singly along it and are shorter.
        let single: Vec<f32> = card
            .strokes
            .iter()
            .filter(needle)
            .filter(|s| s.year == 0)
            .map(mm)
            .collect();
        let longest = single.iter().copied().fold(0.0, f32::max);
        assert!(
            single.len() > 300 && longest < 27.0,
            "{} single needles, the longest {longest:.1} mm",
            single.len()
        );
        // The first branchlet has the card's first `ROSETTE_CLEAR` to itself: a
        // tree's whips are cut from there, and nothing of a neighbour may show in
        // them. Whatever reaches into that strip starts on that branchlet.
        let clear = (2.0 * ROSETTE_CLEAR - 1.0) * half;
        let axis = (2.0 * ROSETTE_STRINGS[0].0 - 1.0) * half;
        let mut inside = 0;
        for s in &card.strokes {
            if s.a.x.min(s.b.x) < clear {
                inside += 1;
                assert!(
                    (s.a.x - axis).abs() < 7.0 * ROSETTE_MM,
                    "a stroke from {} reaches the first branchlet's strip",
                    s.a
                );
            }
        }
        assert!(inside > 500, "{inside} strokes in the strip");
    }

    #[test]
    fn a_larchs_long_shoots_are_the_lightest_and_a_withered_card_stays_brown() {
        let (green, accent) = ([0.56, 0.66, 0.24], [0.72, 0.8, 0.36]);
        let (rust, edge) = ([0.48, 0.3, 0.14], [0.56, 0.4, 0.18]);
        let (mut young, mut old) = ((0.0, 0), (0.0, 0));
        let (mut straw, mut grey) = ((0.0, 0), (0.0, 0));
        for s in &rosette_card().strokes {
            let q = s.a.lerp(s.b, 0.8);
            let withered = on_rosettes(q, rust, edge);
            if withered.alpha > 0.5 {
                let c = withered.color;
                assert!(c[0] > c[1] && c[1] > c[2], "{c:?} at {q}");
            }
            let live = on_rosettes(q, green, accent);
            if live.alpha < 0.5 {
                continue;
            }
            let sum = match (s.part, s.year) {
                (CombPart::Lower | CombPart::Upper, 0) => &mut young,
                (CombPart::Lower | CombPart::Upper, 2..) => &mut old,
                // The wood shows where no needle lies over it: a texel that is not
                // green.
                (CombPart::Twig, year) if live.color[0] > live.color[1] => {
                    if year == 0 {
                        &mut straw
                    } else if year >= 2 {
                        &mut grey
                    } else {
                        continue;
                    }
                }
                _ => continue,
            };
            *sum = (sum.0 + luma(live.color), sum.1 + 1);
        }
        let mean = |(sum, count): (f32, i32)| sum / count as f32;
        assert!(young.1 > 300 && old.1 > 3000, "{} and {}", young.1, old.1);
        let (young, old) = (mean(young), mean(old));
        assert!(young > old * 1.05, "{young} against {old}");
        // This year's twig is straw yellow, older wood grey-brown.
        assert!(straw.1 > 0 && grey.1 > 3, "{} and {}", straw.1, grey.1);
        let (straw, grey) = (mean(straw), mean(grey));
        assert!(straw > grey * 1.5, "{straw} against {grey}");
    }

    /// The Douglas fir's card at point `q` of it.
    fn on_brush(q: Vec2, color: Rgb, accent: Rgb) -> Texel {
        let half = LeafShape::Brush.aspect() * 0.5;
        let uv = Vec2::new((q.x / half + 1.0) * 0.5, 1.0 - q.y);
        brush_texel(color, accent, 0.0, uv, 0.0005)
    }

    #[test]
    fn a_douglas_firs_card_is_needles_all_round_twigs_that_end_in_pointed_buds() {
        let card = brush_card();
        let half = LeafShape::Brush.aspect() * 0.5;
        let (mut twigs, mut buds) = (0, 0);
        // The shortest and longest of the needles beside a twig, of those over it and
        // of the buds, in millimetres.
        let mut spans = [(f32::MAX, 0.0f32); 3];
        let mut counts = [0; 3];
        for s in &card.strokes {
            for p in [s.a, s.b] {
                assert!(
                    p.x.abs() <= half && (0.0..=1.0).contains(&p.y),
                    "a stroke leaves the card at {p}"
                );
            }
            let mm = (s.b - s.a).length() / BRUSH_MM;
            let k = match s.part {
                CombPart::Twig => {
                    twigs += 1;
                    continue;
                }
                CombPart::Lower => 0,
                CombPart::Upper => 1,
                CombPart::Bud => {
                    buds += 1;
                    2
                }
            };
            spans[k] = (spans[k].0.min(mm), spans[k].1.max(mm));
            counts[k] += 1;
        }
        // Published: needles of 15 to 30 mm, buds of 4 to 10. Those at the foot of a
        // year's growth are shorter, and the needles over the twig point at the eye
        // and show shorter.
        let [beside, over, bud] = spans;
        assert!(
            beside.0 > 7.0 && beside.1 < 30.0 && beside.1 > 22.0,
            "needles beside a twig: {beside:?} mm"
        );
        assert!(
            over.0 > 3.0 && over.1 < beside.1,
            "needles over a twig: {over:?} mm"
        );
        assert!(bud.0 > 4.0 && bud.1 < 10.0, "buds: {bud:?} mm");
        // Four years of leading shoot and side shoots that fork every year: tens of
        // shoots, each ending in a bud, and thousands of needles.
        assert!(
            twigs > 40 && buds > 15 && counts[0] > 2000 && counts[1] > 500,
            "{twigs} {buds} {counts:?}"
        );
        // Its buds are drawn to a point; a fir's and a larch's are blunt.
        assert!(card.bud > 0.5 && comb_card().bud == 0.0 && rosette_card().bud == 0.0);
    }

    #[test]
    fn a_douglas_firs_young_needles_are_lighter_and_a_withered_card_stays_brown() {
        let (green, accent) = ([0.16, 0.32, 0.1], [0.36, 0.5, 0.2]);
        let (rust, edge) = ([0.48, 0.3, 0.14], [0.56, 0.4, 0.18]);
        let (mut young, mut old) = ((0.0, 0), (0.0, 0));
        for s in &brush_card().strokes {
            let q = s.a.lerp(s.b, 0.8);
            let withered = on_brush(q, rust, edge);
            if withered.alpha > 0.5 {
                let c = withered.color;
                assert!(c[0] > c[1] && c[1] > c[2], "{c:?} at {q}");
            }
            if s.part != CombPart::Lower {
                continue;
            }
            let live = on_brush(q, green, accent);
            let sum = if s.year == 0 {
                &mut young
            } else if s.year >= 3 {
                &mut old
            } else {
                continue;
            };
            *sum = (sum.0 + luma(live.color), sum.1 + 1);
        }
        let (young, old) = (young.0 / young.1 as f32, old.0 / old.1 as f32);
        assert!(young > old * 1.1, "{young} against {old}");
    }

    /// The juniper's card at point `q` of it.
    fn on_whorls(q: Vec2, color: Rgb, accent: Rgb) -> Texel {
        let half = LeafShape::Whorls.aspect() * 0.5;
        let uv = Vec2::new((q.x / half + 1.0) * 0.5, 1.0 - q.y);
        whorl_texel(color, accent, 0.0, uv, 0.0005)
    }

    #[test]
    fn a_junipers_card_is_whorls_of_three_needles_that_narrow_to_a_spine() {
        let card = whorl_card();
        let half = LeafShape::Whorls.aspect() * 0.5;
        let (mut twigs, mut needles) = (0, 0);
        // The twigs' length laid end to end and the longest needle, in millimetres.
        let (mut wood, mut longest) = (0.0f32, 0.0f32);
        for s in &card.strokes {
            for p in [s.a, s.b] {
                assert!(
                    p.x.abs() <= half && (0.0..=1.0).contains(&p.y),
                    "a stroke leaves the card at {p}"
                );
            }
            let mm = (s.b - s.a).length() / WHORL_MM;
            match s.part {
                CombPart::Twig => {
                    twigs += 1;
                    wood += mm;
                }
                CombPart::Bud => panic!("a juniper's shoot ends in needles, not a bud"),
                CombPart::Lower | CombPart::Upper => {
                    needles += 1;
                    longest = longest.max(mm);
                }
            }
        }
        // Published: needles of 8 to 20 mm, in whorls of three 5 to 10 mm apart. Old
        // wood has lost some, so the twig to a whorl of three is a little over the
        // 5 mm they are set at.
        assert!(
            (11.0..20.0).contains(&longest),
            "the longest needle: {longest} mm"
        );
        let pitch = wood / (needles as f32 / 3.0);
        assert!(
            (5.0..10.0).contains(&pitch),
            "{pitch} mm of twig to a whorl"
        );
        // Five years of a leading shoot whose side shoots fork again.
        assert!(
            twigs > 40 && needles > 1500,
            "{twigs} twigs, {needles} needles"
        );
        // A needle narrows from near its foot to a spine; a fir's keeps its width.
        assert!(card.tip == 1.0 && card.point < comb_card().point);
    }

    #[test]
    fn a_junipers_needles_show_a_band_of_wax_and_a_withered_card_stays_brown() {
        let (green, accent) = ([0.27, 0.36, 0.14], [0.53, 0.6, 0.36]);
        let (rust, edge) = ([0.48, 0.3, 0.14], [0.56, 0.4, 0.18]);
        // How blue against green a needle is down its middle and near its margin,
        // of the needles that show the face with the band.
        let (mut middle, mut margin) = ((0.0, 0), (0.0, 0));
        for s in &whorl_card().strokes {
            if s.part == CombPart::Twig || s.year >= WHORL_DEAD {
                continue;
            }
            let q = s.a.lerp(s.b, 0.5);
            let withered = on_whorls(q, rust, edge);
            if withered.alpha > 0.5 {
                assert!(
                    withered.color[0] > withered.color[1],
                    "green at {q} of a withered card: {:?}",
                    withered.color
                );
            }
            if s.band < 0.6 {
                continue;
            }
            let across = (s.b - s.a).normalize_or_zero().perp();
            for (sum, at) in [(&mut middle, q), (&mut margin, q + across * s.half * 0.6)] {
                let live = on_whorls(at, green, accent);
                if live.alpha > 0.9 {
                    *sum = (sum.0 + live.color[2] / live.color[1], sum.1 + 1);
                }
            }
        }
        assert!(
            middle.1 > 300 && margin.1 > 300,
            "{} and {} needles",
            middle.1,
            margin.1
        );
        let (middle, margin) = (middle.0 / middle.1 as f32, margin.0 / margin.1 as f32);
        assert!(middle > margin * 1.1, "{middle} against {margin}");
    }

    #[test]
    fn a_fine_pictures_smaller_levels_are_drawn_as_bands() {
        let card = TextureSpec::Leaf {
            shape: LeafShape::Comb,
            color: [0.05, 0.15, 0.05],
            accent: [0.22, 0.36, 0.14],
            spray: 1,
        };
        let texture = render(&card, 256);
        assert_eq!(texture.size, 512);
        let sizes: Vec<u32> = texture.levels.iter().map(|l| l.size).collect();
        assert_eq!(sizes, [256, 128, 64, 32]);
        // How much of a level is opaque, and how many times a row of it goes from
        // clear to opaque.
        let read = |rgba: &[u8], size: u32| {
            let opaque: Vec<bool> = rgba.chunks(4).map(|p| p[3] > 127).collect();
            let share = opaque.iter().filter(|&&o| o).count() as f32 / opaque.len() as f32;
            let starts: usize = opaque
                .chunks(size as usize)
                .map(|row| row.windows(2).filter(|w| !w[0] && w[1]).count())
                .sum();
            (share, starts as f32 / size as f32)
        };
        let (whole, _) = read(&texture.rgba, texture.size);
        let (averaged, _) = mip_chain(&texture.rgba, texture.size, true);
        let mut at = (texture.size * texture.size * 4) as usize;
        for level in &texture.levels {
            assert_eq!(level.rgba.len(), (level.size * level.size * 4) as usize);
            assert_eq!(level.normal.len(), level.rgba.len());
            let (share, starts) = read(&level.rgba, level.size);
            // The needles under those drawn close a band: more of a level is opaque
            // than of the picture, and well under the whole card.
            assert!(
                share > whole && share < whole * 1.8,
                "{share} of level {} opaque, {whole} of the picture",
                level.size
            );
            // A row crosses a few shoots. The same level averaged from the picture
            // is cut into more pieces, where needles and gaps come out grey.
            let len = (level.size * level.size * 4) as usize;
            let (_, speckled) = read(&averaged[at..at + len], level.size);
            at += len;
            assert!(starts < 8.0, "{starts} runs a row at {}", level.size);
            if level.size >= 128 {
                assert!(starts < speckled, "{starts} drawn, {speckled} averaged");
            }
        }
        // The chain is the picture, its drawn levels, and the rest averaged.
        let drawn: Vec<&[u8]> = std::iter::once(texture.rgba.as_slice())
            .chain(texture.levels.iter().map(|l| l.rgba.as_slice()))
            .collect();
        let (chain, count) = mip_chain_from(&drawn, texture.size, true);
        assert_eq!(count, 10);
        assert_eq!(chain.len(), averaged.len());
        assert_eq!(chain[..texture.rgba.len()], texture.rgba[..]);
        let second = texture.rgba.len();
        assert_eq!(chain[second..second + drawn[1].len()], *drawn[1]);
        // One level is the plain chain.
        assert_eq!(mip_chain_from(&drawn[..1], texture.size, true).0, averaged);
        // Every other picture has no drawn levels.
        let leaf = TextureSpec::Leaf {
            shape: LeafShape::Ovate,
            color: [0.1, 0.3, 0.1],
            accent: [0.3, 0.4, 0.2],
            spray: 1,
        };
        assert!(render(&leaf, 64).levels.is_empty());
    }
}
