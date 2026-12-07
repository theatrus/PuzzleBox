//! Maze on a periodic lattice. One sector is repeated for each matching nub.
use rand::Rng;
use rand::seq::IndexedRandom;

pub type Point = [f64; 2]; // circumferential distance, height in mm
pub type Segment = [Point; 2];

pub struct Maze {
    pub grooves: Vec<Segment>,
    pub entry: f64,
    pub circumference: f64,
}

pub struct Grid {
    pub columns: usize,
    pub rise: isize,
    pub pitch: f64,
    pub step: f64,
    pub park: f64,
    pub top: f64,
    pub mouth: f64,
    pub complexity: i32,
    pub signature: bool,
    pub vertical_park: bool,
    pub test: bool,
}

impl Grid {
    pub fn generate(&self, rng: &mut impl Rng) -> Maze {
        let cols = self.columns;
        let rows = ((self.top - self.park) / self.step).ceil() as usize + 1;
        let mut distance = vec![None; cols * rows];
        let mut active = vec![(0_isize, 0_isize)];
        let mut grooves = vec![];
        let mut exit = (0, 0);
        let mut longest = 0;
        let point = |x: isize, y: isize| {
            [
                x as f64 * self.pitch,
                self.park + (y as f64 + x as f64 * self.rise as f64 / cols as f64) * self.step,
            ]
        };
        if self.test {
            for y in 0..rows {
                for x in 0..cols {
                    let a = point(x as isize, y as isize);
                    let b = point(x as isize + 1, y as isize);
                    if a[1] >= self.park && b[1] <= self.top {
                        grooves.push([a, b]);
                    }
                }
            }
            grooves.push([[0.0, self.park], [0.0, self.mouth + self.step]]);
            return Maze {
                grooves,
                entry: 0.0,
                circumference: self.pitch * cols as f64,
            };
        }
        distance[0] = Some(0);
        if self.signature && !self.vertical_park {
            // RevK's A at the park point, with the left leg ending at (0, 0).
            let outline = [(0, 0), (1, 0), (2, 0), (2, 1), (1, 1), (0, 1)];
            for (depth, &(x, y)) in outline.iter().enumerate() {
                distance[y as usize * cols + x as usize] = Some(depth);
            }
            for [(ax, ay), (bx, by)] in outline.array_windows() {
                grooves.push([point(*ax, *ay), point(*bx, *by)]);
            }
            grooves.push([point(1, 0), point(1, 1)]);
            active[0] = (0, 1);
        } else if self.vertical_park {
            active[0] = (0, 1);
            distance[cols] = Some(1);
            grooves.push([point(0, 0), point(0, 1)]);
        } else {
            active[0] = (1, 0);
            distance[1] = Some(1);
            grooves.push([point(0, 0), point(1, 0)]);
        }
        while !active.is_empty() {
            let index = if rng.random_range(0..50) < self.complexity.unsigned_abs() {
                active.len() - 1
            } else if self.complexity < 0 {
                0
            } else {
                rng.random_range(0..active.len())
            };
            let (x, y) = active[index];
            let candidates = [(1, 0), (-1, 0), (-1, 0), (0, 1), (0, -1), (0, -1)];
            let available: Vec<_> = candidates
                .into_iter()
                .filter_map(|(dx, dy)| {
                    let raw_x = x + dx;
                    let raw_y = y + dy;
                    let px = raw_x.rem_euclid(cols as isize);
                    let py = raw_y + raw_x.div_euclid(cols as isize) * self.rise;
                    let z = point(raw_x, raw_y)[1];
                    if py < 0 || py >= rows as isize || z < self.park || z > self.top {
                        return None;
                    }
                    let index = py as usize * cols + px as usize;
                    distance[index]
                        .is_none()
                        .then_some((raw_x, raw_y, px, py, index))
                })
                .collect();
            if let Some(&(raw_x, raw_y, px, py, target)) = available.choose(rng) {
                let depth = distance[y as usize * cols + x as usize].unwrap() + 1;
                distance[target] = Some(depth);
                let p = point(raw_x, raw_y);
                grooves.push([point(x, y), p]);
                if p[1] + self.step > self.top && depth > longest {
                    exit = (px, py);
                    longest = depth;
                }
                active.push((px, py));
            } else {
                active.remove(index);
            }
        }
        let p = point(exit.0, exit.1);
        grooves.push([p, [p[0], self.mouth + self.step]]);
        Maze {
            grooves,
            entry: p[0],
            circumference: self.pitch * cols as f64,
        }
    }
}

impl Maze {
    /// Cache local groove segments for each mesh column, including periodic copies.
    pub fn at_column(&self, x: f64, reach: f64) -> impl Iterator<Item = Segment> + '_ {
        let x = x.rem_euclid(self.circumference);
        self.grooves.iter().flat_map(move |&[a, b]| {
            [-self.circumference, 0.0, self.circumference]
                .into_iter()
                .filter_map(move |shift| {
                    let ax = a[0] + shift - x;
                    let bx = b[0] + shift - x;
                    (ax.min(bx) <= reach && ax.max(bx) >= -reach)
                        .then_some([[ax, a[1]], [bx, b[1]]])
                })
        })
    }
}

pub fn distance(z: f64, [a, b]: Segment) -> f64 {
    let [x, y] = offset(z, [a, b]);
    x.hypot(y)
}

pub fn offset(z: f64, [a, b]: Segment) -> Point {
    let dx = b[0] - a[0];
    let dz = b[1] - a[1];
    let t = ((-a[0] * dx + (z - a[1]) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
    [a[0] + dx * t, z - a[1] - dz * t]
}
