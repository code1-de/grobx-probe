//! The matrix of one signature: the rows that the symbolic preprocessing collects, and the reduction of the reductant.

use std::cmp::Ordering;

use crate::Failed;
use crate::field::Field;
use crate::id::{ElementId, MonoId, RowId};
use crate::monomial::PAYLOAD_BITS;
use crate::narrow::Narrow;
use crate::poly::{Basis, Poly};
use crate::sig::{Sig, Signatures};
use crate::table::Table;

/// A row of a matrix: a basis element times a monomial.
#[derive(Clone, Copy)]
pub(crate) struct RowSource {
    pub(crate) element: ElementId,
    pub(crate) multiplier: MonoId,
}

/// The reductant, row 0, and every reducer of a smaller signature.
pub(crate) struct Matrix {
    rows: Vec<RowSource>,
    /// The signature of each row.
    sigs: Vec<Sig>,
    /// The rows' column numbers one after another, a row's from its offset to the next.
    cols: Vec<MonoId>,
    offsets: Vec<usize>,
    /// The monomial of each column, decreasing.
    monomials: Vec<MonoId>,
}

/// A column buffer that outgrows this reserves `RESERVATION` at once, so that it grows without copies.
const RESERVE_PAST: usize = 1 << 18;
const RESERVATION: usize = 1 << 23;

fn make_room(cols: &mut Vec<MonoId>, need: usize) {
    let len = cols.len();
    if cols.capacity() < RESERVATION && len + need > RESERVE_PAST {
        cols.reserve_exact(RESERVATION.max(len + need) - len);
    }
}

impl Matrix {
    fn push(
        &mut self,
        table: &mut Table,
        basis: &Basis,
        (row, sig): (RowSource, Sig),
        round: u32,
        work: &mut Vec<MonoId>,
    ) -> Result<(), Failed> {
        let start = work.len();
        let monomials = &basis.element(row.element).monomials;
        make_room(&mut self.cols, monomials.len());
        // SAFETY: the multiplier and the element's monomials are ids the table gave.
        unsafe { table.row_products(row.multiplier, monomials, round, &mut self.cols, work) }?;
        self.monomials.extend_from_slice(&work[start..]);
        self.offsets.push(self.cols.len());
        self.rows.push(row);
        self.sigs.push(sig);
        Ok(())
    }

    pub(crate) fn build(
        table: &mut Table,
        basis: &Basis,
        sigs: &Signatures,
        round: u32,
        (reductant, signature): (RowSource, Sig),
        mut cols: Vec<MonoId>,
    ) -> Result<Matrix, Failed> {
        cols.clear();
        let mut m = Matrix {
            rows: Vec::new(),
            sigs: Vec::new(),
            cols,
            offsets: vec![0],
            monomials: Vec::new(),
        };
        let mut work: Vec<MonoId> = Vec::new();
        m.push(table, basis, (reductant, signature), round, &mut work)?;
        while let Some(u) = work.pop() {
            let Some(g) = sigs.reducer(table, u) else {
                continue;
            };
            let multiplier = table.div(u, basis.lead(g))?;
            let s = sigs.sig(g).mul(multiplier, table)?;
            if s.cmp(signature, table).is_ge() {
                continue;
            }
            let row = RowSource {
                element: g,
                multiplier,
            };
            m.push(table, basis, (row, s), round, &mut work)?;
        }
        m.number_columns(table)?;
        Ok(m)
    }

    /// Numbers the columns in decreasing order and rewrites the rows' monomials to column numbers.
    fn number_columns(&mut self, table: &mut Table) -> Result<(), Failed> {
        RowId::new(self.rows.len())?;
        sort_decreasing(table, &mut self.monomials);
        for (c, &u) in self.monomials.iter().enumerate() {
            table.set_column(u, MonoId::at(c));
        }
        let mut most = MonoId::at(0);
        for c in &mut self.cols {
            *c = table.column(*c);
            most = most.max(*c);
        }
        // The reduction indexes its dense row by these without a check.
        if !self.cols.is_empty() && most.index() >= self.monomials.len() {
            return Err(Failed("a column past the matrix's columns"));
        }
        Ok(())
    }

    fn row(&self, r: RowId) -> &[MonoId] {
        debug_assert!(r.index() + 1 < self.offsets.len());
        unsafe {
            let (a, b) = (
                *self.offsets.get_unchecked(r.index()),
                *self.offsets.get_unchecked(r.index() + 1),
            );
            debug_assert!(a <= b && b <= self.cols.len());
            self.cols.get_unchecked(a..b)
        }
    }

    fn coefs<'a>(&self, basis: &'a Basis, r: RowId) -> &'a [u32] {
        debug_assert!(r.index() < self.rows.len());
        &basis
            .element(unsafe { self.rows.get_unchecked(r.index()) }.element)
            .coefs
    }

    /// The columns' buffer, for the next matrix.
    pub(crate) fn into_cols(self) -> Vec<MonoId> {
        self.cols
    }
}

fn sort_decreasing(table: &Table, ids: &mut [MonoId]) {
    let mut keyed: Vec<u128> = ids
        .iter()
        .map(|&u| table.key(u) | u128::from(u.raw()))
        .collect();
    keyed.sort_unstable_by(|a, b| b.cmp(a));
    ties(&mut keyed, |a, b| {
        table.cmp(MonoId::from_raw(b), MonoId::from_raw(a))
    });
    for (u, &k) in ids.iter_mut().zip(&keyed) {
        *u = MonoId::from_raw(payload(k));
    }
}

/// The rows by increasing signature.
fn by_signature(table: &Table, sigs: &[Sig]) -> Vec<RowId> {
    let cmp = |a: RowId, b: RowId| sigs[a.index()].cmp(sigs[b.index()], table).then(a.cmp(&b));
    let mut keyed: Vec<u128> = sigs
        .iter()
        .enumerate()
        .map(|(r, s)| table.key(s.monomial) | r as u128)
        .collect();
    keyed.sort_unstable();
    let row = |k: u32| RowId::at(k as usize);
    ties(&mut keyed, |a, b| cmp(row(a), row(b)));
    keyed.iter().map(|&k| row(payload(k))).collect()
}

/// Sorts by `cmp` each run of entries whose keys are equal in their upper bits.
fn ties(keyed: &mut [u128], mut cmp: impl FnMut(u32, u32) -> Ordering) {
    for run in keyed.chunk_by_mut(|&a, &b| a >> PAYLOAD_BITS == b >> PAYLOAD_BITS) {
        if run.len() > 1 {
            run.sort_unstable_by(|&a, &b| cmp(payload(a), payload(b)));
        }
    }
}

/// The number in a sort key's lowest bits.
fn payload(k: u128) -> u32 {
    const _: () = assert!(PAYLOAD_BITS == u32::BITS);
    (k & u128::from(u32::MAX)).narrow()
}

/// The buffers that one matrix hands to the next.
#[derive(Default)]
pub(crate) struct Buffers {
    pub(crate) cols: Vec<MonoId>,
    dense: Vec<i64>,
    row_cols: Vec<MonoId>,
    row_coefs: Vec<u32>,
}

/// No pivot in a column.
const NO_PIVOT: RowId = RowId::NONE;

/// The reductant, reduced by the rows of smaller signature and made monic.
pub(crate) fn reduce(
    field: Field,
    table: &Table,
    basis: &Basis,
    matrix: &Matrix,
    bufs: &mut Buffers,
) -> Result<Poly, Failed> {
    let reductant = RowId::at(0);
    let mut pivot = vec![NO_PIVOT; matrix.monomials.len()];
    for r in by_signature(table, &matrix.sigs) {
        if r != reductant {
            pivot[matrix.row(r)[0].index()] = r;
        }
    }
    let dense = &mut bufs.dense;
    dense.clear();
    dense.resize(matrix.monomials.len(), 0);
    let cols = matrix.row(reductant);
    // SAFETY: `number_columns` checked every column against the dense row's length.
    unsafe { Field::load(dense, cols, matrix.coefs(basis, reductant)) };
    bufs.row_cols.clear();
    bufs.row_coefs.clear();
    for c in cols[0].index()..dense.len() {
        let v = field.take(unsafe { dense.get_unchecked_mut(c) });
        if v == 0 {
            continue;
        }
        let q = unsafe { *pivot.get_unchecked(c) };
        if q == NO_PIVOT {
            bufs.row_cols.push(MonoId::at(c));
            bufs.row_coefs.push(v);
        } else {
            let (pc, pv) = (matrix.row(q), matrix.coefs(basis, q));
            // SAFETY: as above.
            unsafe { Field::sub_mul(dense, &pc[1..], &pv[1..], v) };
        }
    }
    let scale = bufs
        .row_coefs
        .first()
        .and_then(|&c| field.inv(c))
        .ok_or(Failed("a row that reduces to zero"))?;
    // The result takes vectors of its length, and the buffers keep their room.
    Ok(Poly {
        monomials: bufs
            .row_cols
            .iter()
            .map(|c| matrix.monomials[c.index()])
            .collect(),
        coefs: bufs
            .row_coefs
            .iter()
            .map(|&c| field.mul(c, scale))
            .collect(),
    })
}
