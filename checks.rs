use crate::board::*;
use serde::Serialize;
use std::collections::BTreeMap;

pub struct Copper<'a> {
    pub a: Pt,
    pub b: Pt,
    pub diameter: f64,
    pub drill: f64,
    pub surface_pad: bool,
    pub layers: u8,
    pub net: &'a str,
    pub id: String,
}
pub fn copper(b: &Board) -> Vec<Copper<'_>> {
    let mut shapes = vec![];
    for p in &b.parts {
        let pkg = package(&p.kind).unwrap();
        for (i, pad) in pkg.pads.iter().enumerate() {
            let [x, y] = *pad;
            let [dx, dy] = pkg.land_axis;
            let surface_pad = pkg.drill == 0.;
            shapes.push(Copper {
                a: p.transform([x - dx, y - dy]),
                b: p.transform([x + dx, y + dy]),
                diameter: pkg.diameter,
                drill: pkg.drill,
                surface_pad,
                layers: if surface_pad {
                    if p.bottom {
                        2
                    } else {
                        1
                    }
                } else {
                    3
                },
                net: &p.nets[i],
                id: format!("{}.{}", p.reference, i + 1),
            });
        }
    }
    for (i, t) in b.tracks.iter().enumerate() {
        shapes.push(Copper {
            a: t.a,
            b: t.b,
            diameter: t.width,
            drill: 0.,
            surface_pad: false,
            layers: 1 << t.layer,
            net: &t.net,
            id: format!("Track {}", i + 1),
        })
    }
    for (i, v) in b.vias.iter().enumerate() {
        shapes.push(Copper {
            a: v.at,
            b: v.at,
            diameter: v.diameter,
            drill: v.drill,
            surface_pad: false,
            layers: 3,
            net: &v.net,
            id: format!("Via {}", i + 1),
        })
    }
    shapes
}
fn minus(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: Pt, b: Pt) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn point_distance(p: Pt, a: Pt, b: Pt) -> f64 {
    let ab = minus(b, a);
    let ap = minus(p, a);
    let len = dot(ab, ab);
    let t = if len == 0. {
        0.
    } else {
        (dot(ap, ab) / len).clamp(0., 1.)
    };
    (ap[0] - t * ab[0]).hypot(ap[1] - t * ab[1])
}
fn distance(a: Pt, b: Pt, c: Pt, d: Pt) -> f64 {
    let ab = minus(b, a);
    let cd = minus(d, c);
    let ac = minus(c, a);
    let det = cross(ab, cd);
    if det.abs() > 1e-12
        && (0.0..=1.).contains(&(cross(ac, cd) / det))
        && (0.0..=1.).contains(&(cross(ac, ab) / det))
    {
        return 0.;
    }
    point_distance(a, c, d)
        .min(point_distance(b, c, d))
        .min(point_distance(c, a, b))
        .min(point_distance(d, a, b))
}
fn root(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i]
    }
    i
}
#[derive(Default, Serialize)]
pub struct Report {
    pub issues: Vec<String>,
    pub total: usize,
    pub airwires: Vec<[Pt; 2]>,
}
impl Report {
    fn flag(&mut self, s: String) {
        self.total += 1;
        if self.issues.len() < 100 {
            self.issues.push(s)
        }
    }
}
pub fn inspect(b: &Board) -> Report {
    let mut r = Report::default();
    let mut shapes = copper(b);
    let left = |s: &Copper| s.a[0].min(s.b[0]) - s.diameter / 2.;
    shapes.sort_by(|a, b| left(a).total_cmp(&left(b)));
    let mut parents: Vec<_> = (0..shapes.len()).collect();
    for (i, s) in shapes.iter().enumerate() {
        let margin = s.diameter / 2. + b.clearance;
        if [s.a, s.b].iter().any(|p| {
            p[0] < margin || p[1] < margin || p[0] > b.size[0] - margin || p[1] > b.size[1] - margin
        }) {
            r.flag(format!("Edge clearance · {}", s.id))
        }
        for (j, t) in shapes.iter().enumerate().skip(i + 1) {
            if left(t) > s.a[0].max(s.b[0]) + margin + 1e-9 {
                break;
            }
            if s.layers & t.layers == 0 {
                continue;
            }
            let gap = distance(s.a, s.b, t.a, t.b) - (s.diameter + t.diameter) / 2.;
            if s.net == t.net && gap <= 1e-9 {
                let a = root(&mut parents, i);
                let b = root(&mut parents, j);
                parents[a] = b;
            } else if s.net != t.net && gap < b.clearance - 1e-9 {
                r.flag(format!(
                    "{} · {} / {} ({:.3} mm gap)",
                    if gap <= 0. { "Short" } else { "Clearance" },
                    s.id,
                    t.id,
                    gap
                ))
            }
        }
    }
    let mut groups: BTreeMap<&str, BTreeMap<usize, Pt>> = BTreeMap::new();
    for (i, s) in shapes.iter().enumerate() {
        groups
            .entry(s.net)
            .or_default()
            .entry(root(&mut parents, i))
            .or_insert(s.a);
    }
    for (net, islands) in groups {
        if islands.len() > 1 {
            r.flag(format!(
                "Unrouted · {net} has {} copper islands",
                islands.len()
            ));
            let points: Vec<_> = islands.into_values().collect();
            r.airwires.extend(points.windows(2).map(|p| [p[0], p[1]]));
        }
    }
    r
}
