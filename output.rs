use crate::{board::*, checks::copper};
use std::collections::BTreeMap;
use std::fmt::Write;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn drawing(b: &Board) -> String {
    let [w, h] = b.size;
    let mut s = format!(
        r##"<rect width="{w}" height="{h}" fill="#173d36" stroke="#83c5a0" stroke-width=".18"/>"##
    );
    for layer in [1, 0] {
        let color = if layer == 0 { "#f29969" } else { "#75b8e2" };
        write!(
            s,
            r#"<g class="layer{layer}" stroke="{color}" stroke-linecap="round">"#
        )
        .unwrap();
        for (i, t) in b
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.layer == layer)
        {
            let [x, y] = t.a;
            let [u, v] = t.b;
            let d = t.width;
            write!(s,r#"<line data-id="t{i}" data-net="{}" x1="{x}" y1="{y}" x2="{u}" y2="{v}" stroke-width="{d}"><title>{}</title></line>"#,esc(&t.net),esc(&t.net)).unwrap();
        }
        s.push_str("</g>");
    }
    for (i, p) in b.parts.iter().enumerate() {
        let pkg = package(&p.kind).unwrap();
        let [x, y] = p.at;
        let [bw, bh] = pkg.body;
        let side = u8::from(p.bottom);
        let layer_class = if pkg.drill == 0. {
            format!("layer{side}")
        } else {
            String::new()
        };
        let mirror = if p.bottom { -1 } else { 1 };
        write!(s,r##"<g class="{layer_class}" data-id="p{i}" transform="translate({x} {y})"><g transform="rotate({}) scale({mirror} 1)"><rect x="{}" y="{}" width="{bw}" height="{bh}" rx=".18" fill="#234b42" stroke="#cddeca" stroke-width=".14"/>"##,p.turn as u32*90,-bw/2.,-bh/2.).unwrap();
        for (n, pt) in pkg.pads.iter().enumerate() {
            let [u, v] = *pt;
            let at = p.transform(*pt);
            if pkg.drill == 0. {
                let [dx, dy] = pkg.land_axis;
                let color = if p.bottom { "#75b8e2" } else { "#f0ba88" };
                write!(s,r##"<g data-layer="{side}" data-x="{}" data-y="{}" data-net="{}"><title>{}.{} · {}</title><line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}" stroke-width="{}" stroke-linecap="round"/></g>"##,
                    at[0],at[1],esc(&p.nets[n]),esc(&p.reference),n+1,esc(&p.nets[n]),u-dx,v-dy,u+dx,v+dy,pkg.diameter).unwrap();
                continue;
            }
            write!(s,r##"<g data-x="{}" data-y="{}" data-net="{}"><title>{}.{} · {}</title><circle cx="{u}" cy="{v}" r="{}" fill="#eccb83"/><circle cx="{u}" cy="{v}" r="{}" fill="#10221e"/></g>"##,at[0],at[1],esc(&p.nets[n]),esc(&p.reference),n+1,esc(&p.nets[n]),pkg.diameter/2.,pkg.drill/2.).unwrap();
        }
        let top = if p.turn % 2 == 0 { bh } else { bw };
        write!(s,r##"</g><text y="{}" fill="#dae8d7" font-family="monospace" font-size="1.28" text-anchor="middle">{}</text></g>"##,-top/2.-0.65,esc(&p.reference)).unwrap();
    }
    for (i, v) in b.vias.iter().enumerate() {
        let [x, y] = v.at;
        write!(s,r##"<g data-id="v{i}" data-x="{x}" data-y="{y}" data-net="{}"><circle cx="{x}" cy="{y}" r="{}" fill="#eccb83"/><circle cx="{x}" cy="{y}" r="{}" fill="#10221e"/></g>"##,esc(&v.net),v.diameter/2.,v.drill/2.).unwrap();
    }
    s
}
fn xy(p: Pt, h: f64) -> String {
    format!(
        "X{}Y{}",
        (p[0] * 1e6).round() as i64,
        ((h - p[1]) * 1e6).round() as i64
    )
}
fn gerber(lines: &[(Pt, Pt, f64)], h: f64) -> String {
    let mut apertures = BTreeMap::new();
    for (_, _, d) in lines {
        let next = 10 + apertures.len();
        apertures.entry((d * 1e6).round() as i64).or_insert(next);
    }
    let mut s = String::from("G04 Foilwork*\n%FSLAX46Y46*%\n%MOMM*%\n%LPD*%\n");
    for (d, id) in &apertures {
        writeln!(s, "%ADD{id}C,{:.6}*%", *d as f64 / 1e6).unwrap()
    }
    s.push_str("G01*\n");
    for (a, b, d) in lines {
        let id = apertures[&((d * 1e6).round() as i64)];
        writeln!(s, "D{id}*").unwrap();
        if a == b {
            writeln!(s, "{}D03*", xy(*a, h)).unwrap()
        } else {
            writeln!(s, "{}D02*\n{}D01*", xy(*a, h), xy(*b, h)).unwrap()
        }
    }
    s.push_str("M02*\n");
    s
}
fn csv(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}
pub fn exports(b: &Board) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let [w, h] = b.size;
    let shapes = copper(b);
    for (layer, name) in [(1, "front.gtl"), (2, "back.gbl")] {
        let lines = shapes
            .iter()
            .filter(|s| s.layers & layer != 0)
            .map(|s| (s.a, s.b, s.diameter))
            .collect::<Vec<_>>();
        files.insert(name.into(), gerber(&lines, h));
    }
    for (layer, mask_name, paste_name) in
        [(1, "front.gts", "front.gtp"), (2, "back.gbs", "back.gbp")]
    {
        let mask: Vec<_> = shapes
            .iter()
            .filter(|s| s.layers & layer != 0 && (s.drill > 0. || s.surface_pad))
            .map(|s| (s.a, s.b, s.diameter + 0.1))
            .collect();
        files.insert(mask_name.into(), gerber(&mask, h));
        let paste: Vec<_> = shapes
            .iter()
            .filter(|s| s.layers & layer != 0 && s.surface_pad)
            .map(|s| (s.a, s.b, s.diameter))
            .collect();
        if !paste.is_empty() {
            files.insert(paste_name.into(), gerber(&paste, h));
        }
    }
    let corners = [[0., 0.], [w, 0.], [w, h], [0., h], [0., 0.]];
    files.insert(
        "outline.gko".into(),
        gerber(
            &corners
                .windows(2)
                .map(|p| (p[0], p[1], 0.05))
                .collect::<Vec<_>>(),
            h,
        ),
    );
    let mut holes: BTreeMap<i64, Vec<Pt>> = BTreeMap::new();
    for s in &shapes {
        if s.drill > 0. {
            holes
                .entry((s.drill * 1e6).round() as i64)
                .or_default()
                .push(s.a)
        }
    }
    let mut drill = String::from("M48\nMETRIC\n");
    for (i, d) in holes.keys().enumerate() {
        writeln!(drill, "T{:02}C{:.6}", i + 1, *d as f64 / 1e6).unwrap()
    }
    drill.push_str("%\nG90\n");
    for (i, points) in holes.values().enumerate() {
        writeln!(drill, "T{:02}", i + 1).unwrap();
        for p in points {
            writeln!(drill, "X{:.6}Y{:.6}", p[0], h - p[1]).unwrap()
        }
    }
    drill.push_str("M30\n");
    files.insert("plated.drl".into(), drill);
    let mut bom =
        String::from("Reference,Value,Footprint,X_mm,Y_mm_from_top,Rotation_cw_deg,Side\r\n");
    for p in &b.parts {
        write!(
            bom,
            "{},{},{},{:.4},{:.4},{},{}\r\n",
            csv(&p.reference),
            csv(&p.value),
            csv(&p.kind),
            p.at[0],
            p.at[1],
            p.turn as u32 * 90,
            if p.bottom { "Back" } else { "Front" }
        )
        .unwrap()
    }
    files.insert("assembly.csv".into(), bom);
    files.insert("preview.svg".into(),format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">{}</svg>"#,drawing(b)));
    files
}
