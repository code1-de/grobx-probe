//! The clock cycles the processor spends on the program, without the kernel's: Linux counts those for an unprivileged
//! process up to a `perf_event_paranoid` of 2. On another system there is no count.

use std::io;

#[cfg(target_os = "linux")]
use perf_event::events::Hardware;
#[cfg(target_os = "linux")]
use perf_event::{Builder, Counter};

use crate::cpu::field_value;

#[cfg(not(target_os = "linux"))]
type Counter = std::convert::Infallible;

/// A counter that runs, or why there is none.
pub(crate) struct Cycles(io::Result<Counter>);

impl Cycles {
    #[cfg(target_os = "linux")]
    pub(crate) fn start() -> Cycles {
        let counter = Builder::new(Hardware::CPU_CYCLES).build();
        Cycles(counter.and_then(|mut c| c.enable().map(|()| c)))
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn start() -> Cycles {
        Cycles(Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the probe counts cycles on Linux alone",
        )))
    }

    /// `cycles=<count / 10^9>e9`, or `cycles=none` and a line `cycles-error=` with why there is no count.
    pub(crate) fn lines(self) -> String {
        match self.count() {
            Ok(cycles) => format!("cycles={}", billions(cycles)),
            Err(e) => format!("cycles=none\ncycles-error={}", field_value(&e.to_string())),
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn count(self) -> io::Result<u64> {
        self.0.map(|never| match never {})
    }

    #[cfg(target_os = "linux")]
    fn count(self) -> io::Result<u64> {
        let mut counter = self.0?;
        counter.disable()?;
        let read = counter.read_count_and_time()?;
        // A hybrid processor's counter stands still on the cores of the other kind, and the kernel shares the hardware
        // out where it is short: either way the count is of a part of the run alone.
        if read.time_running == 0 || read.time_running < read.time_enabled {
            return Err(io::Error::other("the counter did not run all the time"));
        }
        Ok(read.count)
    }
}

/// `cycles` in units of 10^9, rounded to three decimals.
fn billions(cycles: u64) -> String {
    const MILLION: u64 = 1_000_000;
    let millions = cycles.saturating_add(MILLION / 2) / MILLION;
    format!("{}.{:03}e9", millions / 1000, millions % 1000)
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{Cycles, billions};

    #[test]
    fn the_billions() {
        let cases = [
            (0, "0.000e9"),
            (499_999, "0.000e9"),
            (500_000, "0.001e9"),
            (999_500_000, "1.000e9"),
            (21_753_714_176, "21.754e9"),
            (u64::MAX, "18446744073.709e9"),
        ];
        let failures: Vec<_> = cases
            .iter()
            .filter(|(cycles, want)| billions(*cycles) != *want)
            .collect();
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn the_lines() {
        let none = Cycles(Err(io::Error::other("no counter here")));
        assert_eq!(none.lines(), "cycles=none\ncycles-error=no_counter_here");
        // Whether this system gives the count is its own affair; the lines say one of the two.
        let lines = Cycles::start().lines();
        let said = lines.strip_prefix("cycles=").unwrap_or_default();
        assert!(
            said.starts_with("none\ncycles-error=") || said.parse::<f64>().is_ok_and(|n| n >= 0.0),
            "{lines}"
        );
    }
}
