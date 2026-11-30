//! Every monomial of the run, once each, found by a hash that is additive: the hash of a product is the sum of its
//! factors' hashes.

use std::cmp::Ordering;

use crate::Failed;
use crate::id::MonoId;
use crate::monomial::{self, VARIABLES, Words};
use crate::narrow::{Narrow, low_half};

const EMPTY_SLOT: u64 = u64::MAX;
const SLOTS: usize = 1 << 10;
/// The table keeps this many slots a monomial at least.
const LOAD: usize = 2;
/// The masks that `find_passing` tests at once.
const BLOCK: usize = 8;

pub(crate) struct Table {
    multipliers: [u64; VARIABLES],
    words: Vec<Words>,
    degree: Vec<u32>,
    hash: Vec<u64>,
    mask: Vec<u32>,
    column: Vec<MonoId>,
    stamp: Vec<u32>,
    slots: Vec<u64>,
    shift: u32,
    scratch: Words,
}

/// splitmix64, the source of the hash's multipliers.
fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Table {
    pub(crate) fn new(seed: u64) -> Table {
        let mut state = seed;
        Table {
            multipliers: std::array::from_fn(|_| splitmix(&mut state)),
            words: Vec::new(),
            degree: Vec::new(),
            hash: Vec::new(),
            mask: Vec::new(),
            column: Vec::new(),
            stamp: Vec::new(),
            slots: vec![EMPTY_SLOT; SLOTS],
            shift: u64::BITS - SLOTS.trailing_zeros(),
            scratch: Words::default(),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.degree.len()
    }

    pub(crate) fn monomial(&self, id: MonoId) -> &Words {
        unsafe { entry(&self.words, id) }
    }

    pub(crate) fn exponent(&self, id: MonoId, i: usize) -> u32 {
        monomial::exponent(self.monomial(id), i)
    }

    pub(crate) fn degree(&self, id: MonoId) -> u32 {
        unsafe { *entry(&self.degree, id) }
    }

    fn hash(&self, id: MonoId) -> u64 {
        unsafe { *entry(&self.hash, id) }
    }

    pub(crate) fn mask(&self, id: MonoId) -> u32 {
        unsafe { *entry(&self.mask, id) }
    }

    pub(crate) fn column(&self, id: MonoId) -> MonoId {
        unsafe { *entry(&self.column, id) }
    }

    pub(crate) fn set_column(&mut self, id: MonoId, column: MonoId) {
        unsafe { *entry_mut(&mut self.column, id) = column };
    }

    /// Grevlex.
    pub(crate) fn cmp(&self, a: MonoId, b: MonoId) -> Ordering {
        self.degree(a)
            .cmp(&self.degree(b))
            .then_with(|| monomial::cmp_revlex(self.monomial(a), self.monomial(b)))
    }

    pub(crate) fn key(&self, id: MonoId) -> u128 {
        monomial::grevlex_key(self.monomial(id), self.degree(id))
    }

    pub(crate) fn divides(&self, a: MonoId, b: MonoId) -> bool {
        self.mask(a) & !self.mask(b) == 0 && monomial::divides(self.monomial(a), self.monomial(b))
    }

    pub(crate) fn intern(&mut self, exponents: &[u32; VARIABLES]) -> Result<MonoId, Failed> {
        let (words, degree) = monomial::encode(exponents)?;
        self.scratch = words;
        self.intern_formed(degree)
    }

    pub(crate) fn mul(&mut self, a: MonoId, b: MonoId) -> Result<MonoId, Failed> {
        let degree = monomial::product_degree(self.degree(a), self.degree(b))?;
        let hash = self.hash(a).wrapping_add(self.hash(b));
        let (wa, wb) = (*self.monomial(a), *self.monomial(b));
        match self.find(hash, |c| monomial::is_product(&wa, &wb, c)) {
            Ok(id) => Ok(id),
            Err(slot) => {
                self.scratch = monomial::mul(&wa, &wb);
                self.insert(slot, hash, degree)
            }
        }
    }

    #[inline(never)]
    fn mul_miss(
        &mut self,
        slot: usize,
        hash: u64,
        product: Words,
        degree: u32,
    ) -> Result<MonoId, Failed> {
        self.scratch = product;
        self.insert(slot, hash, degree)
    }

    /// Appends to `cols` the products of `t` with each of `monomials`, and to `fresh` those not yet stamped with
    /// `round`, which it stamps.
    ///
    /// # Safety
    ///
    /// `t` and every one of `monomials` are ids of this table.
    pub(crate) unsafe fn row_products(
        &mut self,
        t: MonoId,
        monomials: &[MonoId],
        round: u32,
        cols: &mut Vec<MonoId>,
        fresh: &mut Vec<MonoId>,
    ) -> Result<(), Failed> {
        let mut a = self.arrays();
        let t = t.index();
        debug_assert!(t < a.len);
        let (dt, ht, tw) = unsafe { (*a.degree.add(t), *a.hash.add(t), *a.words.add(t)) };
        cols.reserve(monomials.len());
        for &u in monomials {
            let u = u.index();
            debug_assert!(u < a.len);
            let (du, hu, uw) = unsafe { (*a.degree.add(u), *a.hash.add(u), *a.words.add(u)) };
            let degree = monomial::product_degree(dt, du)?;
            let hash = ht.wrapping_add(hu);
            let tag = low_half(hash);
            let product = monomial::mul(&tw, &uw);
            let mut slot: usize = (hash >> a.shift).narrow();
            let id = loop {
                debug_assert!(slot <= a.last);
                let s = unsafe { *a.slots.add(slot) };
                if s == EMPTY_SLOT {
                    let id = self.mul_miss(slot, hash, product, degree)?;
                    a = self.arrays();
                    break id;
                }
                let id = MonoId::from_raw(low_half(s));
                debug_assert!(id.index() < a.len);
                if (s >> u32::BITS) as u32 == tag && unsafe { *a.words.add(id.index()) } == product
                {
                    break id;
                }
                slot = (slot + 1) & a.last;
            };
            cols.push(id);
            unsafe {
                let stamp = a.stamp.add(id.index());
                if *stamp != round {
                    *stamp = round;
                    fresh.push(id);
                }
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn arrays(&mut self) -> Arrays {
        Arrays {
            degree: self.degree.as_ptr(),
            hash: self.hash.as_ptr(),
            words: self.words.as_ptr(),
            slots: self.slots.as_ptr(),
            stamp: self.stamp.as_mut_ptr(),
            last: self.slots.len() - 1,
            shift: self.shift,
            len: self.degree.len(),
        }
    }

    /// `a / b`, where `b` divides `a`.
    pub(crate) fn div(&mut self, a: MonoId, b: MonoId) -> Result<MonoId, Failed> {
        debug_assert!(self.divides(b, a));
        let degree = self.degree(a) - self.degree(b);
        let hash = self.hash(a).wrapping_sub(self.hash(b));
        let (wa, wb) = (*self.monomial(a), *self.monomial(b));
        match self.find(hash, |c| monomial::is_product(c, &wb, &wa)) {
            Ok(id) => Ok(id),
            Err(slot) => {
                self.scratch = monomial::div(&wa, &wb);
                self.insert(slot, hash, degree)
            }
        }
    }

    /// Forms `s·y / gcd(x, y)` without entering it, and returns its degree; `formed` reads it.
    pub(crate) fn form_quotient(&mut self, s: MonoId, x: MonoId, y: MonoId) -> Result<u32, Failed> {
        let (words, degree) =
            monomial::mul_quotient(self.monomial(s), self.monomial(x), self.monomial(y))?;
        self.scratch = words;
        Ok(degree)
    }

    pub(crate) fn formed(&self) -> &Words {
        &self.scratch
    }

    /// Enters the monomial formed last, of the degree `degree`.
    pub(crate) fn intern_formed(&mut self, degree: u32) -> Result<MonoId, Failed> {
        let hash = (0..VARIABLES).fold(0u64, |h, i| {
            h.wrapping_add(
                self.multipliers[i].wrapping_mul(u64::from(monomial::exponent(&self.scratch, i))),
            )
        });
        let scratch = self.scratch;
        match self.find(hash, |c| *c == scratch) {
            Ok(id) => Ok(id),
            Err(slot) => self.insert(slot, hash, degree),
        }
    }

    /// The monomial of the hash `hash` that `same` accepts, or the empty slot where it belongs.
    #[inline(always)]
    fn find(&self, hash: u64, same: impl Fn(&Words) -> bool) -> Result<MonoId, usize> {
        let last = self.slots.len() - 1;
        let tag = low_half(hash);
        let mut slot: usize = (hash >> self.shift).narrow();
        loop {
            debug_assert!(slot <= last);
            let s = unsafe { *self.slots.get_unchecked(slot) };
            if s == EMPTY_SLOT {
                return Err(slot);
            }
            let id = MonoId::from_raw(low_half(s));
            if (s >> u32::BITS) as u32 == tag && same(self.monomial(id)) {
                return Ok(id);
            }
            slot = (slot + 1) & last;
        }
    }

    fn insert(&mut self, slot: usize, hash: u64, degree: u32) -> Result<MonoId, Failed> {
        let id = MonoId::new(self.degree.len())?;
        self.words.push(self.scratch);
        self.degree.push(degree);
        self.hash.push(hash);
        self.mask.push(monomial::mask(&self.scratch));
        self.column.push(MonoId::NONE);
        self.stamp.push(0);
        self.slots[slot] = slot_of(hash, id);
        if LOAD * self.len() > self.slots.len() {
            self.grow();
        }
        Ok(id)
    }

    fn grow(&mut self) {
        let size = 2 * self.slots.len();
        self.slots.clear();
        self.slots.resize(size, EMPTY_SLOT);
        self.shift -= 1;
        let last = size - 1;
        for (id, &hash) in self.hash.iter().enumerate() {
            let mut slot: usize = (hash >> self.shift).narrow();
            while self.slots[slot] != EMPTY_SLOT {
                slot = (slot + 1) & last;
            }
            self.slots[slot] = slot_of(hash, MonoId::at(id));
        }
    }
}

/// The first position whose mask has no bit outside `mask` and that `test` accepts.
#[inline(always)]
pub(crate) fn find_passing(
    masks: &[u32],
    mask: u32,
    mut test: impl FnMut(usize) -> bool,
) -> Option<usize> {
    let not_m = !mask;
    let (blocks, rest) = masks.as_chunks::<BLOCK>();
    let mut from = 0;
    while let Some((b, mut candidates)) = next_block(blocks, from, not_m) {
        while candidates != 0 {
            let k = b * BLOCK + candidates.trailing_zeros() as usize;
            candidates &= candidates - 1;
            if test(k) {
                return Some(k);
            }
        }
        from = b + 1;
    }
    let start = blocks.len() * BLOCK;
    (start..)
        .zip(rest)
        .find(|&(k, &mask)| mask & not_m == 0 && test(k))
        .map(|(k, _)| k)
}

#[inline(never)]
fn next_block(blocks: &[[u32; BLOCK]], from: usize, not_m: u32) -> Option<(usize, u32)> {
    for (b, block) in blocks.iter().enumerate().skip(from) {
        let mut candidates = 0u32;
        for (k, &mask) in block.iter().enumerate() {
            candidates |= u32::from(mask & not_m == 0) << k;
        }
        if candidates != 0 {
            return Some((b, candidates));
        }
    }
    None
}

struct Arrays {
    degree: *const u32,
    hash: *const u64,
    words: *const Words,
    slots: *const u64,
    stamp: *mut u32,
    last: usize,
    shift: u32,
    len: usize,
}

fn slot_of(hash: u64, id: MonoId) -> u64 {
    (hash << u32::BITS) | u64::from(id.raw())
}

#[inline(always)]
unsafe fn entry<T>(array: &[T], id: MonoId) -> &T {
    debug_assert!(id.index() < array.len());
    unsafe { array.get_unchecked(id.index()) }
}

#[inline(always)]
unsafe fn entry_mut<T>(array: &mut [T], id: MonoId) -> &mut T {
    debug_assert!(id.index() < array.len());
    unsafe { array.get_unchecked_mut(id.index()) }
}
