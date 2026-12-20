mod board;
mod checks;
mod output;
use board::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Command {
    View,
    Demo,
    New,
    Load {
        board: Board,
    },
    Undo,
    Redo,
    Export,
    Setup {
        name: String,
        size: Pt,
        clearance: f64,
    },
    Place {
        #[serde(default)]
        bottom: bool,
        kind: String,
        at: Pt,
    },
    Edit {
        index: usize,
        part: Part,
    },
    Rotate {
        index: usize,
    },
    Delete {
        id: String,
    },
    Move {
        id: String,
        delta: Pt,
    },
    Route {
        a: Pt,
        b: Pt,
        width: f64,
        layer: u8,
        net: String,
        bend: bool,
    },
    Via {
        via: Via,
    },
}
struct Editor {
    board: Board,
    past: Vec<Board>,
    future: Vec<Board>,
}
impl Editor {
    fn new() -> Self {
        Self {
            board: Board::demo(),
            past: vec![],
            future: vec![],
        }
    }
    fn run(&mut self, c: Command) -> Result<Value, String> {
        match c {
            Command::Export => return Ok(json!({"files":output::exports(&self.board)})),
            Command::View => {}
            Command::Undo => {
                let b = self.past.pop().ok_or("Nothing to undo")?;
                self.future.push(std::mem::replace(&mut self.board, b));
            }
            Command::Redo => {
                let b = self.future.pop().ok_or("Nothing to redo")?;
                self.past.push(std::mem::replace(&mut self.board, b));
            }
            _ => {
                let mut b = self.board.clone();
                match c {
                    Command::Demo => b = Board::demo(),
                    Command::New => b = Board::empty(),
                    Command::Load { board } => b = board,
                    Command::Setup {
                        name,
                        size,
                        clearance,
                    } => {
                        b.name = name;
                        b.size = size;
                        b.clearance = clearance
                    }
                    Command::Place { kind, at, bottom } => {
                        b.add(&kind, at)?;
                        if bottom && package(&kind).unwrap().drill == 0. {
                            b.parts.last_mut().unwrap().bottom = true;
                        }
                    }
                    Command::Edit { index, part } => {
                        *b.parts.get_mut(index).ok_or("Unknown component")? = part
                    }
                    Command::Rotate { index } => {
                        let p = b.parts.get_mut(index).ok_or("Select a component")?;
                        p.turn = (p.turn + 1) % 4;
                    }
                    Command::Delete { id } | Command::Move { id, delta: _ } if id.is_empty() => {
                        return Err("Select an object".into())
                    }
                    Command::Delete { id } => {
                        let (kind, i) = object(&id, &b)?;
                        match kind {
                            'p' => {
                                b.parts.remove(i);
                            }
                            't' => {
                                b.tracks.remove(i);
                            }
                            _ => {
                                b.vias.remove(i);
                            }
                        }
                    }
                    Command::Move { id, delta } => {
                        let (kind, i) = object(&id, &b)?;
                        let shift = |p: &mut Pt| {
                            p[0] += delta[0];
                            p[1] += delta[1]
                        };
                        match kind {
                            'p' => shift(&mut b.parts[i].at),
                            'v' => shift(&mut b.vias[i].at),
                            _ => {
                                shift(&mut b.tracks[i].a);
                                shift(&mut b.tracks[i].b)
                            }
                        }
                    }
                    Command::Route {
                        a,
                        b: end,
                        width,
                        layer,
                        net,
                        bend,
                    } => {
                        let dx = end[0] - a[0];
                        let dy = end[1] - a[1];
                        if a == end {
                            return Err("Choose a different endpoint".into());
                        }
                        let diag = dx.abs().min(dy.abs());
                        let corner = if bend {
                            [a[0] + diag * dx.signum(), a[1] + diag * dy.signum()]
                        } else {
                            end
                        };
                        for pair in [a, corner, end].windows(2) {
                            if (pair[0][0] - pair[1][0]).hypot(pair[0][1] - pair[1][1]) > 1e-8 {
                                b.tracks.push(Track {
                                    a: pair[0],
                                    b: pair[1],
                                    width,
                                    layer,
                                    net: net.clone(),
                                })
                            }
                        }
                    }
                    Command::Via { via } => b.vias.push(via),
                    _ => unreachable!(),
                }
                b.validate()?;
                self.past.push(std::mem::replace(&mut self.board, b));
                if self.past.len() > 64 {
                    self.past.remove(0);
                }
                self.future.clear();
            }
        }
        Ok(
            json!({"board":self.board,"svg":output::drawing(&self.board),"report":checks::inspect(&self.board),
            "kinds":KINDS,"undo":!self.past.is_empty(),"redo":!self.future.is_empty()}),
        )
    }
}
fn object(id: &str, b: &Board) -> Result<(char, usize), String> {
    let mut chars = id.chars();
    let k = chars.next().ok_or("Select an object")?;
    let i: usize = chars.as_str().parse().map_err(|_| "Invalid object")?;
    let len = match k {
        'p' => b.parts.len(),
        'v' => b.vias.len(),
        't' => b.tracks.len(),
        _ => 0,
    };
    if i >= len {
        Err("Unknown object".into())
    } else {
        Ok((k, i))
    }
}
// The browser copies one UTF-8 JSON message into a bounded input buffer.
// Output remains valid until the next dispatch. No host-owned pointers are freed.
thread_local! {
    static EDITOR:RefCell<Editor>=RefCell::new(Editor::new());
    static INPUT:RefCell<Vec<u8>>=RefCell::default();
    static OUTPUT:RefCell<Vec<u8>>=RefCell::default();
}
#[no_mangle]
pub extern "C" fn reserve_input(n: usize) -> *mut u8 {
    if n > 2_000_000 {
        return std::ptr::null_mut();
    }
    INPUT.with_borrow_mut(|v| {
        v.resize(n, 0);
        v.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn dispatch() -> *const u8 {
    let result = INPUT.with_borrow(|v| {
        serde_json::from_slice(v)
            .map_err(|e| e.to_string())
            .and_then(|c| EDITOR.with_borrow_mut(|e| e.run(c)))
    });
    OUTPUT.with_borrow_mut(|v| {
        *v = serde_json::to_vec(&result.unwrap_or_else(|e| json!({"error":e}))).unwrap();
        v.as_ptr()
    })
}
#[no_mangle]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with_borrow(Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(a: Pt, b: Pt, layer: u8, net: &str) -> Track {
        Track {
            a,
            b,
            width: 0.3,
            layer,
            net: net.into(),
        }
    }
    #[test]
    fn demo_connected() {
        let b = Board::demo();
        b.validate().unwrap();
        assert_eq!(checks::inspect(&b).issues, Vec::<String>::new());
    }
    #[test]
    fn layers_and_via() {
        let mut b = Board::empty();
        b.tracks = vec![
            track([3., 5.], [9., 5.], 0, "A"),
            track([6., 2.], [6., 8.], 1, "A"),
        ];
        assert_eq!(checks::inspect(&b).airwires.len(), 1);
        b.vias.push(Via {
            at: [6., 5.],
            net: "A".into(),
            diameter: 0.9,
            drill: 0.4,
        });
        assert_eq!(checks::inspect(&b).total, 0);
        b.tracks[1].net = "B".into();
        assert!(checks::inspect(&b)
            .issues
            .iter()
            .any(|x| x.contains("Short")));
    }
    #[test]
    fn crossing_and_parallel_clearance() {
        let mut b = Board::empty();
        b.tracks = vec![
            track([2., 5.], [8., 5.], 0, "A"),
            track([5., 2.], [5., 8.], 0, "B"),
        ];
        assert_eq!(checks::inspect(&b).total, 1);
        b.tracks[1] = track([2., 5.4], [8., 5.4], 0, "B");
        assert!(checks::inspect(&b).issues[0].starts_with("Clearance"));
    }
    #[test]
    fn invalid_edit_is_atomic() {
        let mut e = Editor::new();
        assert!(e
            .run(Command::Setup {
                name: "X".into(),
                size: [0., 5.],
                clearance: 0.2
            })
            .is_err());
        assert_eq!(e.board.name, "Dual RC filter");
        assert!(e.past.is_empty());
    }
    #[test]
    fn branch_history() {
        let mut e = Editor::new();
        e.run(Command::New).unwrap();
        e.run(Command::Undo).unwrap();
        assert_eq!(e.board.parts.len(), 6);
        e.run(Command::Rotate { index: 0 }).unwrap();
        assert!(e.future.is_empty());
    }
    #[test]
    fn surface_lands_connect_only_on_the_mounted_side() {
        let mut b = Board::empty();
        b.add("SOIC-8 SMD", [10., 10.]).unwrap();
        b.parts[0].bottom = true;
        b.parts[0].turn = 1;
        let pad = b.parts[0].transform(package("SOIC-8 SMD").unwrap().pads[0]);
        let net = b.parts[0].nets[0].clone();
        b.tracks.push(track(pad, [pad[0], pad[1] + 3.], 0, &net));
        assert_eq!(checks::inspect(&b).airwires.len(), 1);
        b.tracks[0].layer = 1;
        assert_eq!(checks::inspect(&b).total, 0);
        let f = output::exports(&b);
        assert!(f.contains_key("back.gbp") && !f.contains_key("front.gtp"));
        assert!(!f["front.gtl"].contains("D01*") && !f["front.gts"].contains("D01*"));
        assert_eq!(f["back.gbp"].matches("D01*").count(), 8);
        assert!(!f["plated.drl"].contains("T01"));
        assert!(f["assembly.csv"].contains("90,Back"));
    }
    #[test]
    fn exports_share_origin() {
        let f = output::exports(&Board::demo());
        assert!(f["front.gtl"].contains("X5000000Y18540000D03"));
        assert!(f["plated.drl"].contains("X5.000000Y18.540000"));
        assert_eq!(f.len(), 8);
    }
}
