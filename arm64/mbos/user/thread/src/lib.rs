//! Thread core: builds the bounded graph of objects linked to a focus object and lays it out
//! as columns (sources left, consumers right). Pure: no I/O, no dependencies, host-tested.
//!
//! A `Link { from, to }` means `from`'s field points at `to`. Tracing outgoing from X yields
//! links with `from == X`; their targets are sources, drawn in column -hop. Tracing incoming
//! to X yields links with `to == X`; their holders are consumers, drawn in column +hop.

#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

pub const DEPTH: i8 = 3;
pub const MAX_BOXES: usize = 48;
pub const MAX_REQUESTS: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Field,
    Schema,
    RestoredFrom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: u64,
    pub to: u64,
    pub label: String,
    /// 0 = live; otherwise the pinned revision.
    pub pinned: u64,
    pub kind: Kind,
}

pub enum Fetch {
    Links(Vec<Link>),
    /// The service reported its bound exhausted for this node.
    TooMany,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: u64,
    pub column: i8,
    /// Edges returned for this node whose other end could not be drawn (box bound).
    pub more: usize,
    pub too_many: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Depth,
    Boxes,
    Requests,
}

#[derive(Clone, Debug)]
pub struct Thread {
    pub focus: u64,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub cuts: Vec<Cut>,
}

struct Builder<'a> {
    nodes: Vec<Node>,
    pool: Vec<Link>,
    cuts: Vec<Cut>,
    requests: usize,
    fetch: &'a mut dyn FnMut(u64, bool) -> Fetch,
}

impl Builder<'_> {
    fn cut(&mut self, c: Cut) {
        if !self.cuts.contains(&c) {
            self.cuts.push(c);
        }
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    /// Fetch one direction of one node and add the other ends at `target` column.
    /// `add` false only looks (depth edge): undrawn ends then just record a Depth cut.
    fn trace(&mut self, id: u64, incoming: bool, target: i8, add: bool) {
        if self.requests >= MAX_REQUESTS {
            self.cut(Cut::Requests);
            return;
        }
        self.requests += 1;
        let links = match (self.fetch)(id, incoming) {
            Fetch::TooMany => {
                if let Some(i) = self.index(id) {
                    self.nodes[i].too_many = true;
                }
                return;
            }
            Fetch::Links(l) => l,
        };
        for link in links {
            let other = if incoming { link.from } else { link.to };
            let (hold, to) = (link.from, link.to);
            if hold != id && to != id {
                continue; // not about this node
            }
            self.pool.push(link);
            if self.index(other).is_some() {
                continue;
            }
            if !add {
                self.cut(Cut::Depth);
            } else if self.nodes.len() >= MAX_BOXES {
                self.cut(Cut::Boxes);
                if let Some(i) = self.index(id) {
                    self.nodes[i].more += 1;
                }
            } else {
                self.nodes.push(Node {
                    id: other,
                    column: target,
                    more: 0,
                    too_many: false,
                });
            }
        }
    }
}

fn ids_at(nodes: &[Node], column: i8) -> Vec<u64> {
    let mut v: Vec<u64> = nodes
        .iter()
        .filter(|n| n.column == column)
        .map(|n| n.id)
        .collect();
    v.sort_unstable();
    v
}

/// Build the thread around `focus`, breadth-first by hop: at each hop the left frontier is
/// traced first, then the right, each in ascending id order. `name` is unused by the build
/// itself (ordering by name is a layout concern) but kept so callers share one signature
/// style with `layout`.
pub fn build(
    focus: u64,
    _name: &dyn Fn(u64) -> String,
    fetch: &mut dyn FnMut(u64, bool) -> Fetch,
) -> Thread {
    let mut b = Builder {
        nodes: alloc::vec![Node {
            id: focus,
            column: 0,
            more: 0,
            too_many: false
        }],
        pool: Vec::new(),
        cuts: Vec::new(),
        requests: 0,
        fetch,
    };
    b.trace(focus, false, -1, true);
    b.trace(focus, true, 1, true);
    for hop in 1..=DEPTH {
        let add = hop < DEPTH;
        for id in ids_at(&b.nodes.clone(), -hop) {
            b.trace(id, false, -(hop + 1), add);
        }
        for id in ids_at(&b.nodes.clone(), hop) {
            b.trace(id, true, hop + 1, add);
        }
    }
    let mut links: Vec<Link> = Vec::new();
    for l in b.pool {
        let drawn = b.nodes.iter().any(|n| n.id == l.from) && b.nodes.iter().any(|n| n.id == l.to);
        let dup = links
            .iter()
            .any(|k| k.from == l.from && k.to == l.to && k.label == l.label);
        if drawn && !dup {
            links.push(l);
        }
    }
    Thread {
        focus,
        nodes: b.nodes,
        links,
        cuts: b.cuts,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub id: u64,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub boxes: Vec<Placed>,
    pub hidden_left: bool,
    pub hidden_right: bool,
}

// Leave room for short field labels and pinned revision markers between boxes.
const GAP: i32 = 76;
const MIN_GAP: i32 = 16;

/// Place columns 0, ±1.. centred in `width` x `height`. The box width shrinks from `box_w`
/// toward `min_box_w`; if that is still not enough, outer column pairs are dropped and
/// `hidden_left`/`hidden_right` say that something is out of view. Rows are evenly spaced
/// and sorted by name (then id).
pub fn layout(
    t: &Thread,
    name: &dyn Fn(u64) -> String,
    width: i32,
    height: i32,
    box_w: i32,
    min_box_w: i32,
    box_h: i32,
) -> Layout {
    let widest = t
        .nodes
        .iter()
        .map(|n| n.column.unsigned_abs() as i32)
        .max()
        .unwrap_or(0);
    let mut k = widest;
    let mut bw;
    let mut gap;
    loop {
        let n = 2 * k + 1;
        gap = ((width - n * min_box_w) / (n - 1).max(1)).clamp(MIN_GAP, GAP);
        let fit = (width - (n - 1) * gap) / n;
        bw = box_w.min(fit);
        if bw >= min_box_w || k == 0 {
            break;
        }
        k -= 1;
    }
    let n = 2 * k + 1;
    let total = n * bw + (n - 1) * gap;
    let x0 = ((width - total) / 2).max(0);
    let mut boxes = Vec::new();
    for c in -k..=k {
        let mut col: Vec<(String, u64)> = t
            .nodes
            .iter()
            .filter(|nd| i32::from(nd.column) == c)
            .map(|nd| (name(nd.id), nd.id))
            .collect();
        col.sort();
        let slot = (height / (col.len().max(1) as i32)).max(box_h);
        let x = x0 + (c + k) * (bw + gap);
        for (i, (_, id)) in col.iter().enumerate() {
            let y = i as i32 * slot + (slot - box_h) / 2;
            boxes.push(Placed {
                id: *id,
                rect: Rect {
                    x,
                    y,
                    w: bw,
                    h: box_h,
                },
            });
        }
    }
    Layout {
        boxes,
        hidden_left: t.nodes.iter().any(|nd| i32::from(nd.column) < -k),
        hidden_right: t.nodes.iter().any(|nd| i32::from(nd.column) > k),
    }
}

pub fn hit(l: &Layout, x: i32, y: i32) -> Option<u64> {
    l.boxes.iter().find(|p| p.rect.contains(x, y)).map(|p| p.id)
}

/// Shorten `name` to at most `max_chars` characters, ending in '…' when cut.
pub fn fit(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return String::from(name);
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut s: String = name.chars().take(max_chars - 1).collect();
    s.push('…');
    s
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec;

    fn l(from: u64, to: u64) -> Link {
        Link {
            from,
            to,
            label: String::from("f"),
            pinned: 0,
            kind: Kind::Field,
        }
    }
    fn nm(id: u64) -> String {
        format!("n{id:03}")
    }
    fn run(g: &[Link], focus: u64) -> Thread {
        let mut f = |id: u64, inc: bool| {
            Fetch::Links(
                g.iter()
                    .filter(|k| if inc { k.to == id } else { k.from == id })
                    .cloned()
                    .collect(),
            )
        };
        build(focus, &nm, &mut f)
    }
    fn col(t: &Thread, id: u64) -> Option<i8> {
        t.nodes.iter().find(|n| n.id == id).map(|n| n.column)
    }

    #[test]
    fn sources_left_consumers_right() {
        let t = run(&[l(1, 2), l(1, 3), l(4, 1)], 1);
        assert_eq!(col(&t, 2), Some(-1));
        assert_eq!(col(&t, 3), Some(-1));
        assert_eq!(col(&t, 4), Some(1));
        assert_eq!(t.links.len(), 3);
    }

    #[test]
    fn three_hops_then_depth_cut() {
        let t = run(&[l(1, 2), l(2, 3), l(3, 4), l(4, 5), l(5, 6)], 1);
        assert_eq!(col(&t, 4), Some(-3));
        assert_eq!(col(&t, 5), None);
        assert!(t.nodes.iter().all(|n| n.column >= -3));
        assert!(t.cuts.contains(&Cut::Depth));
    }

    #[test]
    fn exactly_three_hops_has_no_depth_cut() {
        let t = run(&[l(1, 2), l(2, 3), l(3, 4)], 1);
        assert!(t.cuts.is_empty());
    }

    #[test]
    fn cycle_drawn_once() {
        let t = run(&[l(1, 2), l(2, 1)], 1);
        assert_eq!(t.nodes.iter().filter(|n| n.id == 2).count(), 1);
        assert_eq!(col(&t, 2), Some(-1));
        assert_eq!(t.links.len(), 2);
    }

    #[test]
    fn box_bound() {
        let g: Vec<Link> = (100..160).map(|i| l(i, 1)).collect();
        let t = run(&g, 1);
        assert_eq!(t.nodes.len(), MAX_BOXES);
        assert!(t.cuts.contains(&Cut::Boxes));
        assert_eq!(t.nodes.iter().find(|n| n.id == 1).unwrap().more, 13);
        assert!(
            t.links
                .iter()
                .all(|k| t.nodes.iter().any(|n| n.id == k.from))
        );
    }

    #[test]
    fn request_bound() {
        // A wide, deep graph: every request must stay within the bound.
        let mut g = Vec::new();
        for i in 1..=6u64 {
            g.push(l(1, 10 + i));
            for j in 1..=6u64 {
                g.push(l(10 + i, 100 + i * 10 + j));
                g.push(l(100 + i * 10 + j, 1000 + i * 10 + j));
            }
        }
        let mut count = 0usize;
        let mut f = |id: u64, inc: bool| {
            count += 1;
            Fetch::Links(
                g.iter()
                    .filter(|k| if inc { k.to == id } else { k.from == id })
                    .cloned()
                    .collect(),
            )
        };
        let t = build(1, &nm, &mut f);
        assert!(count <= MAX_REQUESTS);
        assert!(t.nodes.len() <= MAX_BOXES);
    }

    #[test]
    fn exhausted_node() {
        let g = [l(1, 2), l(2, 3)];
        let mut f = |id: u64, inc: bool| {
            if id == 2 && !inc {
                return Fetch::TooMany;
            }
            Fetch::Links(
                g.iter()
                    .filter(|k| if inc { k.to == id } else { k.from == id })
                    .cloned()
                    .collect(),
            )
        };
        let t = build(1, &nm, &mut f);
        assert!(t.nodes.iter().find(|n| n.id == 2).unwrap().too_many);
        assert_eq!(col(&t, 3), None);
    }

    #[test]
    fn pinned_label_kept() {
        let mut p = l(1, 2);
        p.pinned = 2;
        let t = run(&[p], 1);
        assert_eq!(t.links[0].pinned, 2);
    }

    #[test]
    fn lone_focus() {
        let t = run(&[], 7);
        assert_eq!(t.nodes.len(), 1);
        assert!(t.cuts.is_empty() && t.links.is_empty());
    }

    #[test]
    fn column_sorted_by_name() {
        let t = run(&[l(1, 30), l(1, 10), l(1, 20)], 1);
        let lay = layout(&t, &nm, 800, 400, 120, 60, 30);
        let mut left: Vec<&Placed> = lay.boxes.iter().filter(|p| p.id != 1).collect();
        left.sort_by_key(|p| p.rect.y);
        assert_eq!(
            left.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
    }

    #[test]
    fn long_name_truncated() {
        let s = fit("Preventivo cucina definitivo rev", 12);
        assert_eq!(s, "Preventivo …");
        assert!(s.chars().count() <= 12);
        assert_eq!(fit("short", 12), "short");
    }

    #[test]
    fn narrow_window_hides_outer_columns() {
        let t = run(&[l(1, 2), l(2, 3), l(3, 4), l(5, 1), l(6, 5), l(7, 6)], 1);
        // The gaps shrink to keep five columns visible at 400 px.
        let lay = layout(&t, &nm, 400, 300, 120, 60, 30);
        assert!(lay.hidden_left && lay.hidden_right);
        assert_eq!(lay.boxes.len(), 5);
        assert!(lay.boxes.iter().all(|p| p.id != 4 && p.id != 7));
        assert!(
            lay.boxes
                .iter()
                .all(|p| p.rect.x >= 0 && p.rect.x + p.rect.w <= 400)
        );
        for (i, a) in lay.boxes.iter().enumerate() {
            for b in &lay.boxes[i + 1..] {
                let apart = a.rect.x + a.rect.w <= b.rect.x
                    || b.rect.x + b.rect.w <= a.rect.x
                    || a.rect.y + a.rect.h <= b.rect.y
                    || b.rect.y + b.rect.h <= a.rect.y;
                assert!(apart);
            }
        }
    }

    #[test]
    fn hit_finds_box() {
        let t = run(&[l(1, 2), l(3, 1)], 1);
        let lay = layout(&t, &nm, 600, 300, 120, 60, 30);
        for p in &lay.boxes {
            assert_eq!(
                hit(&lay, p.rect.x + p.rect.w / 2, p.rect.y + p.rect.h / 2),
                Some(p.id)
            );
        }
        let a = lay.boxes.iter().find(|p| p.id == 2).unwrap().rect;
        assert_eq!(hit(&lay, a.x + a.w + 1, a.y + a.h / 2), None);
    }
}
