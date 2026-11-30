use crate::Failed;
use crate::narrow::Narrow;

macro_rules! ids {
    ($($name:ident)*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[repr(transparent)]
        pub(crate) struct $name(u32);

        #[allow(dead_code, reason = "every id has the same methods, and not every id calls each")]
        impl $name {
            pub(crate) const NONE: $name = $name(u32::MAX);

            pub(crate) fn new(n: usize) -> Result<$name, Failed> {
                match u32::try_from(n) {
                    Ok(i) if i < u32::MAX => Ok($name(i)),
                    Ok(_) | Err(_) => Err(Failed("a count past what a u32 id numbers")),
                }
            }

            /// The id of an index that a `new` has already numbered.
            #[inline]
            pub(crate) fn at(i: usize) -> $name {
                $name(i.narrow())
            }

            #[inline]
            pub(crate) fn index(self) -> usize {
                self.0 as usize
            }

            #[inline]
            pub(crate) fn raw(self) -> u32 {
                self.0
            }

            #[inline]
            pub(crate) fn from_raw(raw: u32) -> $name {
                $name(raw)
            }
        }
    )*};
}

ids!(MonoId ElementId RowId);
