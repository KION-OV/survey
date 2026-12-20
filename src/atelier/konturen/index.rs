//! Statischer AABB-Baum in Tiefenreihenfolge. Ein Teilbaum lässt sich über
//! einen einzigen Index überspringen, ohne Rasterweite oder globale Ursprungswahl.
use super::{Pt, EPS};

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    lo: Pt,
    hi: Pt,
}
impl Bounds {
    pub fn point(p: Pt) -> Self {
        Self { lo: p, hi: p }
    }
    pub fn segment(a: Pt, b: Pt) -> Self {
        Self {
            lo: Pt::new(a.x.min(b.x), a.y.min(b.y)),
            hi: Pt::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }
    pub fn extend(&mut self, p: Pt) {
        self.lo.x = self.lo.x.min(p.x);
        self.lo.y = self.lo.y.min(p.y);
        self.hi.x = self.hi.x.max(p.x);
        self.hi.y = self.hi.y.max(p.y);
    }
    // Wandachsen einschließlich der bisherigen EPS-Toleranz.
    pub fn touches(self, b: Self) -> bool {
        self.hi.x + EPS >= b.lo.x
            && b.hi.x + EPS >= self.lo.x
            && self.hi.y + EPS >= b.lo.y
            && b.hi.y + EPS >= self.lo.y
    }
    // Der Mittelpunkt einer Kante bzw. ein Flächenpunkt muss strikt innen liegen.
    pub fn interior(self, b: Self) -> bool {
        self.hi.x > b.lo.x && b.hi.x > self.lo.x && self.hi.y > b.lo.y && b.hi.y > self.lo.y
    }
}

struct Entry {
    bounds: Bounds,
    id: usize,
}
struct Branch {
    bounds: Bounds,
    first: usize,
    end: usize,
    skip: usize,
}
pub(super) struct Index {
    branches: Vec<Branch>,
    entries: Vec<Entry>,
}
const LEAF: usize = 8;
impl Index {
    pub fn new(bounds: impl Iterator<Item = Bounds>) -> Self {
        let entries: Vec<_> = bounds
            .enumerate()
            .map(|(id, bounds)| Entry { bounds, id })
            .collect();
        let branches = Vec::with_capacity(entries.len() / 2 + 1);
        let mut this = Self { branches, entries };
        if !this.entries.is_empty() {
            this.build(0, this.entries.len());
        }
        this
    }
    fn build(&mut self, first: usize, end: usize) {
        let data = &mut self.entries[first..end];
        let mut bounds = data[0].bounds;
        for v in &data[1..] {
            bounds.extend(v.bounds.lo);
            bounds.extend(v.bounds.hi);
        }
        let here = self.branches.len();
        self.branches.push(Branch {
            bounds,
            first,
            end,
            skip: 0,
        });
        if data.len() > LEAF {
            let x_axis = bounds.hi.x - bounds.lo.x >= bounds.hi.y - bounds.lo.y;
            let key = |v: &Entry| {
                if x_axis {
                    v.bounds.lo.x + v.bounds.hi.x
                } else {
                    v.bounds.lo.y + v.bounds.hi.y
                }
            };
            let half = data.len() / 2;
            data.select_nth_unstable_by(half, |a, b| {
                key(a).total_cmp(&key(b)).then(a.id.cmp(&b.id))
            });
            self.build(first, first + half);
            self.build(first + half, end);
        }
        self.branches[here].skip = self.branches.len();
    }
    /// true bei vorzeitigem Treffer, None bei überschrittenem Rechenbudget.
    pub fn any(
        &self,
        mut overlaps: impl FnMut(Bounds) -> bool,
        budget: &mut usize,
        mut visit: impl FnMut(usize) -> Option<bool>,
    ) -> Option<bool> {
        let mut cursor = 0;
        while let Some(node) = self.branches.get(cursor) {
            *budget = budget.checked_sub(1)?;
            if !overlaps(node.bounds) {
                cursor = node.skip;
                continue;
            }
            cursor += 1;
            let len = node.end - node.first;
            if len <= LEAF {
                *budget = budget.checked_sub(len)?;
                for e in &self.entries[node.first..node.end] {
                    if overlaps(e.bounds) && visit(e.id)? {
                        return Some(true);
                    }
                }
            }
        }
        Some(false)
    }
}
