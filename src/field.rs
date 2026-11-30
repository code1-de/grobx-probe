//! GF(p) for p below 2^16, where a dense row of signed 64-bit sums takes its subtractions unreduced.

use crate::id::MonoId;
use crate::narrow::Narrow;

/// A row takes one subtraction of a product below p² per pivot, so below this bound no sum overflows before the entry
/// is taken.
const DELAY_BOUND: u32 = 1 << 16;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Field {
    p: u32,
}

impl Field {
    /// The field of the prime `p`; None where `p` is past the bound.
    pub(crate) fn new(p: u32) -> Option<Field> {
        (p > 1 && p < DELAY_BOUND).then_some(Field { p })
    }

    pub(crate) fn coef(self, v: u64) -> u32 {
        (v % u64::from(self.p)).narrow()
    }

    pub(crate) fn mul(self, a: u32, b: u32) -> u32 {
        (u64::from(a) * u64::from(b) % u64::from(self.p)).narrow()
    }

    pub(crate) fn inv(self, a: u32) -> Option<u32> {
        if a == 0 {
            return None;
        }
        let (mut r0, mut r1) = (i64::from(self.p), i64::from(a));
        let (mut t0, mut t1) = (0i64, 1i64);
        while r1 != 0 {
            let q = r0 / r1;
            (r0, r1) = (r1, r0 - q * r1);
            (t0, t1) = (t1, t0 - q * t1);
        }
        debug_assert_eq!(r0, 1, "p is prime");
        Some(t0.rem_euclid(i64::from(self.p)).narrow())
    }

    /// Writes the row into the dense row.
    ///
    /// # Safety
    ///
    /// Every column is below the dense row's length.
    pub(crate) unsafe fn load(dense: &mut [i64], cols: &[MonoId], coefs: &[u32]) {
        debug_assert_eq!(cols.len(), coefs.len());
        for (&c, &v) in cols.iter().zip(coefs) {
            unsafe { *entry(dense, c) = i64::from(v) };
        }
    }

    /// Subtracts `c` times the row from the dense row.
    ///
    /// # Safety
    ///
    /// Every column is below the dense row's length.
    pub(crate) unsafe fn sub_mul(dense: &mut [i64], cols: &[MonoId], coefs: &[u32], c: u32) {
        debug_assert_eq!(cols.len(), coefs.len());
        let c = i64::from(c);
        let (cc, ct) = cols.as_chunks::<4>();
        let (vc, vt) = coefs.as_chunks::<4>();
        unsafe {
            for (k, w) in cc.iter().zip(vc) {
                *entry(dense, k[0]) -= c * i64::from(w[0]);
                *entry(dense, k[1]) -= c * i64::from(w[1]);
                *entry(dense, k[2]) -= c * i64::from(w[2]);
                *entry(dense, k[3]) -= c * i64::from(w[3]);
            }
            for (&col, &v) in ct.iter().zip(vt) {
                *entry(dense, col) -= c * i64::from(v);
            }
        }
    }

    /// The entry reduced modulo p, leaving zero behind.
    pub(crate) fn take(self, entry: &mut i64) -> u32 {
        if *entry == 0 {
            return 0;
        }
        let v = entry.rem_euclid(i64::from(self.p)).narrow();
        *entry = 0;
        v
    }
}

#[inline(always)]
unsafe fn entry(dense: &mut [i64], col: MonoId) -> &mut i64 {
    debug_assert!(col.index() < dense.len());
    unsafe { dense.get_unchecked_mut(col.index()) }
}
