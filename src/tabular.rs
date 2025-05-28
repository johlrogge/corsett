use std::fmt::Display;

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
/// When a column can be removed from display
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemovalPolicy {
    /// Column can never be removed
    Never,
    /// Column can be removed if its score falls below threshold
    BelowScore(Score),
}

pub trait Shorten {
    fn shorten_more_than(&self, score: Score) -> Option<ShortenResult>;
    fn unshortened(&self) -> ShortenResult;
    fn do_shorten(&self, to_length: usize) -> String;
}

pub trait Row<const L: usize> {
    fn get_cell(&self, index: usize) -> &dyn Shorten;
}

/// Configuration for the column sizing algorithm
#[derive(Clone)]
pub struct ColumnSizingConfig<const N: usize> {
    /// column removal policies
    column_removal_policies: [RemovalPolicy; N],
    /// Terminal width in characters
    terminal_width: usize,
    /// Gap size between columns
    gap_size: usize,
    /// Maximum recursion depth for optimization
    max_depth: usize,
}

pub struct ColumnSizingConfigBuilder<const N: usize>(ColumnSizingConfig<N>);
impl<const N: usize> ColumnSizingConfigBuilder<N> {
    pub fn new() -> Self {
        Self(ColumnSizingConfig {
            column_removal_policies: [RemovalPolicy::Never; N],
            terminal_width: 80,
            gap_size: 1,
            max_depth: 10,
        })
    }

    pub fn removal_policies(mut self, column_removal_policies: [RemovalPolicy; N]) -> Self {
        self.0.column_removal_policies = column_removal_policies;
        self
    }

    pub fn terminal_width(mut self, terminal_width: usize) -> Self {
        self.0.terminal_width = terminal_width;
        self
    }

    pub fn gap_size(mut self, gap_size: usize) -> Self {
        self.0.gap_size = gap_size;
        self
    }

    pub fn max_depth(mut self, max_depth: usize) -> Self {
        self.0.max_depth = max_depth;
        self
    }

    pub fn build(self) -> ColumnSizingConfig<N> {
        self.0
    }
}

impl<const N: usize> Default for ColumnSizingConfigBuilder<N> {
    fn default() -> Self {
        Self::new()
    }
}

type Column<'a> = Vec<(ShortenResult, &'a dyn Shorten)>;
type Columns<'a> = Vec<Column<'a>>;

fn shorten_columns<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    remaining: usize,
    columns: &[Column<'a>],
) -> Columns<'a> {
    if remaining == 0 {
        return columns.to_vec();
    }
    let mut highest_results = [ShortenResult {
        length: 0,
        score: Score::USELESS,
    }; N];
    for c_index in 0..N {
        highest_results[c_index] = columns[c_index]
            .iter()
            .map(|c| c.0)
            .max_by_key(|ShortenResult { length, score: _ }| *length)
            .unwrap_or_else(|| highest_results[c_index])
    }

    let longest_width = highest_results.iter().map(|c| c.length).sum::<usize>();
    if longest_width <= config.terminal_width {
        let mut result = vec![];
        for column in columns {
            result.push(column.to_vec())
        }
        result
    } else {
        let total_gap_size = config.gap_size * (N - 1);
        println!(
            "longest width {longest_width} + total_gap_size {total_gap_size}, {:?}",
            highest_results
        );
        let highest_score = highest_results
            .iter()
            .map(|c| c.score)
            .max()
            .unwrap_or(Score::USELESS);
        println!("Highest score: {highest_score}");
        let beam = create_beam(N.min(3), &highest_results);
        find_best_solution_for_beam(&highest_results, beam, columns, remaining, config)
    }
}

fn find_best_solution_for_beam<'a, const N: usize>(
    highest_results: &[ShortenResult; N],
    beam: Vec<usize>,
    columns: &[Column<'a>],
    remaining: usize,
    config: &ColumnSizingConfig<N>,
) -> Columns<'a> {
    let mut best_highest_results = *highest_results;
    let mut best_solution = columns.to_vec();
    for column_index in beam {
        let highest_result = highest_results[column_index];
        let mut columns = columns.to_vec();
        let best_highest_result = best_highest_results[column_index];
        columns[column_index].iter_mut().for_each(|cell| {
            if cell.0.length >= highest_result.length {
                if let Some(rs) = cell.1.shorten_more_than(cell.0.score) {
                    cell.0.length = rs.length;
                    cell.0.score = rs.score;
                }
            }
        });
        let highest_result = columns[column_index]
            .iter()
            .max_by_key(|(ShortenResult { length, score: _ }, _)| length)
            .unwrap();
        if highest_result.0.length < best_highest_result.length {
            best_highest_results[column_index] = highest_result.0;
            best_solution = columns;
        }
    }
    if best_highest_results == *highest_results {
        // no better solution was found
        return best_solution;
    }
    shorten_columns(config, remaining - 1, &best_solution)
}

/// crate a beam of beam_width indexes to explore
fn create_beam(beam_width: usize, highest_results: &[ShortenResult]) -> Vec<usize> {
    let seed: Vec<usize> = (0..beam_width).collect();
    highest_results
        .iter()
        .enumerate()
        .fold(seed, |acc, (index, r)| {
            let mut res = acc.clone();
            for i in 0..beam_width {
                let result_on_position = highest_results[acc[i]];
                if r.score > result_on_position.score
                    || (r.score == result_on_position.score && r.length > result_on_position.length)
                {
                    res.copy_within(i..beam_width - 1, i + 1);
                    res[i] = index;
                    return res;
                }
            }
            res
        })
}

pub fn resize_columns<const N: usize>(
    config: ColumnSizingConfig<N>,
    rows: &[impl Row<N>],
) -> Vec<[String; N]> {
    let columns = create_full_size_columns(rows);
    let shortened_columns: Columns = shorten_columns(&config, config.max_depth, &columns);
    let mut result = vec![];
    for row_index in 0..rows.len() {
        let mut row = vec![];

        for column_index in 0..N {
            let column: &Vec<(ShortenResult, &dyn Shorten)> =
                shortened_columns.get(column_index).unwrap();
            let (ShortenResult { length, score: _ }, shortener) = column.get(row_index).unwrap();
            row.push(shortener.do_shorten(*length));
        }

        result.push(row.try_into().unwrap())
    }

    result
}

fn create_full_size_columns<const N: usize>(rows: &[impl Row<N>]) -> Columns {
    let mut columns: Columns = vec![];

    for column in 0..N {
        let mut unshortened_column: Vec<(ShortenResult, &dyn Shorten)> = Vec::with_capacity(N);
        for row in rows {
            let cell = row.get_cell(column).unshortened();
            unshortened_column.push((cell, row.get_cell(column)));
        }
        columns.push(unshortened_column)
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;
    mod create_beam {
        use super::*;

        #[test]
        fn beam_from_equal_scores_returns_beam_width_in_order() {
            let beam = create_beam(
                3,
                &[
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                ],
            );
            assert_eq!(vec![0, 1, 2], beam);
        }

        #[test]
        fn tries_highest_score_first() {
            let beam = create_beam(
                3,
                &[
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                ],
            );
            assert_eq!(vec![4, 5, 0], beam);
        }

        #[test]
        fn tries_highest_score_first_works_from_middle() {
            let beam = create_beam(
                3,
                &[
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                ],
            );
            assert_eq!(vec![2, 3, 0], beam);
        }

        #[test]
        fn uses_length_as_tie_breaker() {
            let beam = create_beam(
                3,
                &[
                    ShortenResult::new(7, Score::SUBSTANTIAL),
                    ShortenResult::new(7, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(9, Score::PERFECT),
                    ShortenResult::new(10, Score::SUBSTANTIAL),
                    ShortenResult::new(10, Score::SUBSTANTIAL),
                ],
            );
            assert_eq!(vec![3, 2, 4], beam);
        }
    }

    mod single_str_column {
        use super::*;

        impl Shorten for String {
            fn unshortened(&self) -> ShortenResult {
                ShortenResult {
                    length: self.chars().count(), // Fixed: use chars().count() instead of len()
                    score: Score::PERFECT,
                }
            }

            fn shorten_more_than(&self, score: Score) -> Option<ShortenResult> {
                let char_count = self.chars().count(); // Fixed: use chars().count() instead of len()
                let new_len = (score.0 * (char_count as f32)).trunc() as usize - 1;
                if new_len > 0 && new_len < char_count {
                    Some(ShortenResult {
                        length: new_len,
                        score: ((new_len as f32) / (char_count as f32)).into(),
                    })
                } else {
                    None
                }
            }

            fn do_shorten(&self, new_len: usize) -> String {
                self.chars().take(new_len).collect() // Fixed: use chars().take() instead of truncate()
            }
        }

        struct DoubleValueText(String);

        impl Shorten for DoubleValueText {
            fn unshortened(&self) -> ShortenResult {
                ShortenResult {
                    length: self.0.chars().count(), // Fixed: use chars().count() instead of len()
                    score: Score::PERFECT,
                }
            }

            fn shorten_more_than(&self, score: Score) -> Option<ShortenResult> {
                let char_count = self.0.chars().count(); // Fixed: use chars().count() instead of len()
                let new_len = (score.0 * (char_count as f32)).trunc() as usize - 1;
                if new_len > 0 && new_len < char_count {
                    Some(ShortenResult {
                        length: new_len,
                        score: (((new_len * 2) as f32) / (char_count as f32)).into(),
                    })
                } else {
                    None
                }
            }

            fn do_shorten(&self, new_len: usize) -> String {
                self.0.chars().take(new_len).collect() // Fixed: use chars().take() instead of truncate()
            }
        }

        impl<const N: usize> Row<N> for [String; N] {
            fn get_cell(&self, index: usize) -> &dyn Shorten {
                &self[index]
            }
        }

        mod one_column {
            use super::*;
            #[test]
            fn does_not_shorten_or_remove_column_that_just_fits() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([RemovalPolicy::BelowScore(Score::BASIC)])
                        .terminal_width("hello world".len())
                        .build(),
                    &[["hello world".to_owned()]],
                );

                assert_eq!(vec![["hello world".to_owned()]], resized);
            }

            #[test]
            fn shortens_into_half_size() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([RemovalPolicy::BelowScore(Score::BASIC)])
                        .terminal_width(6)
                        .build(),
                    &[["hello world".to_owned()]],
                );
                assert_eq!(vec![["hello ".to_owned()]], resized);
            }
        }

        mod two_columns {
            use super::*;
            struct NormalAndDouble(String, DoubleValueText);
            impl Row<2> for NormalAndDouble {
                fn get_cell(&self, index: usize) -> &dyn Shorten {
                    match index {
                        0 => &self.0,
                        1 => &self.1,
                        _ => {
                            panic!("Array index out of bounds");
                        }
                    }
                }
            }

            #[test]
            fn both_columns_just_fit() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                        ])
                        .gap_size(1)
                        .terminal_width("hello".len() + 1 + "world".len())
                        .build(),
                    &[["Hello".to_owned(), "World".to_owned()]],
                );

                assert_eq!(vec!(["Hello".to_owned(), "World".to_owned()]), resized);
            }

            #[test]
            fn shortens_both_into_half_size() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                        ])
                        .terminal_width(6)
                        .gap_size(1)
                        .build(),
                    &[["hello".to_owned(), "world".to_owned()]],
                );
                assert_eq!(vec![["hel".to_owned(), "wor".to_owned()]], resized);
            }

            #[test]
            fn shortens_expensive_half_as_much() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                        ])
                        .terminal_width(6)
                        .gap_size(1)
                        .build(),
                    &[NormalAndDouble(
                        "hello".to_owned(),
                        DoubleValueText("world".to_owned()),
                    )],
                );
                assert_eq!(vec![["he".to_owned(), "worl".to_owned()]], resized);
            }
        }
    }
}