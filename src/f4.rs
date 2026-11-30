//! The signature run: one signature a round, from the lowest degree up, until no S-pair is left. On the instance the
//! elements it ends with are the reduced basis as they stand.

use crate::Failed;
use crate::field::Field;
use crate::id::ElementId;
use crate::matrix::{self, Buffers, Matrix, RowSource};
use crate::narrow::Narrow;
use crate::poly::{Basis, Poly};
use crate::sig::{self, BaseDivisor, Queue, Sig, Signatures, Triangle};
use crate::table::Table;

/// The reduced Gröbner basis of the generators, by increasing leading monomial. The generators are monic, and no
/// leading monomial divides another.
pub(crate) fn run(
    field: Field,
    table: &mut Table,
    generators: Vec<Poly>,
) -> Result<Vec<Poly>, Failed> {
    let mut run = SigRun {
        basis: Basis::default(),
        sigs: Signatures::new(generators.len()),
        queue: Queue::new(generators.len()),
        triangle: Triangle::default(),
    };
    for (j, g) in generators.iter().enumerate() {
        for h in &generators[..j] {
            let monomial = table.mul(h.lead(), g.lead())?;
            run.sigs.push_syzygy(
                table,
                Sig {
                    monomial,
                    index: j.narrow(),
                },
            );
        }
    }
    for (i, g) in generators.into_iter().enumerate() {
        let sig = Sig {
            monomial: g.lead(),
            index: i.narrow(),
        };
        run.enter(table, g, sig)?;
    }

    let mut bufs = Buffers::default();
    let mut round = 0;
    loop {
        let popped = run.queue.pop_least(table);
        let s = match popped[..] {
            [] => break,
            [s] => s,
            _ => return Err(Failed("two signatures of one degree")),
        };
        round += 1;
        let g = run
            .sigs
            .reductant(table, s)
            .ok_or(Failed("a signature that no element's divides"))?;
        let multiplier = table.div(s.monomial, run.sigs.sig(g).monomial)?;
        let reductant = (
            RowSource {
                element: g,
                multiplier,
            },
            s,
        );
        let cols = std::mem::take(&mut bufs.cols);
        let m = Matrix::build(table, &run.basis, &run.sigs, round, reductant, cols)?;
        let made = matrix::reduce(field, table, &run.basis, &m, &mut bufs)?;
        run.enter(table, made, s)?;
        bufs.cols = m.into_cols();
    }
    let mut reduced = run.basis.into_elements();
    reduced.sort_by(|a, b| table.cmp(a.lead(), b.lead()));
    Ok(reduced)
}

struct SigRun {
    basis: Basis,
    sigs: Signatures,
    queue: Queue,
    triangle: Triangle,
}

impl SigRun {
    /// Adds an element and queues the signatures of its S-pairs that no criterion settles.
    fn enter(&mut self, table: &mut Table, h: Poly, sig: Sig) -> Result<(), Failed> {
        let new = self.basis.push(h)?;
        self.sigs.push(table, &self.basis, sig)?;
        self.triangle.grow(new.index() + 1);
        let divisor = BaseDivisor::of(table, &self.basis, &self.sigs, new);
        for g in (0..new.index()).map(ElementId::at) {
            if divisor.eliminates(table, &self.basis, &self.sigs, &self.triangle, new, g) {
                self.triangle.set(g, new);
                continue;
            }
            let formed = sig::pair(table, &self.basis, &self.sigs, g, new)?;
            if self.sigs.is_syzygy_formed(table, &formed) {
                self.triangle.set(g, new);
                continue;
            }
            self.queue.push(Sig {
                monomial: table.intern_formed(formed.degree)?,
                index: formed.index,
            });
        }
        Ok(())
    }
}
