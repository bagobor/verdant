//! The roots a woody plant shows at its foot, see [`Roots`].
//!
//! Roots are grown once the plant stands, from the foot of every stem that leaves the
//! ground: where it stands and how thick it is there, which every level of detail
//! draws the same. Each main root starts on the axis of its stem, runs down and out
//! through the bark as a buttress, and goes on along the ground, forking and thinning,
//! until it dives under. The roots are tubes of the stem's own bark, in its part, so
//! they weigh, collide and are cut down as the rest of the wood is.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Lod, Part, Wood, detailed};
use crate::{
    meshdata::{Limb, TubePoint},
    rng::Rng,
    texture::TextureSpec,
};

/// Roots are drawn from a generator of their own, seeded by this, the seed and where
/// the stem stands, so that turning them on changes nothing else of the plant and a
/// stem a lower level leaves out takes only its own roots with it.
const ROOTS_SEED: u64 = 0x0052_4f4f_5453;
/// A stem counts as leaving the ground if its tube starts no higher than this, metres:
/// what `Stature::of` goes by.
const GROUND: f32 = 0.01;
/// How high above the ground a stem is measured for its roots, in radii of its foot.
const ABOVE_SWELL: f32 = 3.0;
/// Stems thinner than this share of the thickest one grow no roots of their own.
const THIN_STEM: f32 = 0.3;
/// The cross-sections of a stem's main roots add up to this many times its own at the
/// ground: the pipe model, in which the wood that feeds the crown goes on into the
/// roots.
const AREA: f32 = 1.0;
/// No main root is thicker than this share of its stem.
const THICKEST: f32 = 0.62;
/// How far from the bark a root has thinned to the rope it then stays, in stem radii:
/// the zone of rapid taper ends about 2.2 trunk diameters from the trunk's middle.
const RAPID_TAPER: f32 = 1.3;
/// What is left of a root's thickness beyond the zone of rapid taper, as a share of
/// what the pipe model gives it of the trunk above the swell of its foot.
const ROPE: f32 = 0.35;
/// The skin of soil and litter over the roots that lie highest, metres: a thin root
/// stays under it however much the roots show.
const LITTER: f32 = 0.015;
/// How deep the axis of a root lies under the ground where none of it is meant to
/// show, metres: structural roots run in the top few decimetres of the soil.
const SOIL: f32 = 0.25;
/// A root thinner than this, metres, grows no fork: it lies under the ground at any
/// setting but the highest.
const FINE: f32 = 0.012;
/// How far a root rises and sinks along its run, as a share of its radius.
const WAVE: f32 = 0.3;
/// How steeply a root's axis leaves the trunk, as a slope: this, and as much again
/// for every trunk radius of flare. Low buttresses leave flat, tall ones steep.
const LEAVES: (f32, f32) = (1.2, 0.3);
/// How far a root's heading drifts over a trunk radius of its run, radians.
const WANDERS: f32 = 0.25;
/// How far a root swings to either side of its heading as it snakes along, radians,
/// and over how many trunk radii it swings there and back.
const SNAKES: (f32, f32) = (0.3, 0.65);
const SNAKE_LENGTH: (f32, f32) = (3.0, 7.0);
/// The share of a root's cross-section that goes on past a fork, and the share its
/// branch takes: together they keep the area, as Leonardo's rule has it for branches.
const PAST_FORK: f32 = 0.85;
const INTO_FORK: f32 = 0.6;

/// The roots at the foot of a tree, bush, conifer or palm: the flare of the trunk, its
/// buttresses and the roots that run along the ground. With `count` 0, the default, a
/// plant has none and stands as it always did.
///
/// Each stem that leaves the ground grows its own. Their size follows the stem: the
/// main roots together are as thick as the stem (the pipe model), they thin fast
/// within about two trunk diameters and run on as ropes, and a root shows above the
/// ground only once it has grown thick. So a sapling shows nothing, and the old tree
/// of the same parameters stands on a wide foot.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roots {
    /// How many main roots leave the foot of the trunk; 0 grows no roots. Trees have 5
    /// to 15. A stem thinner than the thickest one grows fewer, and none grows more than
    /// [`Roots::MOST`]. The other values have limits of the same kind, see the constants.
    pub count: u32,
    /// How far the main roots run before they end, in trunk radii (the trunk is
    /// measured above the swell of its foot). Most of that length lies under the
    /// ground: real roots reach two or three times as far as the crown, but only the
    /// first few metres ever show.
    pub spread: f32,
    /// How much of the roots shows above the ground, 0 to 1: 0 keeps them all under it
    /// (only the flare at the trunk is left), 1 lays thick roots on top of it, as on a
    /// worn path or a shallow soil. Thin roots stay under the ground at any value.
    pub exposed: f32,
    /// How high up the trunk the backs of the roots join it, in trunk radii: the height
    /// of the buttresses. 0 lets the roots leave below the ground.
    pub flare: f32,
    /// How fast the roots thin along their length: 1 thins them as trees do, 0 keeps
    /// them as thick as they start, more thins them sooner.
    pub taper: f32,
    /// How deep below the ground the ends of the roots reach, metres. On a slope this
    /// is what keeps the roots in the ground on the side that falls away.
    pub depth: f32,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            count: 0,
            spread: 6.0,
            exposed: 0.6,
            flare: 1.0,
            taper: 1.0,
            depth: 0.4,
        }
    }
}

impl Roots {
    /// The number of main roots `--roots` and the panel's switch turn on.
    pub const COUNT: u32 = 7;
    /// The most main roots a stem grows, whatever `count` asks for.
    pub const MOST: u32 = 32;
    /// The furthest the roots run, in trunk radii, whatever `spread` asks for.
    pub const FURTHEST: f32 = 40.0;
    /// The highest `flare`, the fastest `taper` and the deepest `depth` that are grown.
    pub const HIGHEST_FLARE: f32 = 8.0;
    pub const FASTEST_TAPER: f32 = 6.0;
    pub const DEEPEST: f32 = 10.0;

    /// These roots with every value inside what is grown. A parameter file or an MCP
    /// call can hold any number, and ones that are no number: a billion roots or a
    /// spread without end would never finish. Every value the panel offers is inside
    /// these limits and stays as it is.
    fn within_limits(self) -> Self {
        // `max` and `min` give the other value where one is no number.
        let within = |value: f32, low: f32, high: f32| value.max(low).min(high);
        Self {
            count: self.count.min(Self::MOST),
            spread: within(self.spread, 1.0, Self::FURTHEST),
            exposed: within(self.exposed, 0.0, 1.0),
            flare: within(self.flare, 0.0, Self::HIGHEST_FLARE),
            taper: within(self.taper, 0.0, Self::FASTEST_TAPER),
            depth: within(self.depth, 0.0, Self::DEEPEST),
        }
    }

    /// Whether the plant grows roots at all.
    pub fn on(&self) -> bool {
        self.count > 0
    }

    /// How high the axis of a root of `radius` runs above the ground (below it, if
    /// negative) where it lies along it; `wave` is -1 to 1 along its run. The axis
    /// lies at a depth the setting gives, the same for every root, so a root shows once
    /// it is thicker than that: the roots of an old tree stand out of the ground where
    /// those of a young one are all under it.
    fn level(&self, radius: f32, wave: f32) -> f32 {
        let shows = self.exposed.clamp(0.0, 1.0);
        radius * (0.5 * shows * shows + WAVE * wave * shows)
            - SOIL * (1.0 - shows).powf(1.5)
            - LITTER
    }

    /// Whether a root of `radius` grows a fork there.
    fn forks(&self, radius: f32) -> bool {
        radius * INTO_FORK >= FINE && self.shows(radius * INTO_FORK)
    }

    /// Whether a root of `radius` comes out of the ground anywhere along its run. One
    /// that never does is not worth a fork: nobody sees it.
    fn shows(&self, radius: f32) -> bool {
        self.level(radius, 1.0) + radius > 0.0
    }
}

/// A stem where it leaves the ground.
struct Stem {
    /// The part its wood is in.
    part: usize,
    /// The rings of its tube from the ground up.
    path: Vec<(Vec3, f32)>,
}

impl Stem {
    fn foot(&self) -> Vec3 {
        self.path[0].0
    }

    /// How thick the stem is where it leaves the ground, swell and all: where its bark
    /// is, for a root that comes out of it.
    fn radius(&self) -> f32 {
        self.path[0].1
    }

    /// How thick the stem is above the swell of its foot, `ABOVE_SWELL` foot radii up:
    /// what its roots are sized by, as a forester measures a trunk above the butt.
    fn girth(&self) -> f32 {
        let foot = self.radius();
        let y = self.foot().y + foot * ABOVE_SWELL;
        self.path
            .windows(2)
            .find(|pair| pair[0].0.y <= y && pair[1].0.y > y)
            .map_or(foot, |pair| {
                let t = (y - pair[0].0.y) / (pair[1].0.y - pair[0].0.y).max(1e-6);
                pair[0].1 + (pair[1].1 - pair[0].1) * t
            })
            .min(foot)
    }

    /// The middle of the stem `height` metres above its foot.
    fn axis(&self, height: f32) -> Vec3 {
        let y = self.foot().y + height;
        for pair in self.path.windows(2) {
            let (a, b) = (pair[0].0, pair[1].0);
            if b.y >= y && b.y > a.y {
                return a.lerp(b, ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0));
            }
        }
        // A stem that never gets that high: straight up from its foot.
        self.foot() + Vec3::Y * height
    }
}

/// One root, as a tube.
struct Root {
    path: Vec<TubePoint>,
    /// How thick it is where it starts.
    radius: f32,
    /// The volume of the stretch that lies inside the wood it grows from, m³.
    hidden: f32,
}

/// The volume of the first `rings` stretches of `path`.
fn volume(path: &[TubePoint], rings: usize) -> f32 {
    path.windows(2)
        .take(rings)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            std::f32::consts::FRAC_PI_3
                * (b.pos - a.pos).length()
                * (a.radius * a.radius + a.radius * b.radius + b.radius * b.radius)
        })
        .sum()
}

/// Grows the roots of `wood` on every stem of `parts` that leaves the ground, into the
/// part the stem is in. `height` is that of the full plant. A lower level leaves out
/// the roots too thin to tell at its distance, and moves none. Says whether anything
/// was added.
pub(crate) fn grow(
    parts: &mut [Part],
    wood: &Wood,
    seed: u32,
    height: f32,
    lod: &Lod,
    detail: f32,
) -> bool {
    let roots = &wood.roots.within_limits();
    if !roots.on() {
        return false;
    }
    let mut stems = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if !matches!(part.material.texture, TextureSpec::Bark { .. }) {
            continue;
        }
        for path in part.mesh.tube_paths() {
            // A sunk trunk starts below the ground: its roots leave where it comes out.
            let from = path.iter().position(|p| p.0.y >= -1e-3).unwrap_or(0);
            let path = &path[from..];
            if path.len() < 2 || path[0].0.y > GROUND {
                continue;
            }
            stems.push(Stem {
                part: index,
                path: path.to_vec(),
            });
        }
    }
    let thickest = stems.iter().map(Stem::girth).fold(0.0f32, f32::max);
    if thickest <= 0.0 {
        return false;
    }
    // Thinner than this, a root can't be told from the ground at this level's distance.
    let thinnest = if lod.is_full() {
        0.0
    } else {
        lod.simplify * height
    };
    let bark = wood.bark_thickness(0.0);
    let mut added = false;
    for stem in &stems {
        let radius = stem.girth();
        if radius < thickest * THIN_STEM {
            continue;
        }
        let count = ((roots.count as f32 * radius / thickest).round() as u32).max(2);
        let foot = stem.foot();
        // Where the stem stands, to the millimetre, names its roots.
        let place = ((foot.x * 1000.0).round() as i64 as u64) << 32
            ^ ((foot.z * 1000.0).round() as i64 as u64 & 0xffff_ffff);
        let mut rng = Rng::new(seed as u64 ^ ROOTS_SEED ^ place.wrapping_mul(0x9E37_79B9));
        let grown = of_stem(stem, roots, count, &mut rng);
        let mesh = &mut parts[stem.part].mesh;
        let along = 1.0 / (TAU * stem.radius()).max(0.05);
        for root in grown.iter().filter(|r| r.radius >= thinnest) {
            let rough: Vec<f32> = root
                .path
                .iter()
                .map(|p| bark.min(p.radius * 0.4) * 0.35)
                .collect();
            let around = (root.radius / stem.radius() * 3.0).round().clamp(1.0, 3.0);
            // A trunk has nine or ten sides: a root has as many for its size, and
            // never fewer than a square.
            let sides = detailed(
                (4.0 + 5.0 * root.radius / stem.radius()).min(8.0),
                detail,
                4,
            );
            // Where along the bark's picture a root starts is its own; drawn from its
            // place, not from the generator, so that leaving one out moves no other.
            let start = (root.path[0].pos.x * 7.3 + root.path[0].pos.z * 3.1).fract();
            mesh.tube_rough(
                &root.path,
                &rough,
                sides,
                Vec2::new(around, along),
                0.0,
                start,
            );
            // The stretch inside the stem is the stem's wood, weighed already.
            mesh.volume -= root.hidden;
            added = true;
        }
    }
    added
}

/// The roots of one stem: `count` main roots and their forks.
/// The most rings along one root. The longest root inside [`Roots::FURTHEST`] takes
/// about 1 200 at its shortest steps, so this ends only a root that does not advance.
const MOST_RINGS: usize = 2048;

fn of_stem(stem: &Stem, roots: &Roots, count: u32, rng: &mut Rng) -> Vec<Root> {
    // At the bark the roots share the foot of the stem, swell and all: the swell is
    // the roots' own wood. Further out they are sized by the trunk above it.
    let (trunk, bark) = (stem.girth(), stem.radius());
    let shares: Vec<f32> = (0..count).map(|_| rng.range(0.6, 1.4)).collect();
    let total: f32 = shares.iter().sum();
    let turn = rng.f32() * TAU;
    let mut out = Vec::new();
    for (i, share) in shares.into_iter().enumerate() {
        let mut r = rng.fork();
        let radius = (bark * (AREA * share / total).sqrt()).min(bark * THICKEST);
        let heading = turn + TAU * (i as f32 + 0.7 * (r.f32() - 0.5)) / count as f32;
        let length = roots.spread.max(1.0)
            * trunk
            * r.range(0.75, 1.25)
            * (share * count as f32 / total).sqrt();
        // Thick roots carry tall buttresses.
        let stout = (share * count as f32 / total).sqrt();
        main(
            stem, roots, radius, stout, heading, length, &mut r, &mut out,
        );
    }
    out
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn point(pos: Vec3, radius: f32) -> TubePoint {
    TubePoint {
        pos,
        radius,
        sway: 0.0,
        limb: Limb::ZERO,
    }
}

/// The way a root snakes over the ground: it swings to either side of its heading.
struct Snake {
    swing: f32,
    turn: f32,
    rate: f32,
}

impl Snake {
    /// For a root of a stem (or of a root) `trunk` thick.
    fn new(trunk: f32, r: &mut Rng) -> Self {
        Self {
            swing: r.range(SNAKES.0, SNAKES.1),
            turn: r.f32() * TAU,
            rate: TAU / (r.range(SNAKE_LENGTH.0, SNAKE_LENGTH.1) * trunk.max(0.01)),
        }
    }

    /// How far off its heading the root runs `past` metres along.
    fn at(&self, past: f32) -> f32 {
        self.swing * (self.turn + past * self.rate).sin()
    }
}

/// How far the next ring of a root lies from one of radius `here`: a few times its
/// thickness, so that a thin root bends as often as a thick one for its size.
fn stride(here: f32, shortest: f32, longest: f32) -> f32 {
    (here * 4.0).clamp(shortest, longest.max(shortest))
}

/// How much longer the steps of a root are where its back lies `top` metres above the
/// ground: under it, nobody sees how it bends.
fn under(top: f32) -> f32 {
    if top < -0.01 { 3.0 } else { 1.0 }
}

/// A main root of `radius` at the bark, `stout` times as thick as the stem's roots are
/// on average, leaving the stem towards `heading` and running `length` metres beyond
/// the bark, with its forks.
#[allow(clippy::too_many_arguments)]
fn main(
    stem: &Stem,
    roots: &Roots,
    radius: f32,
    stout: f32,
    heading: f32,
    length: f32,
    r: &mut Rng,
    out: &mut Vec<Root>,
) {
    // Sizes go by the stem above the swell of its foot; the bark the root comes out
    // of is where the foot is.
    let trunk = stem.girth();
    let bark = stem.radius();
    let foot = stem.foot();
    let taper = roots.taper.max(0.0);
    // How thick the root is `past` metres beyond the bark.
    let rope = ROPE * trunk / bark;
    let thick = |past: f32| {
        let rope = rope + (1.0 - rope) * (-past.max(0.0) / (RAPID_TAPER * trunk)).exp();
        let end = 1.0 - 0.7 * (past / length).clamp(0.0, 1.0);
        radius * (rope * end).powf(taper)
    };
    // The buttress: the root's back joins the trunk `flare` radii up. Its axis comes
    // out of the trunk on a slope and flattens to where the root lies, steep at the
    // bark and level at its end. Inside the trunk it goes on up the same slope to the
    // axis of the stem, where it starts.
    let lies = roots.level(radius, 0.0);
    let flare = roots.flare.max(0.0);
    let back = (flare * trunk * stout * r.range(0.75, 1.2)).max(lies + radius);
    let drop = back - radius - lies;
    let slope = LEAVES.0 + LEAVES.1 * flare;
    let wide = 2.0 * drop / slope;
    let lift = |past: f32| {
        if past <= 0.0 {
            drop - slope * past
        } else if past < wide {
            drop * (1.0 - past / wide).powi(2)
        } else {
            0.0
        }
    };
    let wave = (r.f32() * TAU, r.range(0.6, 1.2) / trunk.max(0.02));
    let snake = Snake::new(trunk, r);
    let wanted = 1 + u32::from(r.chance(0.6));
    let mut at: Vec<f32> = (0..wanted).map(|_| r.range(0.08, 0.5) * length).collect();
    at.sort_by(f32::total_cmp);
    let mut forks: Vec<(usize, f32, f32)> = Vec::new();
    // On the axis of the stem, half way out to the bark, and from the bark on.
    let mut path = vec![
        point(stem.axis(lies + lift(-bark)), radius),
        point(
            stem.axis(lies + lift(-bark * 0.45))
                + Vec3::new(heading.cos(), 0.0, heading.sin()) * bark * 0.55,
            radius,
        ),
    ];
    let mut past = 0.0f32;
    let mut way = heading;
    let mut flat = Vec2::new(foot.x, foot.z) + Vec2::new(way.cos(), way.sin()) * bark;
    let mut slim = 1.0f32;
    let mut next = 0;
    loop {
        let u = (past / length).clamp(0.0, 1.0);
        let here = thick(past) * slim;
        let waved = (wave.0 + past * wave.1).sin() * smoothstep(0.0, wide.max(trunk), past);
        let dive = roots.depth.max(0.0) * smoothstep(0.55, 1.0, u).powi(2);
        let y = roots.level(here, waved) + lift(past) - dive;
        path.push(point(Vec3::new(flat.x, foot.y + y, flat.y), here));
        if next < at.len() && past >= at[next] && roots.forks(here) {
            let side = if r.chance(0.5) { 1.0 } else { -1.0 };
            let angle = side * r.range(0.45, 0.9);
            let to = way + snake.at(past) - snake.at(0.0);
            forks.push((path.len() - 1, to + angle, length - past));
            way -= angle * 0.3;
            slim *= PAST_FORK;
            next += 1;
        }
        // The count of rings ends a root whose steps come to nothing: on a stem of no
        // thickness a step has no length.
        if past >= length || path.len() >= MOST_RINGS {
            break;
        }
        // Steps are short where the root curves down off the trunk. The last one may
        // overshoot the length by a hair: a step too short to count would never end.
        let longest = if past < wide {
            wide / 3.0
        } else {
            length / 4.0
        };
        let ahead = (stride(here, trunk * 0.2, longest) * under(y + here))
            .min(length - past)
            .max(trunk * 0.05);
        way += r.signed() * WANDERS * (ahead / trunk).sqrt();
        let to = way + snake.at(past + ahead * 0.5) - snake.at(0.0);
        flat += Vec2::new(to.cos(), to.sin()) * ahead;
        past += ahead;
    }
    for (index, way, left) in forks {
        let from = path[index];
        fork(
            roots,
            from,
            foot.y,
            way,
            left * r.range(0.6, 1.0),
            1,
            r,
            out,
        );
    }
    // From the axis of the stem to its bark.
    let hidden = volume(&path, 2);
    out.push(Root {
        path,
        radius,
        hidden,
    });
}

/// A root that forks off another at `from`, a ring of that root, towards `heading`,
/// and runs `length` metres over a ground that lies at `ground`; `order` is 1 for a
/// fork of a main root.
#[allow(clippy::too_many_arguments)]
fn fork(
    roots: &Roots,
    from: TubePoint,
    ground: f32,
    heading: f32,
    length: f32,
    order: u32,
    r: &mut Rng,
    out: &mut Vec<Root>,
) {
    let mut r = r.fork();
    let radius = from.radius * INTO_FORK;
    let taper = roots.taper.max(0.0);
    let wave = (
        r.f32() * TAU,
        r.range(0.6, 1.2) / from.radius.max(0.02) * 0.4,
    );
    // It leaves from inside the root it forks off, and finds its own level within a
    // few of that root's radii.
    let joins = from.radius * 3.0;
    let snake = Snake::new(from.radius * 2.5, &mut r);
    let forks = order < 2 && r.chance(0.5);
    let fork_at = r.range(0.2, 0.6) * length;
    let mut forked = None;
    let mut path = vec![point(from.pos, radius)];
    let mut flat = Vec2::new(from.pos.x, from.pos.z);
    let mut way = heading;
    let mut along = 0.0f32;
    let mut here = radius;
    let mut slim = 1.0f32;
    let mut top = 0.0f32;
    while along < length && path.len() < MOST_RINGS {
        let ahead = (stride(here, from.radius * 0.5, length / 3.0) * under(top))
            .min(length - along)
            .max(radius * 0.2);
        if along > 0.0 {
            way += r.signed() * WANDERS * (ahead / from.radius.max(0.02) * 0.4).sqrt();
        }
        let to = way + snake.at(along + ahead * 0.5) - snake.at(0.0);
        flat += Vec2::new(to.cos(), to.sin()) * ahead;
        along += ahead;
        let u = (along / length).clamp(0.0, 1.0);
        here = radius * (1.0 - 0.75 * u).powf(taper) * slim;
        let waved = (wave.0 + along * wave.1).sin();
        let dive = roots.depth.max(0.0) * smoothstep(0.55, 1.0, u).powi(2);
        let own = ground + roots.level(here, waved) - dive;
        let y = from.pos.y + (own - from.pos.y) * smoothstep(0.0, joins, along);
        top = y - ground + here;
        path.push(point(Vec3::new(flat.x, y, flat.y), here));
        if forks && forked.is_none() && along >= fork_at && roots.forks(here) {
            let side = if r.chance(0.5) { 1.0 } else { -1.0 };
            let angle = side * r.range(0.45, 0.9);
            forked = Some((path.len() - 1, way + angle, length - along));
            way -= angle * 0.3;
            slim *= PAST_FORK;
        }
    }
    if let Some((index, way, left)) = forked {
        fork(
            roots,
            path[index],
            ground,
            way,
            left * r.range(0.6, 1.0),
            order + 1,
            &mut r,
            out,
        );
    }
    // Half of its first stretch lies in the root it left.
    let hidden = volume(&path, 1) * 0.5;
    out.push(Root {
        path,
        radius,
        hidden,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::{Plant, PlantKind, PlantSpec, generate};

    /// The trees the roots were modelled on, and a bush, a palm and a recipe plant.
    fn cases() -> Vec<(PlantKind, usize)> {
        let named = |kind: PlantKind, word: &str| {
            let i = kind
                .presets()
                .iter()
                .position(|name| name.to_lowercase() == word)
                .unwrap_or_else(|| panic!("no {word} among the {} presets", kind.label()));
            (kind, i)
        };
        vec![
            named(PlantKind::Tree, "oak"),
            named(PlantKind::Tree, "beech"),
            named(PlantKind::Conifer, "norway spruce"),
            named(PlantKind::Conifer, "scots pine"),
            (PlantKind::Bush, 0),
            (PlantKind::Palm, 0),
            (PlantKind::Recipe, 0),
        ]
    }

    fn spec(
        kind: PlantKind,
        preset: usize,
        seed: u32,
        change: impl FnOnce(&mut Wood),
    ) -> PlantSpec {
        let mut spec = PlantSpec::preset(kind, preset, seed);
        change(spec.params.wood_mut().expect("it has wood"));
        spec
    }

    fn rooted(wood: &mut Wood) {
        wood.roots.count = Roots::COUNT;
    }

    /// The limbs `with` has and `without` does not: its roots.
    fn roots_of<'a>(with: &'a Plant, without: &Plant) -> Vec<&'a [(Vec3, f32)]> {
        with.wood
            .iter()
            .filter(|limb| !without.wood.contains(limb))
            .map(Vec::as_slice)
            .collect()
    }

    /// Whether `p` lies in the wood of a limb of `plant` that is not `own`. Only limbs
    /// that come near the ground are looked at: a root starts in a stem or a root.
    fn in_wood(plant: &Plant, own: &[(Vec3, f32)], p: Vec3) -> bool {
        plant
            .wood
            .iter()
            .filter(|limb| limb.iter().any(|p| p.0.y < 0.5) && limb.as_slice() != own)
            .any(|limb| {
                limb.windows(2).any(|pair| {
                    let ((a, ra), (b, rb)) = (pair[0], pair[1]);
                    let ab = b - a;
                    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                    (a + ab * t).distance(p) < ra + (rb - ra) * t
                })
            })
    }

    #[test]
    fn a_plant_without_roots_is_what_it_was_and_roots_change_only_the_bark() {
        for (kind, preset) in cases() {
            let name = kind.presets()[preset];
            let plain = generate(&PlantSpec::preset(kind, preset, 7));
            // Every other setting of the roots does nothing while there are none.
            let set = generate(&spec(kind, preset, 7, |w| {
                w.roots = Roots {
                    count: 0,
                    spread: 20.0,
                    exposed: 1.0,
                    flare: 3.0,
                    taper: 2.0,
                    depth: 1.0,
                }
            }));
            assert_eq!(plain.triangle_count(), set.triangle_count(), "{name}");
            assert_eq!(plain.wood, set.wood, "{name}");
            let with = generate(&spec(kind, preset, 7, rooted));
            assert!(!roots_of(&with, &plain).is_empty(), "{name}: no roots");
            assert_eq!(
                with.wood.len(),
                plain.wood.len() + roots_of(&with, &plain).len()
            );
            assert_eq!(with.height, plain.height, "{name}");
            // Roots are not stems: the trunk is no thicker for them.
            assert_eq!(with.stature, plain.stature, "{name}");
            assert_eq!(
                with.spec.params.trunk_radius(),
                plain.spec.params.trunk_radius()
            );
            assert!(
                with.mass.wood > plain.mass.wood,
                "{name}: roots weigh nothing"
            );
            // A tree's showing roots are a small share of its wood; a stem a few
            // radii tall (a bush's, a mushroom's) has more root than stem.
            let tall = matches!(kind, PlantKind::Tree | PlantKind::Conifer | PlantKind::Palm);
            let most = if tall { 1.35 } else { 4.0 };
            let weighs = with.mass.wood / plain.mass.wood;
            assert!(
                weighs < most,
                "{name}: roots make the wood {weighs} times as heavy"
            );
            assert_eq!(with.mass.leaves, plain.mass.leaves, "{name}");
            for (a, b) in with.parts.iter().zip(&plain.parts) {
                assert_eq!(a.name, b.name, "{name}");
                let grew = a.mesh.triangle_count() > b.mesh.triangle_count();
                assert!(
                    a.mesh.positions == b.mesh.positions || (grew && a.name.contains("bark")),
                    "{name}: {} changed",
                    a.name
                );
            }
        }
    }

    #[test]
    fn every_root_starts_in_wood_and_ends_in_the_ground() {
        for (kind, preset) in cases() {
            let name = kind.presets()[preset];
            for seed in [1, 7, 23] {
                let plain = generate(&PlantSpec::preset(kind, preset, seed));
                let with = generate(&spec(kind, preset, seed, rooted));
                let trunk = plain
                    .wood
                    .iter()
                    .filter(|limb| limb[0].0.y <= GROUND)
                    .map(|limb| limb.iter().find(|p| p.0.y >= -1e-3).unwrap_or(&limb[0]).1)
                    .fold(0.0f32, f32::max);
                for root in roots_of(&with, &plain) {
                    let (first, last) = (root[0], root[root.len() - 1]);
                    assert!(
                        in_wood(&with, root, first.0),
                        "{name}, seed {seed}: a root starts in the air at {}",
                        first.0
                    );
                    assert!(
                        last.0.y + last.1 < 0.0,
                        "{name}, seed {seed}: a root ends above the ground at {}",
                        last.0
                    );
                    // No root is thicker than the stem, or stands higher than a buttress.
                    for &(p, r) in root {
                        assert!(r <= trunk * THICKEST * 1.001, "{name}, seed {seed}: {r} m");
                        assert!(p.y < trunk * 8.0, "{name}, seed {seed}: a root at {p}");
                    }
                    // It thins along its run.
                    assert!(last.1 < first.1, "{name}, seed {seed}");
                }
            }
        }
    }

    #[test]
    fn a_lower_level_drops_thin_roots_and_moves_none() {
        for (kind, preset) in cases() {
            let name = kind.presets()[preset];
            let plain = generate(&PlantSpec::preset(kind, preset, 7));
            let with = generate(&spec(kind, preset, 7, rooted));
            let full = roots_of(&with, &plain);
            let mut before = full.len();
            for (index, lod) in Lod::levels(6).iter().enumerate().skip(1) {
                let level = with.at_lod(lod);
                let low = plain.at_lod(lod);
                let kept = roots_of(&level, &low);
                for root in &kept {
                    assert!(
                        full.contains(root),
                        "{name}, level {index}: a root the full plant does not have"
                    );
                }
                assert!(kept.len() <= before, "{name}, level {index}: more roots");
                before = kept.len();
            }
            assert!(
                before < full.len(),
                "{name}: the last level keeps every root"
            );
        }
    }

    /// How much root shows: the length of the stretches whose backs stand out of the
    /// ground, beyond the stem.
    fn showing(with: &Plant, plain: &Plant) -> f32 {
        roots_of(with, plain)
            .iter()
            .flat_map(|root| root.windows(2))
            .filter(|pair| {
                pair.iter()
                    .all(|&(p, r)| p.y + r > 0.01 && !in_wood(plain, &[], p))
            })
            .map(|pair| pair[0].0.distance(pair[1].0))
            .sum()
    }

    #[test]
    fn an_old_tree_shows_more_root_than_a_young_one() {
        for (kind, preset) in cases().into_iter().take(4) {
            let name = kind.presets()[preset];
            let at = |age: f32| {
                let aged = |change: fn(&mut Wood)| {
                    let mut spec = spec(kind, preset, 7, change);
                    spec.params.growth_mut().expect("it ages").age = age;
                    generate(&spec)
                };
                showing(&aged(rooted), &aged(|_| {}))
            };
            let (sapling, mature, old) = (at(0.05), at(0.7), at(1.0));
            assert!(
                sapling < 0.05 * mature && mature < old,
                "{name}: {sapling} m of root shows on a sapling, {mature} m on the grown tree, \
                 {old} m on the old one"
            );
        }
    }

    #[test]
    fn more_shows_as_the_setting_asks_and_a_sunk_trunk_roots_at_the_ground() {
        let (kind, preset) = cases()[0];
        let plain = generate(&PlantSpec::preset(kind, preset, 7));
        let shown = |exposed: f32| {
            let with = generate(&spec(kind, preset, 7, |w| {
                rooted(w);
                w.roots.exposed = exposed;
            }));
            showing(&with, &plain)
        };
        let (none, some, all) = (shown(0.0), shown(0.5), shown(1.0));
        assert!(none < some && some < all, "{none} {some} {all}");
        // Sunk, the trunk goes on down; its roots leave where they did.
        let with = generate(&spec(kind, preset, 7, rooted));
        let sunk = generate(&spec(kind, preset, 7, |w| {
            rooted(w);
            w.sink = 1.5;
        }));
        let low = generate(&spec(kind, preset, 7, |w| w.sink = 1.5));
        assert_eq!(roots_of(&sunk, &low), roots_of(&with, &plain));
    }

    #[test]
    fn wood_saved_before_there_were_roots_has_none() {
        let wood: Wood = serde_json::from_str(r#"{ "density": 700.0, "sink": 0.5 }"#).unwrap();
        assert!(!wood.roots.on());
        assert_eq!(wood.roots, Roots::default());
        let some: Roots = serde_json::from_str(r#"{ "count": 5 }"#).unwrap();
        assert_eq!(
            some,
            Roots {
                count: 5,
                ..Roots::default()
            }
        );
    }

    /// A parameter file or an MCP call can ask for anything. The roots are grown as far
    /// as the limits go, and the plant is done in the time a plant takes.
    #[test]
    fn values_out_of_all_bounds_grow_roots_within_the_limits() {
        let wild = |wood: &mut Wood| {
            wood.roots = Roots {
                count: u32::MAX,
                spread: f32::INFINITY,
                exposed: f32::NAN,
                flare: 1e30,
                taper: f32::NAN,
                depth: f32::INFINITY,
            };
        };
        let most = |wood: &mut Wood| {
            wood.roots = Roots {
                count: Roots::MOST,
                spread: Roots::FURTHEST,
                exposed: 0.0,
                flare: Roots::HIGHEST_FLARE,
                taper: 0.0,
                depth: Roots::DEEPEST,
            };
        };
        let (kind, preset) = (PlantKind::Bush, 0);
        let plain = generate(&spec(kind, preset, 1, |_| {}));
        let wild = generate(&spec(kind, preset, 1, wild));
        let most = generate(&spec(kind, preset, 1, most));
        let roots = roots_of(&wild, &plain);
        assert!(!roots.is_empty());
        assert!(
            roots
                .iter()
                .all(|root| root.len() <= MOST_RINGS && root.iter().all(|p| p.0.is_finite())),
            "a root runs on without end, or to nowhere"
        );
        // The same roots as the limits themselves ask for.
        assert_eq!(wild.wood, most.wood);
        assert_eq!(wild.triangle_count(), most.triangle_count());
        // The values the panel offers are inside the limits.
        let offered = Roots {
            count: 16,
            spread: 30.0,
            exposed: 1.0,
            flare: 4.0,
            taper: 3.0,
            depth: 2.0,
        };
        assert_eq!(offered.within_limits(), offered);
        assert_eq!(Roots::default().within_limits(), Roots::default());
    }

    /// Prints what roots cost, by part: `cargo test --release -p verdant-plants --lib --
    /// --ignored roots_cost --nocapture`.
    #[test]
    #[ignore]
    fn roots_cost() {
        for (kind, preset) in cases().into_iter().take(4) {
            let name = kind.presets()[preset];
            for age in [0.25, 0.7, 1.0] {
                let aged = |change: fn(&mut Wood)| {
                    let mut spec = spec(kind, preset, 1, change);
                    spec.params.growth_mut().expect("it ages").age = age;
                    generate(&spec)
                };
                let (plain, with) = (aged(|_| {}), aged(rooted));
                let parts: Vec<String> = with
                    .parts
                    .iter()
                    .zip(&plain.parts)
                    .map(|(a, b)| {
                        let (a, b) = (a.mesh.triangle_count(), b.mesh.triangle_count());
                        match a == b {
                            true => format!(
                                "{} {a}",
                                plain
                                    .parts
                                    .iter()
                                    .find(|p| p.mesh.triangle_count() == b)
                                    .map_or("", |p| p.name)
                            ),
                            false => format!("bark {b} -> {a}"),
                        }
                    })
                    .collect();
                let roots = roots_of(&with, &plain);
                let trunk = plain.spec.params.trunk_radius().unwrap_or(0.0);
                println!(
                    "{name} age {age}: trunk radius {trunk:.3} m, {} -> {} triangles (+{}), {} roots, \
                     {:.2} m showing, wood {:.0} -> {:.0} kg, radius {:.2} -> {:.2} m; {}",
                    plain.triangle_count(),
                    with.triangle_count(),
                    with.triangle_count() - plain.triangle_count(),
                    roots.len(),
                    showing(&with, &plain),
                    plain.mass.wood,
                    with.mass.wood,
                    plain.radius,
                    with.radius,
                    parts.join(", ")
                );
            }
        }
    }
}
