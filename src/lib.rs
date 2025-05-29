pub mod shortener;
mod tabular;

use std::fmt::Display;

pub use tabular::{ColumnSizingConfigBuilder, RemovalPolicy, Row, resize_columns};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShortenResult {
    length: usize,
    score: Score,
}

impl ShortenResult {
    pub fn new(length: usize, score: Score) -> Self {
        Self { length, score }
    }

    pub fn longest<'a>(&'a self, other: &'a Self) -> &'a Self {
        if self.length > other.length {
            self
        } else {
            other
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.length
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub struct Score(f32);

impl Score {
    /// Score representing complete information loss (0.0)
    ///
    /// This constant represents text that has been shortened to the point
    /// where all meaningful information has been lost.
    pub const USELESS: Score = Score(0.0);

    /// Score representing minimal information retention (0.2)
    ///
    /// This constant represents text that has been shortened significantly,
    /// retaining only a minimal amount of the original information.
    pub const MINIMAL: Score = Score(0.2);

    /// Score representing basic information retention (0.4)
    ///
    /// This constant represents text that has been shortened but still retains
    /// enough information to convey the basic meaning or purpose.
    pub const BASIC: Score = Score(0.4);

    /// Score representing informative content (0.6)
    ///
    /// This constant represents text that has been shortened while still
    /// retaining most of the important information from the original.
    pub const INFORMATIVE: Score = Score(0.6);

    /// Score representing substantial information retention (0.8)
    ///
    /// This constant represents text that has been shortened only slightly,
    /// preserving almost all of the original information.
    pub const SUBSTANTIAL: Score = Score(0.8);

    /// Score representing perfect information retention (1.0)
    ///
    /// This constant represents text that hasn't been shortened at all,
    /// containing all of the original information.
    pub const PERFECT: Score = Score(1.0);

    /// Creates a new Score with a value between 0.0 and 1.0.
    /// Values outside this range will be clamped.
    /// NaN and infinite values are converted to USELESS and PERFECT respectively.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::Score;
    ///
    /// // Regular values are clamped between 0.0 and 1.0
    /// assert_eq!(Score::new(0.5), 0.5.into());
    /// assert_eq!(Score::new(1.5), Score::PERFECT);  // Clamped to 1.0
    /// assert_eq!(Score::new(-0.5), Score::USELESS); // Clamped to 0.0
    ///
    /// // Special values are handled appropriately
    /// assert_eq!(Score::new(f32::NAN), Score::USELESS);
    /// assert_eq!(Score::new(f32::INFINITY), Score::PERFECT);
    /// assert_eq!(Score::new(f32::NEG_INFINITY), Score::USELESS);
    /// ```
    pub fn new(value: f32) -> Self {
        // Handle special cases first for clarity
        if value.is_nan() {
            return Self::USELESS;
        }

        if value.is_infinite() {
            return if value.is_sign_positive() {
                Self::PERFECT
            } else {
                Self::USELESS
            };
        }

        Self(value.clamp(0.0, 1.0))
    }

    /// Returns true if this score is better than the other score.
    /// A score is considered better if its value is greater.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::Score;
    ///
    /// assert!(Score::SUBSTANTIAL.is_better_than(&Score::BASIC));
    /// assert!(Score::PERFECT.is_better_than(&Score::SUBSTANTIAL));
    /// assert!(!Score::MINIMAL.is_better_than(&Score::BASIC));
    /// assert!(!Score::BASIC.is_better_than(&Score::BASIC)); // Equal scores
    /// ```
    pub fn is_better_than(&self, other: &Self) -> bool {
        self.0 > other.0
    }
}

impl From<Score> for f32 {
    fn from(score: Score) -> Self {
        score.0
    }
}

impl From<f32> for Score {
    fn from(value: f32) -> Self {
        Score::new(value)
    }
}

/// Convert a Score to an f64
///
/// # Examples
///
/// ```
/// use corsett::Score;
///
/// let score = Score::PERFECT;
/// let value: f64 = score.into();
/// assert_eq!(value, 1.0);
/// ```
impl From<Score> for f64 {
    fn from(score: Score) -> Self {
        score.0 as f64
    }
}

/// Create a Score from an f64 value
///
/// # Examples
///
/// ```
/// use corsett::Score;
///
/// // Regular conversions
/// let score: Score = 0.75_f64.into();
/// assert_eq!(f32::from(score), 0.75);
///
/// // Handle special values
/// assert_eq!(Score::USELESS, f64::NAN.into());
/// assert_eq!(Score::PERFECT, f64::INFINITY.into());
/// assert_eq!(Score::USELESS, f64::NEG_INFINITY.into());
///
/// // Clamp values
/// assert_eq!(Score::PERFECT, 1.5_f64.into());
/// assert_eq!(Score::USELESS, (-0.5_f64).into());
/// ```
impl From<f64> for Score {
    fn from(value: f64) -> Self {
        Score::new(value as f32)
    }
}

impl Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Score implements Eq, guaranteeing reflexivity, symmetry, and transitivity.
///
/// # Examples
///
/// ```
/// use corsett::Score;
/// use std::collections::BTreeSet; // Using BTreeSet instead of HashSet
///
/// // Scores can be used in collections requiring Eq
/// let mut scores = BTreeSet::new();
/// scores.insert(Score::PERFECT);
/// scores.insert(Score::BASIC);
///
/// assert!(scores.contains(&Score::PERFECT));
/// ```
impl Eq for Score {}

/// Score implements PartialOrd, allowing scores to be compared.
///
/// # Examples
///
/// ```
/// use corsett::Score;
///
/// // Basic comparisons
/// assert!(Score::PERFECT > Score::BASIC);
/// assert!(Score::USELESS < Score::MINIMAL);
/// assert!(Score::BASIC <= Score::BASIC);
/// assert!(Score::SUBSTANTIAL >= Score::INFORMATIVE);
///
/// // Sorting works as expected
/// let mut scores = vec![Score::SUBSTANTIAL, Score::USELESS, Score::BASIC];
/// scores.sort_by(|a, b| a.partial_cmp(b).unwrap());
/// assert_eq!(scores, vec![Score::USELESS, Score::BASIC, Score::SUBSTANTIAL]);
/// ```
#[allow(clippy::non_canonical_partial_ord_impl)]
impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        // Since we've guaranteed no NaN values, this will never return None
        self.0.partial_cmp(&other.0)
    }
}

/// Score implements Ord, providing total ordering.
///
/// # Examples
///
/// ```
/// use corsett::Score;
/// use std::collections::BTreeSet;
/// use std::cmp::Ordering;
///
/// // Direct comparison with cmp
/// assert_eq!(Score::PERFECT.cmp(&Score::BASIC), Ordering::Greater);
/// assert_eq!(Score::MINIMAL.cmp(&Score::BASIC), Ordering::Less);
/// assert_eq!(Score::INFORMATIVE.cmp(&Score::INFORMATIVE), Ordering::Equal);
///
/// // Scores can be used in ordered collections
/// let mut scores = BTreeSet::new();
/// scores.insert(Score::USELESS);
/// scores.insert(Score::PERFECT);
/// scores.insert(Score::BASIC);
///
/// // Scores are ordered from lowest to highest
/// let scores_vec: Vec<Score> = scores.into_iter().collect();
/// assert_eq!(scores_vec, vec![Score::USELESS, Score::BASIC, Score::PERFECT]);
///
/// // Max and min work with regular methods too
/// let scores = vec![Score::MINIMAL, Score::BASIC, Score::SUBSTANTIAL];
/// assert_eq!(scores.iter().max(), Some(&Score::SUBSTANTIAL));
/// assert_eq!(scores.iter().min(), Some(&Score::MINIMAL));
/// ```
impl Ord for Score {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Since we've guaranteed no NaN values through our constructor,
        // we can safely unwrap the Option from partial_cmp
        self.partial_cmp(other).unwrap()
    }
}
/// Represents discrete levels of a Score for easier categorization.
///
/// This enum provides a way to work with Score values in a more
/// categorical way, with distinct named levels that correspond to
/// specific ranges of Score values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScoreLevel {
    /// Represents a Score of 0.0 (USELESS)
    Useless,
    /// Represents a Score of 0.2 (MINIMAL)
    Minimal,
    /// Represents a Score of 0.4 (BASIC)
    Basic,
    /// Represents a Score of 0.6 (INFORMATIVE)
    Informative,
    /// Represents a Score of 0.8 (SUBSTANTIAL)
    Substantial,
    /// Represents a Score of 1.0 (PERFECT)
    Perfect,
}

impl From<Score> for ScoreLevel {
    /// Converts a Score to its closest ScoreLevel.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::{Score, ScoreLevel};
    ///
    /// // Direct conversions from Score constants
    /// assert_eq!(ScoreLevel::Useless, ScoreLevel::from(Score::USELESS));
    /// assert_eq!(ScoreLevel::Minimal, ScoreLevel::from(Score::MINIMAL));
    /// assert_eq!(ScoreLevel::Basic, ScoreLevel::from(Score::BASIC));
    /// assert_eq!(ScoreLevel::Informative, ScoreLevel::from(Score::INFORMATIVE));
    /// assert_eq!(ScoreLevel::Substantial, ScoreLevel::from(Score::SUBSTANTIAL));
    /// assert_eq!(ScoreLevel::Perfect, ScoreLevel::from(Score::PERFECT));
    ///
    /// // Using the Into trait
    /// let level: ScoreLevel = Score::BASIC.into();
    /// assert_eq!(ScoreLevel::Basic, level);
    ///
    /// // Values between defined levels map to the closest level
    /// assert_eq!(ScoreLevel::Useless, Score::new(0.09).into());
    /// assert_eq!(ScoreLevel::Minimal, Score::new(0.29).into());
    /// assert_eq!(ScoreLevel::Basic, Score::new(0.59).into());
    /// assert_eq!(ScoreLevel::Informative, Score::new(0.79).into());
    /// assert_eq!(ScoreLevel::Substantial, Score::new(0.99).into());
    /// assert_eq!(ScoreLevel::Perfect, Score::new(1.0).into());
    /// ```
    fn from(score: Score) -> Self {
        let score_value: f32 = score.into();
        // Find the appropriate level based on the score value
        if score_value < 0.1 {
            Self::Useless
        } else if score_value < 0.4 {
            Self::Minimal
        } else if score_value < 0.6 {
            Self::Basic
        } else if score_value < 0.8 {
            Self::Informative
        } else if score_value < 1.0 {
            Self::Substantial
        } else {
            Self::Perfect
        }
    }
}

impl From<ScoreLevel> for Score {
    /// Converts a ScoreLevel to its corresponding Score.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::{Score, ScoreLevel};
    ///
    /// // Direct conversions to Score constants
    /// assert_eq!(Score::from(ScoreLevel::Useless), Score::USELESS);
    /// assert_eq!(Score::from(ScoreLevel::Minimal), Score::MINIMAL);
    /// assert_eq!(Score::from(ScoreLevel::Basic), Score::BASIC);
    /// assert_eq!(Score::from(ScoreLevel::Informative), Score::INFORMATIVE);
    /// assert_eq!(Score::from(ScoreLevel::Substantial), Score::SUBSTANTIAL);
    /// assert_eq!(Score::from(ScoreLevel::Perfect), Score::PERFECT);
    ///
    /// // Using the Into trait
    /// let score: Score = ScoreLevel::Informative.into();
    /// assert_eq!(score, Score::INFORMATIVE);
    /// ```
    fn from(level: ScoreLevel) -> Self {
        match level {
            ScoreLevel::Useless => Self::USELESS,
            ScoreLevel::Minimal => Self::MINIMAL,
            ScoreLevel::Basic => Self::BASIC,
            ScoreLevel::Informative => Self::INFORMATIVE,
            ScoreLevel::Substantial => Self::SUBSTANTIAL,
            ScoreLevel::Perfect => Self::PERFECT,
        }
    }
}

pub trait ShortenAlgorithm {
    fn shorten_more_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult>;
    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String;
}

pub trait Shorten: AsRef<str> {
    type A: ShortenAlgorithm;
    fn shorten_more_than(&self, score: Score) -> Option<ShortenResult> {
        Self::A::shorten_more_than(&self, score)
    }
    fn unshortened(&self) -> ShortenResult {
        ShortenResult::new(self.as_ref().chars().count(), Score::PERFECT)
    }
    fn do_shorten(&self, to_length: usize) -> String {
        Self::A::do_shorten(&self, to_length)
    }
}

pub trait ShortenAny {
    fn shorten_more_than(&self, score: Score) -> Option<ShortenResult>;
    fn unshortened(&self) -> ShortenResult;
    fn do_shorten(&self, to_length: usize) -> String;
}

impl<T> ShortenAny for T
where
    T: Shorten,
{
    fn shorten_more_than(&self, score: Score) -> Option<ShortenResult> {
        Shorten::shorten_more_than(self, score)
    }

    fn unshortened(&self) -> ShortenResult {
        Shorten::unshortened(self)
    }

    fn do_shorten(&self, to_length: usize) -> String {
        Shorten::do_shorten(self, to_length)
    }
}
