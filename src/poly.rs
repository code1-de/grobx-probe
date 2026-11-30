use crate::Failed;
use crate::id::{ElementId, MonoId};

/// A nonzero polynomial, its monomials in decreasing order, none twice.
pub(crate) struct Poly {
    pub(crate) monomials: Vec<MonoId>,
    pub(crate) coefs: Vec<u32>,
}

impl Poly {
    pub(crate) fn lead(&self) -> MonoId {
        debug_assert_ne!(self.monomials.len(), 0);
        unsafe { *self.monomials.get_unchecked(0) }
    }
}

/// The elements in the order they entered, each monic. No leading monomial divides another.
#[derive(Default)]
pub(crate) struct Basis {
    elements: Vec<Poly>,
    lead: Vec<MonoId>,
}

impl Basis {
    pub(crate) fn push(&mut self, poly: Poly) -> Result<ElementId, Failed> {
        let i = ElementId::new(self.elements.len())?;
        self.lead.push(poly.lead());
        self.elements.push(poly);
        Ok(i)
    }

    pub(crate) fn len(&self) -> usize {
        self.elements.len()
    }

    pub(crate) fn into_elements(self) -> Vec<Poly> {
        self.elements
    }

    pub(crate) fn element(&self, i: ElementId) -> &Poly {
        debug_assert!(i.index() < self.elements.len());
        unsafe { self.elements.get_unchecked(i.index()) }
    }

    pub(crate) fn lead(&self, i: ElementId) -> MonoId {
        debug_assert!(i.index() < self.lead.len());
        unsafe { *self.lead.get_unchecked(i.index()) }
    }
}
