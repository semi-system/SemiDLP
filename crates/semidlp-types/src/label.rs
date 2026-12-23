//! Sensitivity labels and the rule for combining them.

use std::ops::BitOr;

/// How sensitive a piece of data is, from least to most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// May leave the organisation.
    #[default]
    Public,
    /// Ordinary internal data. Users see no prompts for it.
    Internal,
    /// Must not leave through an exit that has not been approved.
    Confidential,
    /// Blocked at every exit, with no user override.
    Secret,
}

/// The kinds of sensitive data found, as a set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Categories(u8);

impl Categories {
    /// No category.
    pub const NONE: Self = Self(0);
    /// Office documents.
    pub const OFFICE: Self = Self(1);
    /// Personal data.
    pub const PII: Self = Self(1 << 1);
    /// Financial data.
    pub const FINANCE: Self = Self(1 << 2);
    /// Source code.
    pub const SOURCE: Self = Self(1 << 3);
    /// Credentials: keys, tokens, passwords.
    pub const CREDENTIAL: Self = Self(1 << 4);

    /// Whether every category in `other` is also in `self`.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Categories {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// The label carried by a file, a process or clipboard content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Label {
    /// Highest level confirmed so far.
    pub level: Level,
    /// Kinds of data confirmed so far.
    pub categories: Categories,
    /// Some of the data has not been scanned, or could not be read.
    pub unverified: bool,
}

impl Label {
    /// The label of data nobody has looked at yet.
    pub const UNKNOWN: Self = Self {
        level: Level::Public,
        categories: Categories::NONE,
        unverified: true,
    };

    /// A label for data that has been fully scanned.
    #[must_use]
    pub const fn verified(level: Level, categories: Categories) -> Self {
        Self {
            level,
            categories,
            unverified: false,
        }
    }

    /// Combines two labels, as when a process that carries one reads a file
    /// that carries the other. The result is never weaker than either input.
    #[must_use]
    pub fn join(self, other: Self) -> Self {
        Self {
            level: self.level.max(other.level),
            categories: self.categories | other.categories,
            unverified: self.unverified || other.unverified,
        }
    }

    /// The level to enforce when data is about to leave the machine.
    /// Unverified data counts as at least [`Level::Confidential`].
    #[must_use]
    pub fn level_at_exit(self) -> Level {
        if self.unverified {
            self.level.max(Level::Confidential)
        } else {
            self.level
        }
    }
}

impl Default for Label {
    fn default() -> Self {
        Self::UNKNOWN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_labels() -> Vec<Label> {
        let levels = [
            Level::Public,
            Level::Internal,
            Level::Confidential,
            Level::Secret,
        ];
        let categories = [
            Categories::NONE,
            Categories::PII,
            Categories::SOURCE,
            Categories::PII | Categories::SOURCE,
        ];
        let mut labels = Vec::new();
        for level in levels {
            for categories in categories {
                for unverified in [false, true] {
                    labels.push(Label {
                        level,
                        categories,
                        unverified,
                    });
                }
            }
        }
        labels
    }

    #[test]
    fn join_never_weakens_either_input() {
        for a in all_labels() {
            for b in all_labels() {
                let joined = a.join(b);
                for input in [a, b] {
                    assert!(joined.level >= input.level);
                    assert!(joined.level_at_exit() >= input.level_at_exit());
                    assert!(joined.categories.contains(input.categories));
                    assert!(joined.unverified || !input.unverified);
                }
            }
        }
    }

    #[test]
    fn join_does_not_depend_on_read_order() {
        for a in all_labels() {
            assert_eq!(a.join(a), a);
            for b in all_labels() {
                assert_eq!(a.join(b), b.join(a));
                for c in all_labels() {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)));
                }
            }
        }
    }

    #[test]
    fn unscanned_data_is_treated_as_confidential_at_exit() {
        assert_eq!(Label::default().level_at_exit(), Level::Confidential);
    }

    #[test]
    fn unverified_does_not_lower_secret() {
        let secret = Label::verified(Level::Secret, Categories::FINANCE);
        assert_eq!(secret.join(Label::UNKNOWN).level_at_exit(), Level::Secret);
    }

    #[test]
    fn clean_verified_data_keeps_its_level_at_exit() {
        let clean = Label::verified(Level::Internal, Categories::OFFICE);
        assert_eq!(clean.level_at_exit(), Level::Internal);
    }
}
