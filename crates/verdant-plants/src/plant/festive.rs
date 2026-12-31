//! What a decorated tree wears: baubles and lights on its branches, a garland wound
//! round it and a star on its top. A Christmas tree.
//!
//! Everything hangs from a joint of the wood it is on and takes that joint's wind, as
//! cones do, so it stays on the tree. It draws its random numbers from generators of
//! its own: a tree grows the same with and without its decorations.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Builder, Glow, Look, MaterialSpec, detailed};
use crate::{
    meshdata::{Anchor, StripPoint, TubePoint, Wind},
    rng::Rng,
    texture::{GlowPattern, Rgb, TextureSpec},
};

/// The decorations of a conifer with rings of branches. All of them are off by
/// default, and a tree without any is built exactly as before they existed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Festive {
    /// Baubles to a metre of branch; 0 (the default) hangs none. Each hangs under a
    /// joint of its branch, on the outer two thirds of it.
    pub baubles: f32,
    /// How wide a bauble on the lowest branches is, in metres. Those higher up are
    /// smaller, down to two thirds of this under the top.
    pub bauble_size: f32,
    /// The colour of half the baubles.
    pub bauble_color: Rgb,
    /// The colour of the other half.
    pub bauble_accent: Rgb,
    /// Lights to a metre of branch; 0 (the default) strings none. The bulbs sit on
    /// the branches; their wire is not drawn.
    pub lights: f32,
    /// The colour of the lights.
    pub light_color: Rgb,
    /// Lights in four colours by turns (red, yellow, green and blue) in place of the
    /// one colour.
    pub lights_colored: bool,
    /// How bright the lights are: 1 is as bright as a white surface in daylight, more
    /// blooms.
    pub light_strength: f32,
    /// How many times a tinsel garland winds round the tree from its top to its
    /// lowest branches; 0 (the default) winds none. It lies on the outer joints of
    /// the branches and sags between them.
    pub garland: f32,
    /// The colour of the garland.
    pub garland_color: Rgb,
    /// How wide the star on the top is, in metres; 0 (the default) sets none.
    pub star: f32,
    /// The colour of the star, which shines a little in it.
    pub star_color: Rgb,
}

impl Default for Festive {
    fn default() -> Self {
        Self {
            baubles: 0.0,
            bauble_size: 0.08,
            bauble_color: [0.72, 0.05, 0.06],
            bauble_accent: [0.83, 0.62, 0.18],
            lights: 0.0,
            // Warm white, about 2700 K.
            light_color: [1.0, 0.78, 0.45],
            lights_colored: false,
            light_strength: 6.0,
            garland: 0.0,
            garland_color: [0.95, 0.7, 0.14],
            star: 0.0,
            star_color: [0.95, 0.76, 0.26],
        }
    }
}

/// The parts decorations are built into. None of them is of the plant: they weigh
/// nothing on it, and its glow and look settings pass them by.
pub const BAUBLES: [&str; 2] = ["baubles", "baubles b"];
pub const CAPS: &str = "bauble caps";
pub const LIGHTS: [&str; 4] = ["lights", "lights b", "lights c", "lights d"];
pub const GARLAND: &str = "garland";
pub const STAR: &str = "star";

/// The four colours of coloured lights: red, yellow, green, blue.
const LIGHT_COLORS: [Rgb; 4] = [
    [1.0, 0.12, 0.08],
    [1.0, 0.72, 0.1],
    [0.1, 0.9, 0.22],
    [0.12, 0.35, 1.0],
];

/// The brass cap of a bauble.
const CAP_COLOR: Rgb = [0.78, 0.66, 0.36];
/// How bright the star shines, as [`Glow::strength`].
const STAR_GLOW: f32 = 1.2;

const FESTIVE_SEED: u64 = 0x5845_4d41_5354_5245;

/// The share of a branch, from the trunk, that carries no bauble: they hang where
/// they show.
const BAUBLE_FROM: f32 = 0.35;
/// How wide a bauble under the top is, against one on the lowest branches.
const BAUBLE_TOP: f32 = 0.66;
/// The share of a branch, from the trunk, that carries no lights.
const LIGHT_FROM: f32 = 0.15;
/// Half the length of a bulb, in metres: a small lamp of a string of lights.
const BULB: f32 = 0.006;
/// How far along its branch a garland lies, on a branch with no twig under its end.
const GARLAND_AT: f32 = 0.9;
/// The twig under the card that ends a branch, which shows a branch end with its
/// wood: how far along the card it goes, how thick it is at its foot in metres, and
/// how far it turns down under what hangs from it. What hangs out here shows; on
/// the wood further in it is deep inside the crown.
const HANGER: (f32, f32, f32) = (0.65, 0.002, 0.2);
/// How far along that twig the garland lies.
const GARLAND_ON_TWIG: f32 = 0.55;
/// How wide a bauble at the end of a branch is, against one further in.
const BAUBLE_OUTER: f32 = 0.8;
/// The garland goes from branch to branch about this many times in a turn.
const GARLAND_STEPS: f32 = 7.0;
/// Half the width of the tinsel, in metres, and how long one picture of it is.
const TINSEL: (f32, f32) = (0.045, 0.16);
/// The share of a picture of tinsel that one straight piece of garland shows: short
/// enough that a stretch between two branches hangs in a curve.
const TINSEL_PIECE: f32 = 0.5;
/// How far a stretch of garland sags, as a share of its length.
const GARLAND_SAG: f32 = 0.16;
/// The longest stretch of garland, as a share of the way round the tree: where the
/// branches between two are left out, a longer one would cut through the crown.
const GARLAND_REACH: f32 = 0.45;
/// How far in the valleys of a five-pointed star lie, against its points: a little
/// fatter than a pentagram's 0.382, as tree toppers are.
const STAR_INNER: f32 = 0.42;
/// How thick the star is in its middle, against its width.
const STAR_DEEP: f32 = 0.11;

impl Festive {
    /// Whether the tree wears anything.
    pub fn on(&self) -> bool {
        self.baubles > 0.0 || self.lights > 0.0 || self.garland > 0.0 || self.star > 0.0
    }

    /// The light the part called `name` gives off, if it is a decoration's.
    pub fn glow_of(&self, name: &str) -> Option<Glow> {
        let lit = |color: Rgb, strength: f32| Glow {
            pattern: GlowPattern::Whole,
            color,
            strength,
            ..Glow::default()
        };
        if name == STAR {
            return Some(lit(self.star_color, STAR_GLOW));
        }
        if let Some(i) = LIGHTS.iter().position(|part| *part == name) {
            let color = if self.lights_colored {
                LIGHT_COLORS[i]
            } else {
                self.light_color
            };
            return Some(lit(color, self.light_strength.max(0.0)));
        }
        is_part(name).then(Glow::default)
    }
}

/// Whether the part called `name` is a decoration.
pub fn is_part(name: &str) -> bool {
    name == CAPS
        || name == GARLAND
        || name == STAR
        || BAUBLES.contains(&name)
        || LIGHTS.contains(&name)
}

/// The blown glass of a bauble, which shows the room it hangs in.
fn glass(color: Rgb) -> MaterialSpec {
    MaterialSpec {
        texture: TextureSpec::Glass { color },
        roughness: 0.1,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// Lacquer or metal of one colour: smooth, and shiny.
fn gloss(color: Rgb, roughness: f32) -> MaterialSpec {
    MaterialSpec {
        texture: TextureSpec::Lacquer { color },
        roughness,
        thin: false,
        glow: Glow::default(),
        look: Look::default(),
    }
}

/// A joint of a branch that a garland can lie on.
pub(crate) struct Hang {
    pos: Vec3,
    wind: Wind,
    /// Whether this level of detail draws the branch.
    drawn: bool,
}

/// Hangs baubles and lights on the branch `path`, which is branch `branch` of ring
/// `ring`, `up` of the way up the crown (0 the lowest ring, 1 the top), and notes
/// where a garland can lie on it. Called where the branch's cones are built, so that
/// a level of detail leaves the decorations out with the branch, and draws them into
/// its cards where it draws the branch as cards.
///
/// `end` is which way the branch points at its end and how long the card is that
/// ends it, for a branch that ends in one: `twig` then draws a twig of the branch's
/// wood under that card, from the first point to the second, and the outermost
/// bauble, the garland and some of the lights are on it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dress(
    out: &mut Builder,
    f: &Festive,
    seed: u32,
    (ring, branch): (u32, u32),
    up: f32,
    path: &[TubePoint],
    phase: f32,
    detail: f32,
    end: Option<(Vec3, f32)>,
    twig: &mut dyn FnMut(&mut Builder, TubePoint, TubePoint),
    hangs: &mut Vec<Hang>,
) {
    let joints = path.len().saturating_sub(1);
    if joints == 0 {
        return;
    }
    let mut r = Rng::new(
        u64::from(seed) ^ FESTIVE_SEED ^ (u64::from(ring) << 40) ^ (u64::from(branch) << 24),
    );
    let length: f32 = path.windows(2).map(|p| p[0].pos.distance(p[1].pos)).sum();
    let wind = |j: usize| Wind::new(path[j].sway, 0.0, phase).with_limb(path[j].limb);
    let joint = |s: f32| ((s * joints as f32).round() as usize).clamp(1, joints);

    // The twig moves as the branch's last joint does: so does all that is on it,
    // wherever on it that is.
    let last = path[joints];
    let hanger = end.filter(|&(_, card)| card > 0.0).map(|(dir, card)| {
        let dir = (dir.normalize_or(Vec3::X) - Vec3::Y * HANGER.2).normalize_or(Vec3::X);
        let tip = last.pos + dir * card * HANGER.0;
        twig(
            out,
            TubePoint {
                radius: HANGER.1.max(last.radius),
                ..last
            },
            TubePoint {
                pos: tip,
                radius: 0.0,
                ..last
            },
        );
        tip
    });
    let on_twig = |s: f32| hanger.map(|tip| last.pos.lerp(tip, s.clamp(0.0, 1.0)));

    if f.garland > 0.0 {
        let j = joint(GARLAND_AT);
        hangs.push(Hang {
            pos: on_twig(GARLAND_ON_TWIG).unwrap_or(path[j].pos),
            wind: wind(if hanger.is_some() { joints } else { j }),
            drawn: !out.muted,
        });
    }

    if f.baubles > 0.0 {
        let want = length * f.baubles;
        let count = want as u32 + u32::from(r.chance(want.fract()));
        let mut taken = vec![false; joints + 1];
        for k in 0..count {
            let s = BAUBLE_FROM + (1.0 - BAUBLE_FROM) * (k as f32 + r.f32()) / count as f32;
            let j = joint(s);
            let radius = 0.5
                * f.bauble_size
                * (BAUBLE_TOP + (1.0 - BAUBLE_TOP) * (1.0 - up.clamp(0.0, 1.0)))
                * r.range(0.85, 1.1);
            let thread = radius * r.range(0.45, 0.8);
            let second = r.chance(0.5);
            // The last of them hangs from the end of the twig, out where it shows.
            let outer = on_twig(1.0).filter(|_| k + 1 == count);
            // One to a joint: two would hang in each other.
            if outer.is_none() && std::mem::replace(&mut taken[j], true) {
                continue;
            }
            let (at, j, radius) = match outer {
                Some(tip) => (tip, joints, radius * BAUBLE_OUTER),
                None => (path[j].pos, j, radius),
            };
            let (part, color) = if second {
                (BAUBLES[1], f.bauble_accent)
            } else {
                (BAUBLES[0], f.bauble_color)
            };
            out.part(part, || glass(color)).ellipsoid(
                at - Vec3::Y * (thread + radius),
                Vec3::splat(radius),
                Vec3::Y,
                detailed(6.0, detail, 3),
                detailed(10.0, detail, 5),
                wind(j),
            );
            // Its thread, from inside the wood down into the cap, and the cap, a
            // short brass collar on the top of the ball.
            let caps = out.part(CAPS, || gloss(CAP_COLOR, 0.3));
            caps.ellipsoid(
                at - Vec3::Y * thread * 0.5,
                Vec3::new(radius * 0.035, thread * 0.5 + radius * 0.1, radius * 0.035),
                Vec3::Y,
                2,
                3,
                wind(j),
            );
            caps.ellipsoid(
                at - Vec3::Y * (thread + radius * 0.02),
                Vec3::new(radius * 0.2, radius * 0.13, radius * 0.2),
                Vec3::Y,
                2,
                5,
                wind(j),
            );
        }
    }

    if f.lights > 0.0 {
        // The string runs out along the twig too.
        let twig_share = hanger.map_or(0.0, |tip| last.pos.distance(tip) / length.max(1e-3));
        let want = length * (1.0 + twig_share) * f.lights;
        let count = want as u32 + u32::from(r.chance(want.fract()));
        for k in 0..count {
            let s =
                LIGHT_FROM + (1.0 + twig_share - LIGHT_FROM) * (k as f32 + r.f32()) / count as f32;
            let aside = r.unit_vec3();
            let colour = r.below(LIGHTS.len() as u32) as usize;
            let part = if f.lights_colored { colour } else { 0 };
            let (at, j) = match on_twig((s - 1.0) / twig_share.max(1e-3)).filter(|_| s > 1.0) {
                Some(at) => (at, joints),
                None => {
                    let j = joint(s.min(1.0));
                    (path[j].pos, j)
                }
            };
            // The bulb stands on the wood, its foot inside it.
            let axis = (Vec3::Y + aside * 0.7).normalize_or(Vec3::Y);
            out.part(LIGHTS[part], || gloss([1.0, 0.96, 0.88], 0.4))
                .diamond(at + axis * BULB * 0.7, BULB, axis, wind(j));
        }
    }
}

/// Winds the garland round the tree: from the highest of `hangs` down to the lowest,
/// `f.garland` times round, from branch to branch. Which branches it lies on is
/// settled on the whole tree; a level of detail that leaves some of them out hangs it
/// from the rest.
pub(crate) fn garland(out: &mut Builder, f: &Festive, seed: u32, hangs: &[Hang]) {
    if f.garland <= 0.0 || hangs.len() < 2 {
        return;
    }
    let mut r = Rng::new(u64::from(seed) ^ FESTIVE_SEED.rotate_left(17));
    // Round the trunk: angle, height and distance from it.
    let round = |p: Vec3| (p.z.atan2(p.x), p.y, p.x.hypot(p.z));
    let (mut top, mut foot) = (f32::MIN, f32::MAX);
    for hang in hangs {
        top = top.max(hang.pos.y);
        foot = foot.min(hang.pos.y);
    }
    let widest = hangs
        .iter()
        .map(|hang| round(hang.pos).2)
        .fold(0.0, f32::max);
    let turns = f.garland.min(40.0);
    let steps = (turns * GARLAND_STEPS).ceil().max(2.0) as u32;
    let start = r.f32() * TAU;
    let mut used = vec![false; hangs.len()];
    let mut route: Vec<usize> = Vec::new();
    for k in 0..=steps {
        let along = k as f32 / steps as f32;
        let (angle, height) = (start + along * turns * TAU, top - (top - foot) * along);
        // The nearest branch to where the garland should pass, if one is near.
        let nearest = hangs
            .iter()
            .enumerate()
            .filter(|&(i, _)| !used[i])
            .map(|(i, hang)| {
                let (a, y, out_from) = round(hang.pos);
                let turn = (a - angle + PI).rem_euclid(TAU) - PI;
                (i, (turn * out_from).hypot((y - height) * 1.5))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, away)) = nearest
            && away < 0.6 * widest
        {
            used[i] = true;
            route.push(i);
        }
    }
    let drawn: Vec<&Hang> = route
        .iter()
        .map(|&i| &hangs[i])
        .filter(|hang| hang.drawn)
        .collect();
    let material = || MaterialSpec {
        texture: TextureSpec::Tinsel {
            color: f.garland_color,
        },
        // Foil: it glints.
        roughness: 0.25,
        thin: true,
        glow: Glow::default(),
        look: Look::default(),
    };
    for pair in drawn.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let (a0, y0, d0) = round(from.pos);
        let (a1, y1, d1) = round(to.pos);
        let turn = (a1 - a0 + PI).rem_euclid(TAU) - PI;
        if turn.abs() > GARLAND_REACH * TAU {
            continue;
        }
        // Along the crown's surface from one branch to the other, sagging between.
        let chord = from.pos.distance(to.pos);
        let pieces = ((chord / (TINSEL.1 * TINSEL_PIECE)).round() as u32).max(1);
        let at = |s: f32| {
            let (a, d) = (a0 + turn * s, d0 + (d1 - d0) * s);
            let sag = GARLAND_SAG * chord * 4.0 * s * (1.0 - s);
            Vec3::new(a.cos() * d, y0 + (y1 - y0) * s - sag, a.sin() * d)
        };
        let mesh = out.part(GARLAND, material);
        for pos in [from.pos, to.pos] {
            mesh.anchors.push(Anchor { pos, thick: false });
        }
        // Each picture of tinsel is three strips crossed a third of a turn apart: a
        // brush round its string, which shows as wide from every side.
        for piece in 0..pieces {
            let ends = [piece, piece + 1].map(|k| k as f32 / pieces as f32);
            // Each piece goes on through the picture where the last one stopped, and
            // back again from its end: the strands never jump at a joint.
            let through = |k: u32| match k % 4 {
                0 => 0.0,
                2 => 1.0,
                _ => 0.5,
            };
            let shown = [through(piece), through(piece + 1)];
            let dir = (at(ends[1]) - at(ends[0])).normalize_or(Vec3::X);
            let level = dir.cross(Vec3::Y).normalize_or(Vec3::X);
            let upright = level.cross(dir).normalize_or(Vec3::Y);
            let spoke = |turn: f32| level * turn.cos() + upright * turn.sin();
            for third in 0..3 {
                let turn = third as f32 * PI / 3.0;
                let (side, normal) = (spoke(turn), spoke(turn + PI / 2.0));
                let points = [0, 1]
                    .map(|end| (ends[end], shown[end]))
                    .map(|(s, v)| StripPoint {
                        // Where it lies on a branch it is the branch's; between two it
                        // swings with both, and trembles.
                        pos: if s <= 0.0 {
                            from.pos
                        } else if s >= 1.0 {
                            to.pos
                        } else {
                            at(s)
                        },
                        side: side * TINSEL.0,
                        normal,
                        v,
                        wind: Wind {
                            sway: from.wind.sway + (to.wind.sway - from.wind.sway) * s,
                            flutter: 1.2 * s * (1.0 - s),
                            phase: from.wind.phase + (to.wind.phase - from.wind.phase) * s,
                            limb: from.wind.limb.lerp(to.wind.limb, s),
                        },
                    });
                mesh.strip(&points, (0.0, 1.0));
            }
        }
    }
}

/// Sets the star on the top of the trunk at `top`, which does not sway. It stands on
/// a socket that goes down over the leader.
pub(crate) fn star(out: &mut Builder, f: &Festive, seed: u32, top: Vec3) {
    if f.star <= 0.0 {
        return;
    }
    let mut r = Rng::new(u64::from(seed) ^ FESTIVE_SEED.rotate_left(31));
    let reach = 0.5 * f.star;
    let facing = r.f32() * TAU;
    let across = Vec3::new(facing.cos(), 0.0, facing.sin());
    let front = Vec3::new(-facing.sin(), 0.0, facing.cos());
    let centre = top + Vec3::Y * reach * 0.45;
    let wind = Wind::new(0.0, 0.0, 0.0);
    let material = || gloss(f.star_color, 0.25);
    // The socket: a short cone from below the top of the leader into the star.
    let socket = [(-0.75, 0.1), (0.0, 0.07)].map(|(down, radius): (f32, f32)| TubePoint {
        pos: centre + Vec3::Y * reach * down,
        radius: reach * radius,
        sway: 0.0,
        limb: crate::meshdata::Limb::ZERO,
    });
    let mesh = out.part(STAR, material);
    mesh.tube(&socket, 5, Vec2::new(1.0, 1.0), 0.0, 0.0);
    mesh.anchors.push(Anchor {
        pos: top,
        thick: true,
    });
    // Ten corners round, by turns a point and a valley; each face is a flat triangle
    // from two of them to the middle of the front or the back.
    let corner = |k: u32| {
        let a = k as f32 / 10.0 * TAU;
        let out_to = if k.is_multiple_of(2) {
            reach
        } else {
            reach * STAR_INNER
        };
        centre + (across * a.sin() + Vec3::Y * a.cos()) * out_to
    };
    let first = mesh.positions.len() as u32;
    for (side, turned) in [(1.0, false), (-1.0, true)] {
        let middle = centre + front * side * f.star * STAR_DEEP;
        for k in 0..10 {
            let (a, b) = (corner(k), corner((k + 1) % 10));
            let (a, b) = if turned { (b, a) } else { (a, b) };
            let normal = (a - middle).cross(b - middle).normalize_or(front * side);
            let uv = |p: Vec3| {
                Vec2::new(
                    0.5 + 0.5 * (p - centre).dot(across) / reach,
                    0.5 - 0.5 * (p - centre).dot(Vec3::Y) / reach,
                )
            };
            let corners = [middle, a, b].map(|p| mesh.vertex(p, normal, uv(p), wind));
            mesh.triangle(corners[0], corners[1], corners[2]);
        }
    }
    let last = mesh.positions.len() as u32;
    mesh.fixed.extend(first..last);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_wears_nothing_unless_asked_to() {
        let plain = Festive::default();
        assert!(!plain.on());
        for name in BAUBLES.iter().chain(&LIGHTS).chain(&[CAPS, GARLAND, STAR]) {
            assert!(is_part(name), "{name}");
            assert!(plain.glow_of(name).is_some(), "{name}");
        }
        assert!(!is_part("cones"));
        assert!(plain.glow_of("needles").is_none());
    }

    #[test]
    fn lights_and_the_star_shine_and_baubles_do_not() {
        let f = Festive {
            lights: 8.0,
            star: 0.2,
            ..Festive::default()
        };
        assert!(f.on());
        let lights = f.glow_of(LIGHTS[0]).unwrap();
        assert!(lights.is_on());
        assert_eq!(lights.color, f.light_color);
        // One colour unless asked for four: every part of lights then has its own.
        assert_eq!(f.glow_of(LIGHTS[2]).unwrap().color, f.light_color);
        let colored = Festive {
            lights_colored: true,
            ..f
        };
        let colors: Vec<Rgb> = LIGHTS
            .iter()
            .map(|part| colored.glow_of(part).unwrap().color)
            .collect();
        assert!(colors.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(f.glow_of(STAR).unwrap().is_on());
        assert!(!f.glow_of(BAUBLES[0]).unwrap().is_on());
        assert!(!f.glow_of(GARLAND).unwrap().is_on());
    }
}
