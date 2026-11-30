//! The instance's text, and the basis as the text that grobx writes.

use std::fmt::Write;

use crate::Failed;
use crate::field::Field;
use crate::monomial::VARIABLES;
use crate::poly::Poly;
use crate::table::Table;

/// Variables on the first line, the prime on the second, then one polynomial a line: a sum of products of an integer
/// and powers of variables, a comma after each line but the last.
const INSTANCE: &str = include_str!("instance.ms");

pub(crate) struct System {
    names: Vec<&'static str>,
    pub(crate) field: Field,
    /// Monic, in the instance's order.
    pub(crate) generators: Vec<Poly>,
}

const BROKEN: Failed = Failed("the instance is not in its grammar");

/// Reads the instance into `table`.
pub(crate) fn read(table: &mut Table) -> Result<System, Failed> {
    let mut lines = INSTANCE.lines();
    let names: Vec<&str> = lines.next().ok_or(BROKEN)?.split(',').collect();
    if names.len() != VARIABLES {
        return Err(Failed("the instance has another number of variables"));
    }
    let prime = lines.next().and_then(|l| l.parse().ok()).ok_or(BROKEN)?;
    let field = Field::new(prime).ok_or(Failed("the prime is past the field's bound"))?;
    let mut generators = Vec::new();
    for line in lines {
        let mut terms = Vec::new();
        for term in line.trim_end_matches(',').split('+') {
            let mut coef = 1;
            let mut exponents = [0; VARIABLES];
            for factor in term.split('*') {
                if let Ok(number) = factor.parse::<u64>() {
                    coef = field.coef(number);
                    continue;
                }
                let (name, power) = factor.split_once('^').unwrap_or((factor, "1"));
                let at = names.iter().position(|&n| n == name).ok_or(BROKEN)?;
                exponents[at] += power.parse::<u32>().map_err(|_| BROKEN)?;
            }
            terms.push((table.intern(&exponents)?, coef));
        }
        terms.sort_unstable_by(|a, b| table.cmp(b.0, a.0));
        let scale = terms
            .first()
            .and_then(|&(_, c)| field.inv(c))
            .ok_or(BROKEN)?;
        let (monomials, coefs) = terms
            .into_iter()
            .map(|(m, c)| (m, field.mul(c, scale)))
            .unzip();
        generators.push(Poly { monomials, coefs });
    }
    Ok(System {
        names,
        field,
        generators,
    })
}

impl System {
    /// The basis as a list in brackets, a polynomial a line, closed by a colon.
    pub(crate) fn write(&self, table: &Table, basis: &[Poly]) -> String {
        let mut out = String::from("[");
        for (k, poly) in basis.iter().enumerate() {
            if k > 0 {
                out.push_str(",\n");
            }
            for (t, (&m, &c)) in poly.monomials.iter().zip(&poly.coefs).enumerate() {
                if t > 0 {
                    out.push('+');
                }
                self.write_term(&mut out, table, m, c);
            }
        }
        out.push_str("]:\n");
        out
    }

    fn write_term(&self, out: &mut String, table: &Table, m: crate::id::MonoId, c: u32) {
        let unit = table.degree(m) == 0;
        let mut factor = if unit || c != 1 {
            // Writing to a String does not fail.
            write!(out, "{c}").expect("a String takes every write");
            "*"
        } else {
            ""
        };
        for (i, name) in self.names.iter().enumerate() {
            let e = table.exponent(m, i);
            if e == 0 {
                continue;
            }
            out.push_str(factor);
            out.push_str(name);
            if e > 1 {
                write!(out, "^{e}").expect("a String takes every write");
            }
            factor = "*";
        }
    }
}
