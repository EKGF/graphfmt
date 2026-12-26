//! [`ExitCode`] — what the process tells its caller.

/// The exit code of the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ExitCode {
    /// Everything was formatted, or nothing had to change.
    Success     = 0,
    /// `--check` found files that would change or that have namespaces that
    /// are almost equal, and nothing failed. For `graphfmt lsp`: the editor
    /// left without `shutdown`.
    WouldChange = 1,
    /// The command line is not valid.
    Usage       = 2,
    /// The input is not valid.
    Parse       = 3,
    /// The graph cannot be written in the requested form.
    Form        = 4,
    /// Reading or writing failed.
    Io          = 5,
    /// A bound on memory or work was reached.
    Budget      = 6,
}

impl ExitCode {
    /// The code for several files, given the codes so far and the next one:
    /// the first failure, and [`Self::WouldChange`] only if nothing failed.
    pub(crate) const fn then(self, next: Self) -> Self {
        match (self, next) {
            (Self::WouldChange, Self::Success) => self,
            (Self::Success | Self::WouldChange, _) => next,
            _ => self,
        }
    }
}

impl From<ExitCode> for std::process::ExitCode {
    fn from(code: ExitCode) -> Self { Self::from(code as u8) }
}

#[cfg(test)]
mod tests {
    use super::ExitCode;

    #[test]
    fn the_first_failure_counts_and_a_change_only_without_one() {
        use ExitCode::{Budget, Parse, Success, WouldChange};
        for (codes, expected) in [
            (vec![], Success),
            (vec![Success, WouldChange, Success], WouldChange),
            (vec![WouldChange, Budget, Parse], Budget),
            (vec![Parse, WouldChange, Budget], Parse),
        ] {
            let code = codes.iter().fold(Success, |code, it| code.then(*it));
            assert_eq!(code, expected, "{codes:?}");
        }
    }
}
