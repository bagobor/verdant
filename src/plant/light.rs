//! The light inside a crown: how much of the open sky still reaches a place after the
//! foliage above it has taken its share.
//!
//! The crown is cut into cells. Each cell holds the leaf area inside it, as a share of
//! the cell's footprint (its leaf area index). Light falls from the whole sky, so what
//! shades a place is the foliage in a cone above it: layer by layer, going down, a cell
//! takes on the mean of the nine cells above it. What is left of the light after
//! passing leaf area index L is exp(−k L) (Monsi and Saeki's use of the Beer–Lambert
//! law), with k ≈ 0.5 for leaves at all angles.

use bevy::math::Vec3;

/// Share of the light a leaf area index of 1 takes away, as the exponent k in exp(−k L).
const EXTINCTION: f32 = 0.5;
/// The longest side of the crown, in cells.
const CELLS: f32 = 28.0;
/// The most leaf area a crown holds over the ground it covers. Closed broadleaf stands
/// reach a leaf area index of about 5; past that the lowest leaves cost more than they
/// earn. A generated crown that is denser is taken to be that dense and no more: its
/// leaf cards overlap, and the cards of a bare plant are only a guess.
const DENSEST: f32 = 5.0;

/// A piece of foliage: where it is and how much leaf area it has, m².
#[derive(Clone, Copy)]
pub(crate) struct Foliage {
    pub pos: Vec3,
    pub area: f32,
    /// The branch (by the order in which branches are grown) that carries it.
    pub twig: usize,
}

pub(crate) struct Canopy {
    min: Vec3,
    cell: f32,
    dims: [usize; 3],
    /// Leaf area index of each cell.
    own: Vec<f32>,
    /// Leaf area index of the foliage in the cone above each cell.
    above: Vec<f32>,
    /// What the leaf area of every piece of foliage is multiplied by, to keep the crown
    /// below `DENSEST`.
    thinning: f32,
}

impl Canopy {
    /// The crown made of `foliage`, leaving out the pieces for which `skip` holds.
    pub fn new(foliage: &[Foliage], skip: impl Fn(&Foliage) -> bool) -> Self {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for f in foliage {
            min = min.min(f.pos);
            max = max.max(f.pos);
        }
        if foliage.is_empty() {
            (min, max) = (Vec3::ZERO, Vec3::ZERO);
        }
        let cell = ((max - min).max_element() / CELLS).max(0.01);
        // A cell of margin all around, so that every look-up has neighbours.
        let min = min - Vec3::splat(cell * 1.5);
        let size = (max - min) / cell;
        let dims = [
            size.x.ceil() as usize + 2,
            size.y.ceil() as usize + 2,
            size.z.ceil() as usize + 2,
        ];
        let mut canopy = Self {
            min,
            cell,
            dims,
            own: vec![0.0; dims[0] * dims[1] * dims[2]],
            above: vec![0.0; dims[0] * dims[1] * dims[2]],
            thinning: 1.0,
        };
        // The leaf area over each cell of ground the crown covers, all foliage counted.
        let mut columns = vec![0.0f32; dims[0] * dims[2]];
        for f in foliage {
            let [x, _, z] = canopy.cell_of(f.pos);
            columns[z * dims[0] + x] += f.area / (cell * cell);
        }
        let covered = columns.iter().filter(|&&c| c > 0.0).count().max(1) as f32;
        let mean = columns.iter().sum::<f32>() / covered;
        canopy.thinning = (DENSEST / mean.max(1e-6)).min(1.0);
        for f in foliage {
            if !skip(f) {
                let i = canopy.index(canopy.cell_of(f.pos));
                canopy.own[i] += canopy.thinning * f.area / (cell * cell);
            }
        }
        // Layer by layer from the top, each cell takes the mean of the nine cells above
        // it. The layer above is copied into `ring`, which has a cell of zeros all
        // around, so no look-up has to test whether its cell is in the grid. The nine
        // are added in the same order as without it; a cell missing at the edge adds
        // +0.0, which changes no bit of a sum that is not negative.
        let (w, d) = (dims[0], dims[2]);
        let rw = w + 2;
        let mut ring = vec![0.0f32; rw * (d + 2)];
        for y in (0..dims[1] - 1).rev() {
            for z in 0..d {
                let from = ((y + 1) * d + z) * w;
                for x in 0..w {
                    ring[(z + 1) * rw + x + 1] = canopy.own[from + x] + canopy.above[from + x];
                }
            }
            for z in 0..d {
                let rows = [z * rw, (z + 1) * rw, (z + 2) * rw];
                let to = (y * d + z) * w;
                for (x, above) in canopy.above[to..to + w].iter_mut().enumerate() {
                    let mut sum = 0.0;
                    for row in rows {
                        for dx in 0..3 {
                            sum += ring[row + x + dx];
                        }
                    }
                    *above = sum / 9.0;
                }
            }
        }
        canopy
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (y * self.dims[2] + z) * self.dims[0] + x
    }

    fn cell_of(&self, pos: Vec3) -> [usize; 3] {
        let p = (pos - self.min) / self.cell;
        [
            (p.x.max(0.0) as usize).min(self.dims[0] - 1),
            (p.y.max(0.0) as usize).min(self.dims[1] - 1),
            (p.z.max(0.0) as usize).min(self.dims[2] - 1),
        ]
    }

    /// Leaf area index of the foliage that shades `pos`, between the eight cells
    /// around it.
    fn shade(&self, pos: Vec3) -> f32 {
        let p = (pos - self.min) / self.cell - Vec3::splat(0.5);
        let base = p.floor();
        let k = p - base;
        let mut sum = 0.0;
        for (dx, wx) in [(0.0, 1.0 - k.x), (1.0, k.x)] {
            for (dy, wy) in [(0.0, 1.0 - k.y), (1.0, k.y)] {
                for (dz, wz) in [(0.0, 1.0 - k.z), (1.0, k.z)] {
                    let c = base + Vec3::new(dx, dy, dz);
                    // Above the crown and beside it there is nothing in the way.
                    if c.x < 0.0
                        || c.y < 0.0
                        || c.z < 0.0
                        || c.x >= self.dims[0] as f32
                        || c.y >= self.dims[1] as f32
                        || c.z >= self.dims[2] as f32
                    {
                        continue;
                    }
                    let i = self.index([c.x as usize, c.y as usize, c.z as usize]);
                    sum += wx * wy * wz * self.above[i];
                }
            }
        }
        sum
    }

    /// The share of the open sky's light, 0 to 1, that reaches a piece of foliage:
    /// what the foliage above it lets through, and half of what shares its cell.
    pub fn light_on(&self, f: &Foliage) -> f32 {
        let beside = self.own[self.index(self.cell_of(f.pos))]
            - self.thinning * f.area / (self.cell * self.cell);
        (-EXTINCTION * (self.shade(f.pos) + 0.5 * beside.max(0.0))).exp()
    }

    /// The share of the open sky's light, 0 to 1, that reaches the point `pos`: what the
    /// foliage above it lets through, and half of what shares its cell.
    pub fn light_at(&self, pos: Vec3) -> f32 {
        // Below the crown, the trunk is in the shade of all of it.
        let pos = pos.max(Vec3::new(f32::MIN, self.min.y + 0.5 * self.cell, f32::MIN));
        let beside = self.own[self.index(self.cell_of(pos))];
        (-EXTINCTION * (self.shade(pos) + 0.5 * beside)).exp()
    }

    /// Where it gets brighter from `pos`: a vector towards less shade, as long as the
    /// share of the light (0 to 1) that is gained over the width of one cell.
    pub fn brighter(&self, pos: Vec3) -> Vec3 {
        let d = self.cell;
        let light = |offset: Vec3| (-EXTINCTION * self.shade(pos + offset)).exp();
        Vec3::new(
            light(Vec3::X * d) - light(-Vec3::X * d),
            light(Vec3::Y * d) - light(-Vec3::Y * d),
            light(Vec3::Z * d) - light(-Vec3::Z * d),
        ) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(height: f32, area: f32, twig: usize) -> Vec<Foliage> {
        let mut out = Vec::new();
        for x in -10..=10 {
            for z in -10..=10 {
                out.push(Foliage {
                    pos: Vec3::new(x as f32 * 0.1, height, z as f32 * 0.1),
                    area,
                    twig,
                });
            }
        }
        out
    }

    #[test]
    fn foliage_below_a_layer_of_leaves_gets_the_light_that_layer_lets_through() {
        // Two flat layers of leaves, one metre apart, each with a leaf area index of 1
        // (0.01 m² on every 0.1 m × 0.1 m).
        let mut foliage = layer(2.0, 0.01, 0);
        foliage.extend(layer(1.0, 0.01, 1));
        let canopy = Canopy::new(&foliage, |_| false);
        let middle = |twig: usize| {
            *foliage
                .iter()
                .find(|f| f.twig == twig && f.pos.x == 0.0 && f.pos.z == 0.0)
                .unwrap()
        };
        let top = canopy.light_on(&middle(0));
        let bottom = canopy.light_on(&middle(1));
        // The top layer is shaded only by its own neighbours; the bottom one also by
        // all of the top one: exp(−0.5 · 1) of the light is left.
        assert!(top > 0.55, "{top}");
        let through = bottom / top;
        assert!((through - (-0.5f32).exp()).abs() < 0.08, "{through}");
        // Without the top layer the bottom one is as bright as the top one was.
        let alone = Canopy::new(&foliage, |f| f.twig == 0);
        assert!((alone.light_on(&middle(1)) - top).abs() < 0.05);
        // A point well below both layers is in the shade of both, as the trunk under
        // a crown is; one above them is in the open.
        let under = canopy.light_at(Vec3::new(0.0, -3.0, 0.0));
        assert!(under < bottom, "{under} {bottom}");
        assert!(canopy.light_at(Vec3::new(0.0, 5.0, 0.0)) > 0.99);
        // Under the edge of the top layer it gets brighter outwards.
        let towards = canopy.brighter(Vec3::new(0.9, 1.5, 0.0));
        assert!(towards.x > 0.01, "{towards}");
    }
}
