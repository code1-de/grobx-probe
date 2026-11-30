//! The signatures of the elements, the order of their ratios signature / leading monomial, the known syzygies, and the
//! S-pairs' criteria.

use std::cmp::Ordering;

use crate::Failed;
use crate::id::{ElementId, MonoId};
use crate::monomial::{self, VARIABLES};
use crate::narrow::Narrow;
use crate::poly::Basis;
use crate::table::{Table, find_passing};

/// The monomial times the unit vector of the input `index`, ordered by the monomial first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sig {
    pub(crate) monomial: MonoId,
    pub(crate) index: u32,
}

impl Sig {
    pub(crate) fn cmp(self, other: Sig, table: &Table) -> Ordering {
        table
            .cmp(self.monomial, other.monomial)
            .then(self.index.cmp(&other.index))
    }

    pub(crate) fn mul(self, t: MonoId, table: &mut Table) -> Result<Sig, Failed> {
        Ok(Sig {
            monomial: table.mul(t, self.monomial)?,
            index: self.index,
        })
    }
}

/// Compares the ratios `s_a / l_a` and `s_b / l_b`.
fn cmp_ratio(
    table: &Table,
    (s_a, l_a): (MonoId, MonoId),
    (s_b, l_b): (MonoId, MonoId),
) -> Result<Ordering, Failed> {
    let mut left = [0u32; VARIABLES];
    let mut right = [0u32; VARIABLES];
    for variable in 0..VARIABLES {
        let left_exponent = table.exponent(s_a, variable) + table.exponent(l_b, variable);
        let right_exponent = table.exponent(s_b, variable) + table.exponent(l_a, variable);
        let common = left_exponent.min(right_exponent);
        (left[variable], right[variable]) = (left_exponent - common, right_exponent - common);
    }
    let (left_words, left_degree) = monomial::encode(&left)?;
    let (right_words, right_degree) = monomial::encode(&right)?;
    Ok(left_degree
        .cmp(&right_degree)
        .then_with(|| monomial::cmp_revlex(&left_words, &right_words)))
}

/// The syzygy signatures of one input.
#[derive(Clone, Default)]
struct Syzygies {
    ids: Vec<MonoId>,
    masks: Vec<u32>,
    /// The position that divided last, tried first.
    last: usize,
}

impl Syzygies {
    fn divides(&mut self, table: &Table, m: &monomial::Words, mask: u32) -> bool {
        let not_m = !mask;
        let (ids, masks) = (&self.ids, &self.masks);
        let divides = |k: usize| monomial::divides(table.monomial(ids[k]), m);
        let last = self.last;
        if last < masks.len() && masks[last] & not_m == 0 && divides(last) {
            return true;
        }
        match find_passing(masks, mask, divides) {
            Some(k) => {
                self.last = k;
                true
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy)]
struct Entry {
    element: ElementId,
    lead: MonoId,
}

pub(crate) struct Signatures {
    sig: Vec<Sig>,
    /// A number an element, in the order of the ratios.
    tau: Vec<u64>,
    /// The elements by increasing ratio.
    sorted: Vec<Entry>,
    masks: Vec<u32>,
    by_index: Vec<Vec<ElementId>>,
    syzygies: Vec<Syzygies>,
}

impl Signatures {
    pub(crate) fn new(inputs: usize) -> Signatures {
        Signatures {
            sig: Vec::new(),
            tau: Vec::new(),
            sorted: Vec::new(),
            masks: Vec::new(),
            by_index: vec![Vec::new(); inputs],
            syzygies: vec![Syzygies::default(); inputs],
        }
    }

    /// Records the signature of the element the basis holds past those recorded.
    pub(crate) fn push(&mut self, table: &Table, basis: &Basis, sig: Sig) -> Result<(), Failed> {
        debug_assert_eq!(basis.len(), self.sig.len() + 1);
        let element = ElementId::at(self.sig.len());
        let lead = basis.lead(element);
        let class = |e: &Entry| -> Result<Ordering, Failed> {
            let s = self.sig[e.element.index()];
            let ratio = cmp_ratio(table, (s.monomial, e.lead), (sig.monomial, lead))?;
            Ok(ratio.then(s.index.cmp(&sig.index)))
        };
        let (mut lo, mut hi) = (0, self.sorted.len());
        while lo < hi {
            let mid = usize::midpoint(lo, hi);
            match class(&self.sorted[mid])? {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => return Err(Failed("two elements of one ratio")),
            }
        }
        let below = lo
            .checked_sub(1)
            .map_or(0, |k| self.tau[self.sorted[k].element.index()]);
        let above = self
            .sorted
            .get(lo)
            .map_or(u64::MAX, |e| self.tau[e.element.index()]);
        if above - below < 2 {
            return Err(Failed("no number left between two ratios"));
        }
        self.sig.push(sig);
        self.tau.push(below + (above - below) / 2);
        self.sorted.insert(lo, Entry { element, lead });
        self.masks.insert(lo, table.mask(lead));
        self.by_index[sig.index as usize].push(element);
        Ok(())
    }

    pub(crate) fn sig(&self, element: ElementId) -> Sig {
        debug_assert!(element.index() < self.sig.len());
        unsafe { *self.sig.get_unchecked(element.index()) }
    }

    pub(crate) fn push_syzygy(&mut self, table: &Table, sig: Sig) {
        let known = &mut self.syzygies[sig.index as usize];
        known.ids.push(sig.monomial);
        known.masks.push(table.mask(sig.monomial));
    }

    /// Whether a syzygy signature divides the signature whose monomial the table formed last.
    pub(crate) fn is_syzygy_formed(&mut self, table: &Table, formed: &Formed) -> bool {
        self.syzygies[formed.index as usize].divides(table, table.formed(), formed.mask)
    }

    /// Of the elements whose signature divides `sig`, the one of the largest ratio.
    pub(crate) fn reductant(&self, table: &Table, sig: Sig) -> Option<ElementId> {
        self.by_index[sig.index as usize]
            .iter()
            .copied()
            .filter(|e| table.divides(self.sig[e.index()].monomial, sig.monomial))
            .max_by_key(|e| self.tau[e.index()])
    }

    /// Of the elements whose leading monomial divides `m`, the one of the least ratio.
    pub(crate) fn reducer(&self, table: &Table, m: MonoId) -> Option<ElementId> {
        let words = table.monomial(m);
        let sorted = &self.sorted;
        find_passing(&self.masks, table.mask(m), |k| {
            monomial::divides(table.monomial(sorted[k].lead), words)
        })
        .map(|k| sorted[k].element)
    }
}

/// An S-pair's signature, its monomial formed in the table and not entered.
pub(crate) struct Formed {
    pub(crate) index: u32,
    pub(crate) degree: u32,
    pub(crate) mask: u32,
}

/// The signature of the S-pair of two elements: that of the one of the larger ratio.
pub(crate) fn pair(
    table: &mut Table,
    basis: &Basis,
    sigs: &Signatures,
    g: ElementId,
    h: ElementId,
) -> Result<Formed, Failed> {
    let (larger, smaller) = if sigs.tau[g.index()] > sigs.tau[h.index()] {
        (g, h)
    } else {
        (h, g)
    };
    let larger_sig = sigs.sig(larger);
    let degree =
        table.form_quotient(larger_sig.monomial, basis.lead(larger), basis.lead(smaller))?;
    let mask = monomial::mask(table.formed());
    Ok(Formed {
        index: larger_sig.index,
        degree,
        mask,
    })
}

/// A bit for each pair of elements that is settled.
#[derive(Default)]
pub(crate) struct Triangle {
    rows: Vec<Vec<u64>>,
}

impl Triangle {
    pub(crate) fn grow(&mut self, elements: usize) {
        while self.rows.len() < elements {
            let j = self.rows.len();
            self.rows.push(vec![0; j.div_ceil(64)]);
        }
    }

    pub(crate) fn get(&self, i: ElementId, j: ElementId) -> bool {
        let (i, j) = (i.min(j).index(), i.max(j).index());
        debug_assert!(j < self.rows.len() && i / 64 < self.rows[j].len());
        unsafe { self.rows.get_unchecked(j).get_unchecked(i / 64) >> (i % 64) & 1 != 0 }
    }

    pub(crate) fn set(&mut self, i: ElementId, j: ElementId) {
        let (i, j) = (i.min(j).index(), i.max(j).index());
        self.rows[j][i / 64] |= 1 << (i % 64);
    }
}

/// The base divisor of a new element's signature, which settles pairs without forming them.
pub(crate) struct BaseDivisor {
    low: Option<(ElementId, monomial::Words)>,
}

impl BaseDivisor {
    pub(crate) fn of(table: &Table, basis: &Basis, sigs: &Signatures, t: ElementId) -> BaseDivisor {
        let larger = |e: ElementId, best: Option<ElementId>| {
            best.is_none_or(|b| sigs.tau[e.index()] > sigs.tau[b.index()])
        };
        let b = basis.lead(t);
        let s = sigs.sig(t);
        let mut alpha = None;
        for &e in &sigs.by_index[s.index as usize] {
            if e >= t {
                break;
            }
            if larger(e, alpha) && table.divides(sigs.sig(e).monomial, s.monomial) {
                alpha = Some(e);
            }
        }
        let low = alpha.map(|a| {
            let (lead, sa) = (basis.lead(a), sigs.sig(a).monomial);
            let v: [u32; VARIABLES] = std::array::from_fn(|i| {
                let p =
                    table.exponent(lead, i) + table.exponent(s.monomial, i) - table.exponent(sa, i);
                // Where the new lead stays within it, no exponent is held against the variable.
                if table.exponent(b, i) <= p {
                    monomial::MAX_DEGREE
                } else {
                    p
                }
            });
            (a, monomial::pack(&v))
        });
        BaseDivisor { low }
    }

    /// Whether the pair of `t`, whose base divisor this is, and `g` is settled.
    pub(crate) fn eliminates(
        &self,
        table: &Table,
        basis: &Basis,
        sigs: &Signatures,
        triangle: &Triangle,
        t: ElementId,
        g: ElementId,
    ) -> bool {
        let tau = |e: ElementId| sigs.tau[e.index()];
        let (tg, tt) = (tau(g), tau(t));
        self.low.as_ref().is_some_and(|(a, v)| {
            *a != g
                && tg < tau(*a)
                && tg < tt
                && triangle.get(*a, g)
                && monomial::divides(table.monomial(basis.lead(g)), v)
        })
    }
}

/// The signatures still to be reduced, a list an input.
pub(crate) struct Queue {
    pending: Vec<Vec<MonoId>>,
}

impl Queue {
    pub(crate) fn new(inputs: usize) -> Queue {
        Queue {
            pending: vec![Vec::new(); inputs],
        }
    }

    pub(crate) fn push(&mut self, sig: Sig) {
        self.pending[sig.index as usize].push(sig.monomial);
    }

    /// Takes the signatures of the least degree.
    pub(crate) fn pop_least(&mut self, table: &Table) -> Vec<Sig> {
        let least = self
            .pending
            .iter()
            .flat_map(|p| p.iter().map(|&m| table.degree(m)))
            .min();
        let Some(d) = least else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (index, pending) in self.pending.iter_mut().enumerate() {
            pending.retain(|&monomial| {
                if table.degree(monomial) != d {
                    return true;
                }
                out.push(Sig {
                    monomial,
                    index: index.narrow(),
                });
                false
            });
        }
        out
    }
}
