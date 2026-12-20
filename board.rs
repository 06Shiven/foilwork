use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub type Pt = [f64; 2];
#[derive(Clone, Serialize, Deserialize)]
pub struct Part {
    pub kind: String,
    pub reference: String,
    pub value: String,
    pub at: Pt,
    pub turn: u8,
    #[serde(default)]
    pub bottom: bool,
    pub nets: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Track {
    pub a: Pt,
    pub b: Pt,
    pub width: f64,
    pub layer: u8,
    pub net: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Via {
    pub at: Pt,
    pub net: String,
    pub diameter: f64,
    pub drill: f64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Board {
    pub version: u32,
    pub name: String,
    pub size: Pt,
    pub clearance: f64,
    pub parts: Vec<Part>,
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
}
pub struct Package {
    pub prefix: &'static str,
    pub pads: Vec<Pt>,
    pub body: Pt,
    pub diameter: f64,
    pub drill: f64,
    // Half-vector of an obround land centerline, in footprint coordinates.
    pub land_axis: Pt,
}
pub const KINDS: [&str; 18] = [
    "Axial R",
    "Radial C",
    "LED 3mm",
    "Diode",
    "Header 1x2",
    "Header 1x3",
    "Header 1x6",
    "DIP-8",
    "DIP-14",
    "Test point",
    "R 0603 SMD",
    "C 0603 SMD",
    "R 0805 SMD",
    "C 0805 SMD",
    "R 1206 SMD",
    "C 1206 SMD",
    "SOIC-8 SMD",
    "SOT-23 SMD",
];
pub fn package(kind: &str) -> Option<Package> {
    if kind.ends_with(" SMD") {
        let (prefix, body, pads, size) = match kind {
            "SOIC-8 SMD" => (
                "U",
                [3.9, 4.9],
                (0..8)
                    .map(|i| {
                        let row = if i < 4 { i } else { 7 - i };
                        [if i < 4 { -2.7 } else { 2.7 }, (row as f64 - 1.5) * 1.27]
                    })
                    .collect(),
                [1.5, 0.65],
            ),
            "SOT-23 SMD" => (
                "Q",
                [1.3, 2.9],
                vec![[-1., -0.95], [-1., 0.95], [1., 0.]],
                [1.1, 0.65],
            ),
            _ => {
                let (body, offset, size) = match kind {
                    "R 0603 SMD" | "C 0603 SMD" => ([1.6, 0.8], 0.85, [0.95, 0.9]),
                    "R 0805 SMD" | "C 0805 SMD" => ([2., 1.25], 1.05, [1.15, 1.35]),
                    "R 1206 SMD" | "C 1206 SMD" => ([3.2, 1.6], 1.55, [1.3, 1.75]),
                    _ => return None,
                };
                (
                    if kind.starts_with('R') { "R" } else { "C" },
                    body,
                    vec![[-offset, 0.], [offset, 0.]],
                    size,
                )
            }
        };
        let diameter = f64::min(size[0], size[1]);
        return Some(Package {
            prefix,
            pads,
            body,
            diameter,
            drill: 0.,
            land_axis: [(size[0] - diameter) / 2., (size[1] - diameter) / 2.],
        });
    }
    let (prefix, count, pitch, body, diameter, drill) = match kind {
        "Axial R" => ("R", 2, 7.62, [4.5, 1.9], 1.7, 0.8),
        "Radial C" => ("C", 2, 5.0, [3.0, 2.4], 1.7, 0.8),
        "LED 3mm" => ("D", 2, 2.54, [3.5, 3.5], 1.7, 0.8),
        "Diode" => ("D", 2, 7.62, [4.6, 2.1], 1.7, 0.8),
        "Header 1x2" => ("J", 2, 2.54, [5.08, 2.54], 1.8, 1.0),
        "Header 1x3" => ("J", 3, 2.54, [7.62, 2.54], 1.8, 1.0),
        "Header 1x6" => ("J", 6, 2.54, [15.24, 2.54], 1.8, 1.0),
        "DIP-8" => ("U", 8, 2.54, [5.5, 9.4], 1.7, 0.8),
        "DIP-14" => ("U", 14, 2.54, [5.5, 17.2], 1.7, 0.8),
        "Test point" => ("TP", 1, 0.0, [2.4, 2.4], 2.0, 0.9),
        _ => return None,
    };
    let pads = (0..count)
        .map(|i| {
            if kind.starts_with("DIP") {
                let row = count / 2;
                let j = if i < row { i } else { count - 1 - i };
                [
                    if i < row { -3.81 } else { 3.81 },
                    (j as f64 - (row - 1) as f64 / 2.) * pitch,
                ]
            } else {
                [(i as f64 - (count - 1) as f64 / 2.) * pitch, 0.]
            }
        })
        .collect();
    Some(Package {
        prefix,
        pads,
        body,
        diameter,
        drill,
        land_axis: [0., 0.],
    })
}
impl Part {
    pub fn transform(&self, p: Pt) -> Pt {
        let [x, y] = p;
        let x = if self.bottom { -x } else { x };
        let [u, v] = match self.turn % 4 {
            0 => [x, y],
            1 => [-y, x],
            2 => [-x, -y],
            _ => [y, -x],
        };
        [self.at[0] + u, self.at[1] + v]
    }
}
pub fn label_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 80 && !s.chars().any(char::is_control)
}
pub fn point_ok(p: Pt) -> bool {
    p.iter().all(|x| x.is_finite() && x.abs() <= 2000.)
}
impl Board {
    pub fn empty() -> Self {
        Self {
            version: 1,
            name: "Untitled board".into(),
            size: [52., 32.],
            clearance: 0.2,
            parts: vec![],
            tracks: vec![],
            vias: vec![],
        }
    }
    pub fn add(&mut self, kind: &str, at: Pt) -> Result<(), String> {
        let pkg = package(kind).ok_or("Unknown footprint")?;
        let reference = (1..)
            .map(|n| format!("{}{n}", pkg.prefix))
            .find(|r| self.parts.iter().all(|p| p.reference != *r))
            .unwrap();
        let nets = (1..=pkg.pads.len())
            .map(|n| format!("{reference}.{n}"))
            .collect();
        self.parts.push(Part {
            kind: kind.into(),
            reference,
            value: kind.into(),
            at,
            turn: 0,
            bottom: false,
            nets,
        });
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("Unsupported project version".into());
        }
        if !label_ok(&self.name)
            || !self.size.iter().all(|v| (2.0..=1000.).contains(v))
            || !(0.01..=10.).contains(&self.clearance)
        {
            return Err("Invalid board name, dimensions or clearance".into());
        }
        if self.parts.len() > 500 || self.tracks.len() + self.vias.len() > 5000 {
            return Err("Project exceeds the supported object limit".into());
        }
        let mut refs = HashSet::new();
        for p in &self.parts {
            let pkg = package(&p.kind).ok_or("Unknown footprint")?;
            if !point_ok(p.at)
                || (p.bottom && pkg.drill > 0.)
                || p.turn > 3
                || !label_ok(&p.reference)
                || !refs.insert(&p.reference)
                || !label_ok(&p.value)
                || p.nets.len() != pkg.pads.len()
                || !p.nets.iter().all(|s| label_ok(s))
            {
                return Err("Invalid footprint, reference or pad nets".into());
            }
        }
        for t in &self.tracks {
            if !point_ok(t.a)
                || !point_ok(t.b)
                || t.a == t.b
                || !(0.05..=10.).contains(&t.width)
                || t.layer > 1
                || !label_ok(&t.net)
            {
                return Err("Invalid track geometry or net".into());
            }
        }
        for v in &self.vias {
            if !point_ok(v.at)
                || !(0.1..=5.).contains(&v.drill)
                || !(v.drill + 0.1..=10.).contains(&v.diameter)
                || !label_ok(&v.net)
            {
                return Err("Invalid via drill, annulus or net".into());
            }
        }
        Ok(())
    }
    pub fn demo() -> Self {
        let mut b = Self::empty();
        b.name = "Dual RC filter".into();
        for (kind, at, turn, value, nets) in [
            (
                "Header 1x3",
                [5., 16.],
                1,
                "Input",
                ["IN_A", "GND", "IN_B"].as_slice(),
            ),
            (
                "Header 1x3",
                [47., 16.],
                1,
                "Output",
                &["OUT_A", "GND", "OUT_B"],
            ),
            ("Axial R", [21., 8.], 0, "10 kΩ", &["IN_A", "OUT_A"]),
            ("Axial R", [21., 24.], 0, "10 kΩ", &["IN_B", "OUT_B"]),
            ("Radial C", [34., 11.], 1, "100 nF", &["OUT_A", "GND"]),
            ("Radial C", [34., 21.], 1, "100 nF", &["GND", "OUT_B"]),
        ] {
            b.add(kind, at).unwrap();
            let p = b.parts.last_mut().unwrap();
            p.turn = turn;
            p.value = value.into();
            p.nets = nets.iter().map(|s| s.to_string()).collect();
        }
        for (net, layer, path) in [
            ("IN_A", 0, vec![[5., 13.46], [10.54, 8.], [17.19, 8.]]),
            ("IN_B", 0, vec![[5., 18.54], [10.46, 24.], [17.19, 24.]]),
            (
                "OUT_A",
                0,
                vec![
                    [24.81, 8.],
                    [33.5, 8.],
                    [34., 8.5],
                    [42.04, 8.5],
                    [47., 13.46],
                ],
            ),
            (
                "OUT_B",
                0,
                vec![
                    [24.81, 24.],
                    [33.5, 24.],
                    [34., 23.5],
                    [42.04, 23.5],
                    [47., 18.54],
                ],
            ),
            ("GND", 1, vec![[5., 16.], [34., 16.], [47., 16.]]),
            ("GND", 1, vec![[34., 13.5], [34., 16.], [34., 18.5]]),
        ] {
            for s in path.windows(2) {
                b.tracks.push(Track {
                    a: s[0],
                    b: s[1],
                    width: 0.5,
                    layer,
                    net: net.into(),
                })
            }
        }
        b
    }
}
