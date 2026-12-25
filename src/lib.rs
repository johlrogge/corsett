//! Shortens text and fits rows into terminal columns.
//!
//! [`ColumnSizingConfigBuilder::build`] returns a [`ColumnSizingConfig`],
//! which callers can name from the crate root:
//!
//! ```
//! use corsett::{ColumnSizingConfig, ColumnSizingConfigBuilder, RemovalPolicy};
//!
//! let config: ColumnSizingConfig<1> = ColumnSizingConfigBuilder::new()
//!     .terminal_width(40)
//!     .gap_size(2)
//!     .removal_policies([RemovalPolicy::Never])
//!     .build();
//! # let _ = config;
//! ```

pub mod shortener;
mod tabular;

/// Runs the README's examples as doctests, so they keep compiling.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
pub struct ReadmeDoctests;

use std::fmt::Display;

pub use shortener::{PathColumn, PathShortener};
pub use tabular::{
    ColumnSizingConfig, ColumnSizingConfigBuilder, RemovalPolicy, Row, resize_columns,
};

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

    /// Returns the quality score of this shortening result.
    ///
    /// The score represents how much of the original information is retained
    /// in the shortened text, where 1.0 is perfect (no information loss) and
    /// 0.0 is useless (all information lost).
    ///
    /// # Examples
    ///
    /// ```rust
    /// use corsett::{ShortenResult, Score};
    ///
    /// let result = ShortenResult::new(10, Score::SUBSTANTIAL);
    /// assert_eq!(result.score(), Score::SUBSTANTIAL);
    /// ```
    #[must_use]
    pub fn score(&self) -> Score {
        self.score
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub struct Score(u16);

impl Score {
    // Internal scaling constant: 10000 = 100.00%
    const SCALE: u16 = 10000;

    /// Score representing complete information loss (0.0)
    ///
    /// This constant represents text that has been shortened to the point
    /// where all meaningful information has been lost.
    pub const USELESS: Score = Score(0);

    /// Score representing minimal information retention (0.2)
    ///
    /// This constant represents text that has been shortened significantly,
    /// retaining only a minimal amount of the original information.
    pub const MINIMAL: Score = Score(2000); // 20%

    /// Score representing basic information retention (0.4)
    ///
    /// This constant represents text that has been shortened but still retains
    /// enough information to convey the basic meaning or purpose.
    pub const BASIC: Score = Score(4000); // 40%

    /// Score representing informative content (0.6)
    ///
    /// This constant represents text that has been shortened while still
    /// retaining most of the important information from the original.
    pub const INFORMATIVE: Score = Score(6000); // 60%

    /// Score representing substantial information retention (0.8)
    ///
    /// This constant represents text that has been shortened only slightly,
    /// preserving almost all of the original information.
    pub const SUBSTANTIAL: Score = Score(8000); // 80%

    /// Score representing perfect information retention (1.0)
    ///
    /// This constant represents text that hasn't been shortened at all,
    /// containing all of the original information.
    pub const PERFECT: Score = Score(Self::SCALE); // 100%

    /// Creates a Score from a floating point value between 0.0 and 1.0.
    /// Values outside this range are clamped.
    /// NaN becomes USELESS; positive and negative infinity become PERFECT and USELESS.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::Score;
    ///
    /// // Regular values are clamped between 0.0 and 1.0
    /// assert_eq!(Score::from_f32(0.5), Score::from_basis_points(5000));
    /// assert_eq!(Score::from_f32(1.5), Score::PERFECT);  // Clamped to 1.0
    /// assert_eq!(Score::from_f32(-0.5), Score::USELESS); // Clamped to 0.0
    ///
    /// // Special values are handled appropriately
    /// assert_eq!(Score::from_f32(f32::NAN), Score::USELESS);
    /// assert_eq!(Score::from_f32(f32::INFINITY), Score::PERFECT);
    /// assert_eq!(Score::from_f32(f32::NEG_INFINITY), Score::USELESS);
    ///
    /// // From<f32> does the same
    /// assert_eq!(Score::from(0.5_f32), Score::from_f32(0.5));
    /// ```
    pub fn from_f32(value: f32) -> Self {
        // Handle special cases first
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

        // Clamp to 0.0-1.0 range and scale to u16
        let clamped = value.clamp(0.0, 1.0);
        let scaled = (clamped * Self::SCALE as f32).round() as u16;
        Self(scaled.min(Self::SCALE))
    }

    /// Creates a Score from the fraction `part / whole`, rounded down to a
    /// whole basis point.
    ///
    /// Rounding down keeps a score derived from a shorter length strictly
    /// below the score of a longer one, however long the text. Fractions
    /// above 1 are clamped to PERFECT; a `whole` of 0 gives USELESS.
    ///
    /// # Examples
    ///
    /// ```
    /// use corsett::Score;
    ///
    /// assert_eq!(Score::from_fraction_floor(1, 2), Score::from_basis_points(5000));
    /// // 14999 / 30000 is 4999.67 basis points; it rounds down, not up to 5000
    /// assert_eq!(Score::from_fraction_floor(14_999, 30_000), Score::from_basis_points(4999));
    /// assert_eq!(Score::from_fraction_floor(3, 2), Score::PERFECT);
    /// assert_eq!(Score::from_fraction_floor(1, 0), Score::USELESS);
    /// ```
    pub fn from_fraction_floor(part: usize, whole: usize) -> Self {
        let basis_points = (part as u128 * Self::SCALE as u128)
            .checked_div(whole as u128)
            .unwrap_or(0)
            .min(Self::SCALE as u128);
        Self(basis_points as u16)
    }

    /// Creates a Score from a u16 value in basis points (0-10000)
    pub const fn from_basis_points(value: u16) -> Self {
        if value > Self::SCALE {
            Self(Self::SCALE)
        } else {
            Self(value)
        }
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

    /// Get the raw u16 value (basis points)
    pub const fn as_basis_points(&self) -> u16 {
        self.0
    }
}

impl From<Score> for f32 {
    fn from(score: Score) -> Self {
        score.0 as f32 / Score::SCALE as f32
    }
}

impl From<f32> for Score {
    fn from(value: f32) -> Self {
        Score::from_f32(value)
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
        score.0 as f64 / Score::SCALE as f64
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
        Score::from_f32(value as f32)
    }
}

impl Display for Score {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let value: f32 = (*self).into();
        value.fmt(f)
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
impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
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
        self.0.cmp(&other.0)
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
    /// assert_eq!(ScoreLevel::Useless, Score::from_f32(0.09).into());
    /// assert_eq!(ScoreLevel::Minimal, Score::from_f32(0.29).into());
    /// assert_eq!(ScoreLevel::Basic, Score::from_f32(0.59).into());
    /// assert_eq!(ScoreLevel::Informative, Score::from_f32(0.79).into());
    /// assert_eq!(ScoreLevel::Substantial, Score::from_f32(0.99).into());
    /// assert_eq!(ScoreLevel::Perfect, Score::from_f32(1.0).into());
    /// ```
    fn from(score: Score) -> Self {
        // Convert to percentage for easier comparison
        let percentage = ((score.0 as u32 * 100) / Score::SCALE as u32) as u16;
        match percentage {
            0..=9 => Self::Useless,       // 0-9%
            10..=39 => Self::Minimal,     // 10-39%
            40..=59 => Self::Basic,       // 40-59%
            60..=79 => Self::Informative, // 60-79%
            80..=99 => Self::Substantial, // 80-99%
            100.. => Self::Perfect,       // 100%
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

/// A trait for types that can be shortened using a specific algorithm.
///
/// This trait provides a clean way to associate a shortening algorithm with a type.
/// The algorithm determines how the text is shortened and how the quality of the
/// shortened text is scored.
///
/// # Examples
///
/// ```rust
/// use corsett::{Shorten, Score, shortener::FreeText};
///
/// // Create a newtype to implement Shorten on
/// struct MyText(String);
///
/// impl AsRef<str> for MyText {
///     fn as_ref(&self) -> &str {
///         &self.0
///     }
/// }
///
/// // Now you can implement Shorten for your own type
/// impl Shorten for MyText {
///     type Algorithm = FreeText;
/// }
///
/// let text = MyText("Hello, world!".to_string());
/// let result = text.next_shorten_worse_than(Score::BASIC);
/// assert!(result.is_some());
///
/// let shortened = text.do_shorten(5);
/// assert_eq!(shortened, "Hello");
/// ```
pub trait Shorten: AsRef<str> + Sized {
    /// The algorithm used to shorten this type of text.
    type Algorithm: ShortenAlgorithm;

    /// Returns the best shortening that scores strictly below `score`, or
    /// `None` if none does.
    ///
    /// It keeps the contract of [`ShortenAlgorithm::next_shorten_worse_than`]:
    /// a higher `score` never gives a lower-scoring result.
    ///
    /// # Arguments
    ///
    /// * `score` - The threshold; a returned result scores strictly below it
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use corsett::{Shorten, Score, shortener::FreeText};
    /// # struct MyText(String);
    /// # impl AsRef<str> for MyText {
    /// #     fn as_ref(&self) -> &str { &self.0 }
    /// # }
    /// # impl Shorten for MyText { type Algorithm = FreeText; }
    /// let text = MyText("This is a long sentence".to_string());
    ///
    /// let result = text.next_shorten_worse_than(Score::BASIC);
    /// assert!(result.is_some());
    ///
    /// let result = result.unwrap();
    /// assert!(result.len() < 23); // Shorter than original
    /// assert!(result.score() < Score::BASIC); // Worse than threshold
    /// ```
    fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
        Self::Algorithm::next_shorten_worse_than(self, score)
    }

    /// Returns the result representing the unshortened (original) text.
    ///
    /// This always returns a `ShortenResult` with the full character count and perfect score.
    fn unshortened(&self) -> ShortenResult {
        ShortenResult::new(self.as_ref().chars().count(), Score::PERFECT)
    }

    /// Shortens the text to the specified length.
    ///
    /// # Arguments
    ///
    /// * `to_length` - The target length in Unicode characters (not bytes)
    ///
    /// # Examples
    ///
    /// ```rust
    /// # use corsett::{Shorten, shortener::FreeText};
    /// # struct MyText(String);
    /// # impl AsRef<str> for MyText {
    /// #     fn as_ref(&self) -> &str { &self.0 }
    /// # }
    /// # impl Shorten for MyText { type Algorithm = FreeText; }
    /// let text = MyText("Hello, world!".to_string());
    /// let shortened = text.do_shorten(5);
    /// assert_eq!(shortened, "Hello");
    /// ```
    fn do_shorten(&self, to_length: usize) -> String {
        Self::Algorithm::do_shorten(self, to_length)
    }
}

/// A trait object-safe version of text shortening functionality.
///
/// This trait provides the same functionality as [`Shorten`] but without generic
/// parameters, making it suitable for use in trait objects (`&dyn ShortenAny`).
/// This enables collections of different text types with different shortening
/// algorithms to be handled uniformly.
///
/// Most types should not implement this trait directly. Instead, implement
/// [`Shorten`] and this trait will be automatically implemented via a blanket
/// implementation.
///
/// # Examples
///
/// ```rust
/// use corsett::{ShortenAny, Score, Shorten, shortener::FreeText};
///
/// // Create newtypes to implement Shorten on
/// struct MyText(String);
/// struct MyOtherText(String);
///
/// impl AsRef<str> for MyText {
///     fn as_ref(&self) -> &str { &self.0 }
/// }
///
/// impl AsRef<str> for MyOtherText {
///     fn as_ref(&self) -> &str { &self.0 }
/// }
///
/// // Implement Shorten for your types
/// impl Shorten for MyText {
///     type Algorithm = FreeText;
/// }
///
/// impl Shorten for MyOtherText {
///     type Algorithm = FreeText; // Could be a different algorithm
/// }
///
/// let my_text = MyText("First text".to_string());
/// let my_other_text = MyOtherText("Second text".to_string());
///
/// // Now different types with different algorithms can be in the same collection
/// let texts: Vec<&dyn ShortenAny> = vec![
///     &my_text,
///     &my_other_text,
/// ];
///
/// for text in texts {
///     let result = text.next_shorten_worse_than(Score::BASIC);
///     assert!(result.is_some());
///     
///     let shortened = text.do_shorten(5);
///     assert_eq!(shortened.len(), 5);
/// }
/// ```
pub trait ShortenAny {
    /// Returns the best shortening that scores strictly below `score`, or
    /// `None`.
    ///
    /// It keeps the contract of [`ShortenAlgorithm::next_shorten_worse_than`].
    fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult>;

    /// Returns the result representing the unshortened (original) text.
    fn unshortened(&self) -> ShortenResult;

    /// Shortens the text to the specified length.
    fn do_shorten(&self, to_length: usize) -> String;
}

/// Defines how a particular algorithm shortens text.
///
/// This trait encapsulates the logic for how text should be shortened and how
/// the quality of shortened text should be scored. Different algorithms can
/// implement different strategies (e.g., truncation, intelligent word breaking,
/// summarization).
///
/// # Examples
///
/// ```rust
/// use corsett::{ShortenAlgorithm, ShortenResult, Score};
///
/// struct SimpleAlgorithm;
///
/// impl ShortenAlgorithm for SimpleAlgorithm {
///     fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
///         let len = text.as_ref().chars().count();
///         // The length the threshold allows, rounded up; in u128, so no
///         // length overflows, and at most `len`, so it fits a usize
///         let allowed = (len as u128 * u128::from(score.as_basis_points()))
///             .div_ceil(u128::from(Score::PERFECT.as_basis_points()))
///             as usize;
///         // One character fewer, scored rounding down, is the longest
///         // length strictly below `score`
///         let target_len = allowed.checked_sub(1)?;
///         Some(ShortenResult::new(
///             target_len,
///             Score::from_fraction_floor(target_len, len),
///         ))
///     }
///
///     fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
///         text.as_ref().chars().take(to_length).collect()
///     }
/// }
///
/// let long_text = "x".repeat(30_000);
/// let result = SimpleAlgorithm::next_shorten_worse_than(&long_text, Score::BASIC).unwrap();
/// assert!(result.score() < Score::BASIC);
/// assert!(result.len() < 30_000);
/// ```
pub trait ShortenAlgorithm {
    /// Returns the best shortening of `text` that scores strictly below
    /// `score`: the longest result this algorithm offers below `score`, or
    /// `None` if it offers none.
    ///
    /// # Contract
    ///
    /// Callers, such as a search over score levels, rely on this:
    ///
    /// * Every score from 0 to 10000 basis points is valid input.
    /// * A returned result scores strictly below `score`, so at
    ///   [`Score::USELESS`] the answer is `None`.
    /// * Monotone: a higher `score` never gives a lower-scoring result,
    ///   where `None` counts lowest.
    /// * For one `text`, across all scores, a longer result never scores
    ///   lower than a shorter one.
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult>;
    /// Performs the actual shortening to a specific length.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to shorten
    /// * `to_length` - The target length in Unicode characters
    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String;
}

impl<T> ShortenAny for T
where
    T: Shorten,
{
    fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
        Shorten::next_shorten_worse_than(self, score)
    }

    fn unshortened(&self) -> ShortenResult {
        Shorten::unshortened(self)
    }

    fn do_shorten(&self, to_length: usize) -> String {
        Shorten::do_shorten(self, to_length)
    }
}
