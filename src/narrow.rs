/// A conversion to a narrower type, where the caller guarantees that the value fits; debug builds check it.
pub(crate) trait Narrow<T> {
    fn narrow(self) -> T;
}

macro_rules! narrow {
    ($($from:ty => $to:ty),*) => {$(
        impl Narrow<$to> for $from {
            #[inline]
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the fit is the caller's guarantee, asserted under debug assertions"
            )]
            fn narrow(self) -> $to {
                debug_assert!(<$to>::try_from(self).is_ok());
                self as $to
            }
        }
    )*};
}

narrow!(i64 => u32, u128 => u32, u64 => u32, u64 => usize, usize => u32);

/// The low half of a word that packs two numbers.
#[inline]
#[allow(
    clippy::cast_possible_truncation,
    reason = "the truncation is what is asked for"
)]
pub(crate) fn low_half(w: u64) -> u32 {
    w as u32
}
