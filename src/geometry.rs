use crate::Options;
use crate::marking::{Mark, Markings};
use crate::maze::{self, Grid, Maze, Segment};
use crate::mesh::Mesh;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::f64::consts::{PI, TAU};

struct Joint {
    maze: Maze,
    track_radius: f64,
    inner_groove: bool,
    park: f64,
    detent: [f64; 2],
    nub_z: f64,
}

struct Part {
    height: f64,
    inner: f64,
    outer: f64,
    shoulder: Option<f64>,
    faceted: bool,
}

pub fn generate(o: &Options, seed: u64) -> Result<Vec<Mesh>, String> {
    let count = usize::from(o.parts);
    if o.part > count {
        return Err("the requested part exceeds the number of components".into());
    }
    let positive = [
        o.core_diameter,
        o.core_height,
        o.base_height,
        o.base_thickness,
        o.part_thickness,
        o.maze_thickness,
        o.maze_step,
        o.clearance,
    ];
    let nonnegative = [
        o.base_gap,
        o.core_gap,
        o.maze_margin,
        o.nub_r_clearance,
        o.nub_z_clearance,
        o.outer_round,
        o.grip_depth,
        o.text_depth,
        o.text_side_scale,
        o.logo_depth,
        o.park_thickness,
    ];
    if positive.into_iter().any(|v| !(0.05..=300.0).contains(&v))
        || nonnegative.into_iter().any(|v| !(0.0..=300.0).contains(&v))
    {
        return Err("dimensions must be finite and between 0 and 300 mm (at least 0.05 for required dimensions)".into());
    }
    if o.base_height <= o.base_thickness || o.outer_sides == 1 || o.outer_sides == 2 {
        return Err(
            "base height must exceed floor thickness and outer sides must be 0 or at least 3"
                .into(),
        );
    }
    if !o.helix.is_multiple_of(o.nubs) {
        return Err("helix rise must be divisible by the number of nubs".into());
    }
    if o.nub_r_clearance >= 0.8 * o.maze_thickness || o.nub_z_clearance >= o.maze_step * 0.70 {
        return Err("nub clearance must leave a positive nub".into());
    }
    if o.park_thickness > o.maze_thickness / 2.0 {
        return Err("the parking ridge cannot exceed half the maze depth".into());
    }

    if o.text_side.is_some() && o.outer_sides == 0 {
        return Err("side engraving needs a polygonal exterior".into());
    }
    let markings = Markings::new(o)?;
    let clearance = if o.resin {
        o.clearance / 2.0
    } else {
        o.clearance
    };
    let inner_groove = |i: usize| o.inside ^ (o.flip && i % 2 == 1);
    let seat = o.base_height;
    let setback = o.maze_step * 0.65;
    let plug_height = seat + 6.0 * o.maze_step + o.maze_margin;
    let first_height = if o.core_solid {
        plug_height
    } else {
        o.core_height + o.base_thickness
    };
    let second_height = if o.core_solid {
        first_height - seat + o.base_thickness + o.core_height + o.core_gap
    } else {
        first_height + o.core_gap
    };
    let mut parts = Vec::with_capacity(count);
    for i in 0..count {
        let height = match i {
            0 => first_height,
            _ => second_height + (i - 1) as f64 * (o.base_thickness + o.base_gap),
        };
        let inner = if i == 0 {
            if o.core_solid {
                0.0
            } else {
                o.core_diameter / 2.0
            }
        } else {
            parts.last().map(|p: &Part| p.outer).unwrap() + clearance
        };
        let backing = if i > 0 && inner_groove(i - 1) {
            o.maze_thickness
        } else {
            0.0
        };
        let outer_track = if i + 1 < count && !inner_groove(i) {
            o.maze_thickness
        } else {
            0.0
        };
        let outer = if i == 0 && o.core_solid {
            o.core_diameter / 2.0 + outer_track
        } else {
            inner + backing + o.part_thickness + outer_track
        };
        parts.push(Part {
            height,
            inner,
            outer,
            shoulder: None,
            faceted: i + 1 == count,
        });
    }
    for i in 0..count - 1 {
        // Hidden shoulders engage the next rim but fit past the following
        // layer's nubs. The exposed grip matches the outermost shell.
        let outer = &parts[i + 1];
        parts[i].shoulder = Some(if i + 2 == count {
            outer.outer
        } else if o.base_wide {
            let nub_reach = if inner_groove(i + 1) {
                0.0
            } else {
                o.maze_thickness * 0.8 - o.nub_r_clearance + clearance / 2.0
            };
            (outer.outer - nub_reach).max(outer.inner + o.part_thickness / 2.0)
        } else {
            outer.inner + o.part_thickness / 2.0
        });
        parts[i].faceted = i + 2 == count;
    }

    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut joints = Vec::with_capacity(count - 1);
    for (i, pair) in parts.windows(2).enumerate() {
        let [male, female] = pair else { unreachable!() };
        let inside = inner_groove(i);
        let track_radius = if inside { female.inner } else { male.outer };
        let nub_z = if inside { male.height } else { female.height } - setback;
        // In the closed position, the female rim seats against the male
        // shoulder. Flipping the female maps z to female.height + seat - z.
        let park = female.height + seat - nub_z;
        let track_height = if inside { female.height } else { male.height };
        let lead = o.maze_margin.max(o.maze_step);
        let top = track_height - lead;
        let columns = (TAU * track_radius / f64::from(o.nubs) / o.maze_step).floor() as usize;
        if columns < 4 || top - park < 2.5 * o.maze_step {
            return Err("each joint must leave room for at least four maze columns and three axial positions".into());
        }
        let rows = ((top - park) / o.maze_step).ceil() as usize + 1;
        if columns.saturating_mul(rows) > 40_000 {
            return Err(
                "maze grid exceeds the size limit; increase the maze step or reduce the dimensions"
                    .into(),
            );
        }
        let pitch = TAU * track_radius / f64::from(o.nubs) / columns as f64;
        if f64::from(o.helix / o.nubs) * o.maze_step / (pitch * columns as f64) > 0.35 {
            return Err("helix is too steep for the specified diameter and maze step".into());
        }
        let maze = Grid {
            columns,
            rise: isize::from(o.helix / o.nubs),
            pitch,
            step: o.maze_step,
            park,
            top,
            mouth: track_height,
            complexity: o.maze_complexity,
            signature: !inside && !o.no_a,
            vertical_park: o.park_vertical,
            test: o.test,
        }
        .generate(&mut rng);
        joints.push(Joint {
            maze,
            track_radius,
            inner_groove: inside,
            park,
            detent: if o.park_vertical {
                [0.0, park + o.maze_step / 2.0]
            } else {
                [
                    pitch / 2.0,
                    park + o.maze_step * f64::from(o.helix / o.nubs) / (2.0 * columns as f64),
                ]
            },
            nub_z,
        });
    }
    let sides = if o.outer_sides >= 3 {
        usize::from(o.outer_sides)
    } else {
        1
    };
    let polygon = if sides > 1 {
        1.0 / (PI / sides as f64).cos()
    } else {
        1.0
    };
    let raised = if o.text_outset {
        o.text_depth.min(o.part_thickness * 0.35)
    } else {
        0.0
    };
    let extent = (parts.last().unwrap().outer + raised) * polygon;
    let spacing = 2.0 * extent + 5.0;
    let layout_columns = (count as f64).sqrt().ceil() as usize;
    let resolution = (o.maze_step / 16.0).min(0.30);
    let mut meshes = Vec::new();
    let mut total_samples = 0;
    eprintln!("Seed {seed}");
    for (i, part) in parts.iter().enumerate() {
        if o.part != 0 && o.part != i + 1 {
            continue;
        }
        let align = if part.faceted { sides } else { 1 };
        let segments = ((TAU * part.shoulder.unwrap_or(part.outer) / resolution).ceil() as usize)
            .max(96)
            .div_ceil(align)
            * align;
        total_samples += segments * (part.height / resolution).ceil() as usize;
        if total_samples > 3_000_000 {
            return Err("model exceeds the mesh size limit; generate individual parts or increase the maze step".into());
        }
        let offset = if o.part == 0 {
            [
                (i % layout_columns) as f64 * spacing,
                (i / layout_columns) as f64 * spacing,
            ]
        } else {
            [0.0, 0.0]
        };
        let inner = i.checked_sub(1).map(|j| &joints[j]);
        let outer = joints.get(i);
        let marks = PartMarks {
            end: markings.end(count - 1 - i),
            floor: markings.floor(o, i + 1 == count),
            sides: if i + 1 == count { &markings.sides } else { &[] },
        };
        meshes.push(build_part(
            o,
            part,
            [inner, outer],
            marks,
            segments,
            offset,
            clearance,
        ));
    }
    for (i, joint) in joints.iter().enumerate() {
        eprintln!(
            "Joint {} entry {:.1}° from park",
            i + 1,
            joint.maze.entry / joint.track_radius * 180.0 / PI
        );
    }
    Ok(meshes)
}

fn profile(distance: f64, flat: f64, blend: f64) -> f64 {
    let t = ((distance - flat) / blend).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

struct Track<'a> {
    joint: &'a Joint,
    groove: bool,
    columns: Vec<Vec<Segment>>,
}

impl<'a> Track<'a> {
    fn new(joint: &'a Joint, outside: bool, count: usize, step: f64) -> Self {
        let groove = outside != joint.inner_groove;
        let columns = if groove {
            (0..count)
                .map(|i| {
                    joint
                        .maze
                        .at_column(
                            TAU * i as f64 / count as f64 * joint.track_radius,
                            step / 2.0,
                        )
                        .collect()
                })
                .collect()
        } else {
            vec![]
        };
        Self {
            joint,
            groove,
            columns,
        }
    }

    fn relief(&self, o: &Options, theta: f64, col: usize, z: f64, clearance: f64) -> f64 {
        let step = o.maze_step;
        let period = self.joint.maze.circumference;
        let arc = theta * self.joint.track_radius;
        if self.groove {
            let groove = o.maze_thickness
                * self.columns[col]
                    .iter()
                    .map(|&edge| {
                        let [x, y] = maze::offset(z, edge);
                        let bevel = if o.symmetric_cut || y <= 0.0 {
                            0.16
                        } else {
                            0.12
                        };
                        profile(x.hypot(y), step * 0.34, step * bevel)
                    })
                    .fold(0.0, f64::max);
            if o.park_thickness == 0.0 || o.test || groove == 0.0 {
                return groove;
            }
            let [x, y] = self.joint.detent;
            let dx = ((arc - x + period / 2.0).rem_euclid(period) - period / 2.0).abs();
            let dz = (z - y).abs();
            let (along, across) = if o.park_vertical { (dz, dx) } else { (dx, dz) };
            (groove
                - o.park_thickness
                    * profile(along, 0.0, step * 0.2)
                    * profile(across, step * 0.33, step * 0.18))
            .max(0.0)
        } else {
            let dx = (arc + period / 2.0).rem_euclid(period) - period / 2.0;
            let dz = (z - self.joint.nub_z) * step / (step - o.nub_z_clearance);
            (o.maze_thickness * 0.8 - o.nub_r_clearance + clearance)
                * profile(dx.hypot(dz), step * 0.12, step * 0.15)
        }
    }
}

struct PartMarks<'a> {
    end: Option<&'a Mark>,
    floor: Option<(&'a Mark, f64)>,
    sides: &'a [Option<Mark>],
}

fn build_part(
    o: &Options,
    part: &Part,
    [inner, outer]: [Option<&Joint>; 2],
    marks: PartMarks<'_>,
    count: usize,
    offset: [f64; 2],
    clearance: f64,
) -> Mesh {
    let mut mesh = Mesh::default();
    let step = o.maze_step;
    let resolution = (step / 16.0).min(0.30);
    let center = |z| [offset[0] as f32, offset[1] as f32, z as f32];
    let mut surface = |outside: bool, track: Option<Track<'_>>| {
        let mut rings = vec![];
        let low = if outside { 0.0 } else { o.base_thickness };
        let high = part.height;
        let shoulder = if outside { part.shoulder } else { None };
        let start = if shoulder.is_some() {
            o.base_height
        } else {
            low
        };
        let bevel = if outside && part.faceted {
            o.outer_round
                .min(o.part_thickness * 0.8)
                .min(o.base_thickness * 0.8)
        } else {
            0.0
        };
        if shoulder.is_some() {
            rings.push((low, true));
            if bevel > 0.0 {
                rings.push((bevel, true));
            }
            if o.grip_depth > 0.0 {
                rings.push((o.base_height / 2.0, true));
            }
            rings.push((start, true));
            rings.sort_by(|a, b| a.0.total_cmp(&b.0));
            rings.dedup_by(|a, b| a.0 as f32 == b.0 as f32);
        }
        let mut heights = vec![start, high];
        if shoulder.is_none() && bevel > 0.0 {
            heights.push(bevel);
        }
        if let Some(track) = &track {
            let (a, b) = if track.groove {
                (track.joint.park - step / 2.0, high)
            } else {
                (
                    track.joint.nub_z - step / 2.0,
                    track.joint.nub_z + step / 2.0,
                )
            };
            let (a, b) = (a.max(start), b.min(high));
            if a < b {
                let rows = ((b - a) / resolution).ceil() as usize;
                heights.extend((0..=rows).map(|j| (b - a).mul_add(j as f64 / rows as f64, a)));
            }
        }
        let side_height = (high * 0.40).min(part.outer * 0.8);
        let side_center = high / 2.0;
        if outside && !marks.sides.is_empty() {
            let rows = (side_height / resolution).ceil() as usize;
            heights.extend(
                (0..=rows).map(|j| side_center + side_height * (j as f64 / rows as f64 - 0.5)),
            );
        }
        heights.sort_by(f64::total_cmp);
        heights.dedup_by(|a, b| *a as f32 == *b as f32);
        rings.extend(heights.into_iter().map(|z| (z, false)));
        if !outside {
            rings.reverse();
        }
        let first = mesh.vertices.len();
        let mut last = first;
        for (j, (z, on_grip)) in rings.into_iter().enumerate() {
            last = mesh.vertices.len();
            for col in 0..count {
                let theta = TAU * col as f64 / count as f64;
                let facet = outside && part.faceted && (on_grip || shoulder.is_none());
                let polygon = if facet && o.outer_sides > 0 {
                    let sector = TAU / f64::from(o.outer_sides);
                    1.0 / (theta.rem_euclid(sector) - sector / 2.0).cos()
                } else {
                    1.0
                };
                let radius = if on_grip {
                    let recess = if z == o.base_height / 2.0 {
                        o.grip_depth.min(o.part_thickness / 3.0)
                    } else {
                        0.0
                    };
                    (shoulder.unwrap() - (bevel - z).max(0.0) - recess) * polygon
                } else {
                    let base = if outside { part.outer } else { part.inner };
                    let variation = track.as_ref().map_or(0.0, |track| {
                        let sign = if outside == track.groove { -1.0 } else { 1.0 };
                        sign * track.relief(o, theta, col, z, clearance)
                    });
                    let label = if facet
                        && !marks.sides.is_empty()
                        && side_height > 0.0
                        && (z - side_center).abs() <= side_height / 2.0
                    {
                        let sector = TAU / f64::from(o.outer_sides);
                        let face = (theta / sector).floor() as usize;
                        let angle = theta.rem_euclid(sector) - sector / 2.0;
                        marks
                            .sides
                            .get(face)
                            .and_then(Option::as_ref)
                            .map_or(0.0, |mark| {
                                let width = part.outer
                                    * (sector / 2.0).tan()
                                    * (o.text_side_scale / 100.0).clamp(0.01, 1.85);
                                let depth = o.text_depth.min(o.part_thickness * 0.35);
                                mark.relief(
                                    part.outer * angle.tan(),
                                    z - side_center,
                                    width,
                                    side_height * 0.9,
                                    o.text_slow,
                                ) * if o.text_outset { depth } else { -depth }
                            })
                    } else {
                        0.0
                    };
                    (base + variation + label - if facet { (bevel - z).max(0.0) } else { 0.0 })
                        * polygon
                };
                mesh.vertices.push([
                    (offset[0] + radius * theta.cos()) as f32,
                    (offset[1] + radius * theta.sin()) as f32,
                    z as f32,
                ]);
            }
            if j > 0 {
                mesh.connect(last - count, last, count);
            }
        }
        (first, last)
    };
    let (_, rim) = surface(true, outer.map(|j| Track::new(j, true, count, step)));
    let finish_disk = |mesh: &mut Mesh, bound, z, up, mark: Option<(&Mark, f64)>| {
        if let Some((mark, depth)) = mark.filter(|(_, depth)| *depth > 0.0) {
            engrave_disk(
                mesh,
                bound,
                count,
                center(z),
                up,
                (mark, depth.min(o.base_thickness * 0.42), o.text_slow),
            );
        } else {
            mesh.disk(bound, count, center(z), up);
        }
    };
    if part.inner > 0.0 {
        let (inner_rim, floor) = surface(false, inner.map(|j| Track::new(j, false, count, step)));
        mesh.connect(rim, inner_rim, count);
        finish_disk(&mut mesh, floor, o.base_thickness, true, marks.floor);
    } else {
        finish_disk(&mut mesh, rim, part.height, true, marks.floor);
    }
    finish_disk(
        &mut mesh,
        0,
        0.0,
        false,
        marks.end.map(|mark| (mark, o.text_depth)),
    );
    mesh
}

fn engrave_disk(
    mesh: &mut Mesh,
    ring: usize,
    count: usize,
    mut center: [f32; 3],
    up: bool,
    (mark, depth, bevel): (&Mark, f64, bool),
) {
    let origin = center;
    let edge_radius = (0..count)
        .map(|i| {
            let v = mesh.vertices[ring + i];
            f64::from((v[0] - origin[0]).hypot(v[1] - origin[1]))
        })
        .fold(f64::INFINITY, f64::min);
    let width = edge_radius * 1.2;
    let radii = (edge_radius / 0.20).ceil().max(2.0) as usize;
    let height = |x, y| {
        mark.relief(if up { x } else { -x }, y, width, width * 0.8, bevel)
            * if up { -depth } else { depth }
    };
    let mut last = ring;
    for row in (1..radii).rev() {
        let r = edge_radius * row as f64 / radii as f64;
        let first = mesh.vertices.len();
        for col in 0..count {
            let theta = TAU * col as f64 / count as f64;
            let (sin, cos) = theta.sin_cos();
            let (x, y) = (r * cos, r * sin);
            mesh.vertices.push([
                origin[0] + x as f32,
                origin[1] + y as f32,
                origin[2] + height(x, y) as f32,
            ]);
        }
        let (a, b) = if up { (last, first) } else { (first, last) };
        mesh.connect(a, b, count);
        last = first;
    }
    center[2] += height(0.0, 0.0) as f32;
    mesh.disk(last, count, center, up);
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use clap::Parser;

    use super::*;

    fn check_closed(mesh: &Mesh) {
        let mut edges = HashMap::<(usize, usize), (u8, u8)>::new();
        for &[a, b, c] in &mesh.faces {
            let [p, q, r] = [a, b, c].map(|i| mesh.vertices[i]);
            let u: [f32; 3] = std::array::from_fn(|i| q[i] - p[i]);
            let v: [f32; 3] = std::array::from_fn(|i| r[i] - p[i]);
            let area = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            assert!(area.into_iter().any(|x| x.is_finite() && x.abs() > 0.0));
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let counts = edges.entry((from.min(to), from.max(to))).or_default();
                if from < to {
                    counts.0 += 1;
                } else {
                    counts.1 += 1;
                }
            }
        }
        assert!(edges.values().all(|&counts| counts == (1, 1)));
    }

    #[test]
    fn layered_plug_has_one_closed_shell_per_part() {
        let opts = Options::parse_from([
            "puzzlebox",
            "--parts",
            "4",
            "--flip",
            "--core-solid",
            "--base-wide",
            "--core-diameter",
            "13",
            "--core-height",
            "20",
            "--base-height",
            "6",
            "--helix",
            "0",
            "--nubs",
            "1",
        ]);
        let meshes = generate(&opts, 42).unwrap();
        assert_eq!(meshes.len(), 4);
        for mesh in &meshes {
            check_closed(mesh);
        }
        let mut step = Vec::new();
        crate::step::write(&meshes, &mut step, 1).unwrap();
        let step = std::str::from_utf8(&step).unwrap();
        assert_eq!(step.matches("=FACETED_BREP(").count(), 4);
        assert_eq!(step.matches("=CLOSED_SHELL(").count(), 4);
    }

    #[test]
    fn separate_parts_use_the_same_joint_geometry() {
        let mut opts = Options::parse_from([
            "puzzlebox",
            "--parts",
            "3",
            "--flip",
            "--inside",
            "--core-diameter",
            "14",
            "--core-height",
            "20",
            "--base-height",
            "6",
            "--helix",
            "0",
            "--nubs",
            "1",
        ]);
        let all = generate(&opts, 7).unwrap();
        opts.part = 2;
        let separate = generate(&opts, 7).unwrap().pop().unwrap();
        let laid_out = &all[1];
        assert_eq!(separate.faces, laid_out.faces);
        let dx = laid_out.vertices[0][0] - separate.vertices[0][0];
        assert!(
            laid_out
                .vertices
                .iter()
                .zip(separate.vertices)
                .all(|(a, b)| { (a[0] - b[0] - dx).abs() < 1e-5 && a[1..] == b[1..] })
        );
    }
}
