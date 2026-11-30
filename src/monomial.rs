//! A monomial of the instance's variables as bytes of exponents, eight to a word. The top bit of each byte stays clear,
//! so that a subtraction tells divisibility for all eight at once.

use std::cmp::Ordering;

use crate::Failed;
use crate::narrow::Narrow;

pub(crate) const VARIABLES: usize = 19;
pub(crate) const WORDS: usize = VARIABLES.div_ceil(LANES);
pub(crate) type Words = [u64; WORDS];

const BITS: u32 = 8;
const LANES: usize = 8;
const LANE: u64 = 0xFF;
pub(crate) const MAX_DEGREE: u32 = 127;
const ONES: u64 = u64::MAX / LANE;
const HIGH: u64 = ONES << (BITS - 1);
/// The bits of a sort key that the order takes; a row or column number fills the rest.
const KEY_BITS: u32 = 96;
pub(crate) const PAYLOAD_BITS: u32 = u128::BITS - KEY_BITS;

const OVERFLOW: Failed = Failed("a degree past the exponents' bytes");

/// The degree of a product of the degrees `da` and `db`.
#[inline]
pub(crate) fn product_degree(da: u32, db: u32) -> Result<u32, Failed> {
    let d = da + db;
    if d > MAX_DEGREE { Err(OVERFLOW) } else { Ok(d) }
}

#[inline(always)]
fn ge(a: u64, b: u64) -> u64 {
    ((a | HIGH) - b) & HIGH
}

#[inline(always)]
fn min(a: u64, b: u64) -> u64 {
    let m = (ge(a, b) >> (BITS - 1)).wrapping_mul(LANE);
    (b & m) | (a & !m)
}

#[inline(always)]
fn lane_sum(w: u64) -> u64 {
    let w = (w & 0x00FF_00FF_00FF_00FF) + ((w >> 8) & 0x00FF_00FF_00FF_00FF);
    let w = (w & 0x0000_FFFF_0000_FFFF) + ((w >> 16) & 0x0000_FFFF_0000_FFFF);
    (w & 0xFFFF_FFFF) + (w >> 32)
}

fn checked_degree(m: &Words) -> Result<u32, Failed> {
    let d: u64 = m.iter().map(|&w| lane_sum(w)).sum();
    u32::try_from(d)
        .ok()
        .filter(|&d| d <= MAX_DEGREE)
        .ok_or(OVERFLOW)
}

#[inline]
pub(crate) fn exponent(m: &Words, i: usize) -> u32 {
    debug_assert!(i < VARIABLES);
    ((m[i / LANES] >> (BITS as usize * (i % LANES))) & LANE) as u32
}

/// The words of the exponents, none of which passes the degree bound.
pub(crate) fn pack(exponents: &[u32; VARIABLES]) -> Words {
    debug_assert!(exponents.iter().all(|&e| e <= MAX_DEGREE));
    let mut out = [0; WORDS];
    for (o, lanes) in out.iter_mut().zip(exponents.chunks(LANES)) {
        *o = lanes
            .iter()
            .enumerate()
            .fold(0, |w, (j, &e)| w | u64::from(e) << (BITS as usize * j));
    }
    out
}

/// The words and the degree of the exponents.
pub(crate) fn encode(exponents: &[u32; VARIABLES]) -> Result<(Words, u32), Failed> {
    let degree: u64 = exponents.iter().map(|&e| u64::from(e)).sum();
    let degree = u32::try_from(degree)
        .ok()
        .filter(|&d| d <= MAX_DEGREE)
        .ok_or(OVERFLOW)?;
    Ok((pack(exponents), degree))
}

/// The product of two monomials whose degrees `product_degree` accepts.
#[inline]
pub(crate) fn mul(a: &Words, b: &Words) -> Words {
    std::array::from_fn(|k| a[k] + b[k])
}

#[inline]
pub(crate) fn is_product(a: &Words, b: &Words, c: &Words) -> bool {
    (0..WORDS).fold(0, |d, k| d | ((a[k] + b[k]) ^ c[k])) == 0
}

#[inline]
pub(crate) fn divides(a: &Words, b: &Words) -> bool {
    (0..WORDS).all(|k| b[k].wrapping_sub(a[k]) & HIGH == 0)
}

/// `a / b`, where `b` divides `a`.
pub(crate) fn div(a: &Words, b: &Words) -> Words {
    debug_assert!(divides(b, a));
    std::array::from_fn(|k| a[k] - b[k])
}

/// `s·y / gcd(x, y)` and its degree.
pub(crate) fn mul_quotient(s: &Words, x: &Words, y: &Words) -> Result<(Words, u32), Failed> {
    let out: Words = std::array::from_fn(|k| s[k] + y[k] - min(x[k], y[k]));
    Ok((out, checked_degree(&out)?))
}

pub(crate) fn cmp_revlex(a: &Words, b: &Words) -> Ordering {
    for (x, y) in a.iter().zip(b).rev() {
        if x != y {
            return y.cmp(x);
        }
    }
    Ordering::Equal
}

/// A key that sorts as grevlex does, as far as its bits reach: the degree, then the complemented exponents from the
/// last variable on, in the top `KEY_BITS` bits.
pub(crate) fn grevlex_key(m: &Words, degree: u32) -> u128 {
    let mut key = u128::from(degree);
    let mut bits = BITS;
    let last = WORDS - 1;
    let used = Narrow::<u32>::narrow(VARIABLES - last * LANES) * BITS;
    for j in (0..=last).rev() {
        let width = if j == last { used } else { u64::BITS };
        let take = width.min(KEY_BITS - bits);
        if take == 0 {
            break;
        }
        let lanes = !m[j] & (u64::MAX >> (u64::BITS - width));
        key = (key << take) | u128::from(lanes >> (width - take));
        bits += take;
    }
    key << (u128::BITS - bits)
}

/// A bit a variable, set where its exponent is nonzero: a monomial divides another only where its mask's bits are among
/// the other's.
pub(crate) fn mask(m: &Words) -> u32 {
    const _: () = assert!(VARIABLES <= u32::BITS as usize);
    let mut mask = 0u32;
    for (k, &w) in m.iter().enumerate() {
        let nonzero = (w + (HIGH - ONES)) & HIGH;
        let bits = ((nonzero >> 7).wrapping_mul(0x0102_0408_1020_4080) >> 56) as u32;
        mask |= bits << (k * LANES);
    }
    mask
}
