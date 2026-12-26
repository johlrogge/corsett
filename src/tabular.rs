use crate::{Score, ShortenAny, ShortenResult};

/// When a column can be removed from display
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemovalPolicy {
    /// Column can never be removed
    Never,
    /// Column is removed, in every row, rather than shortened below the
    /// threshold
    BelowScore(Score),
}

impl RemovalPolicy {
    /// The level below which the column is removed, when it can shrink
    /// below its threshold: just below the shortenings that score the
    /// threshold exactly, so those are all tried first, and above any
    /// shortening that scores below it. `None` for a column that is never
    /// removed.
    pub(crate) fn removed_below(&self) -> Option<Level> {
        match self {
            RemovalPolicy::Never => None,
            RemovalPolicy::BelowScore(threshold) => Some(Level {
                score: *threshold,
                phase: Phase::Shortening,
            }),
        }
    }
}

pub trait Row<const L: usize> {
    fn get_cell(&self, index: usize) -> &dyn ShortenAny;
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
}

pub struct ColumnSizingConfigBuilder<const N: usize>(ColumnSizingConfig<N>);
impl<const N: usize> ColumnSizingConfigBuilder<N> {
    pub fn new() -> Self {
        Self(ColumnSizingConfig {
            column_removal_policies: [RemovalPolicy::Never; N],
            terminal_width: 80,
            gap_size: 1,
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

    /// Does nothing: [`resize_columns`] searches until the row fits or
    /// nothing narrower is left, with no depth to limit.
    #[deprecated(
        since = "0.3.0",
        note = "does nothing: the search ends by itself, so there is no depth to limit"
    )]
    pub fn max_depth(self, _max_depth: usize) -> Self {
        self
    }

    pub fn build(self) -> ColumnSizingConfig<N> {
        self.0
    }
}

impl<const N: usize> ColumnSizingConfig<N> {
    /// The width of a row whose columns have `widths`: their sum plus one
    /// gap between each two visible columns. A column is visible when its
    /// width is above 0, so a column of width 0 takes no gap.
    pub(crate) fn fitted_width(&self, widths: impl Iterator<Item = usize>) -> usize {
        let (sum, visible) = widths
            .filter(|width| *width > 0)
            .fold((0usize, 0usize), |(sum, visible), width| {
                (sum.saturating_add(width), visible + 1)
            });
        sum.saturating_add(self.gap_size.saturating_mul(visible.saturating_sub(1)))
    }

    fn fits(&self, layout: &[Column]) -> bool {
        self.fitted_width(layout.iter().map(Column::width)) <= self.terminal_width
    }
}

impl<const N: usize> Default for ColumnSizingConfigBuilder<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// What a level does to a column whose threshold is the level's score:
/// it is kept while its shortenings that score the threshold are tried,
/// and removed below that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Phase {
    Removing,
    Shortening,
}

/// How much a layout gives up: every cell keeps at least `score`, and
/// a column is removed when the level is below the one its policy names.
/// Levels order by score, then `Removing` below `Shortening`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Level {
    score: Score,
    phase: Phase,
}

/// The number of thresholds `next_shorten_worse_than` tells apart, plus
/// one above `PERFECT`, below which the unshortened text scores.
const THRESHOLDS: usize = Score::PERFECT.as_basis_points() as usize + 2;

impl Level {
    /// Every level, from the lowest at 0 to [`Level::TOP`].
    const COUNT: usize = (Score::PERFECT.as_basis_points() as usize + 1) * 2;
    const TOP: usize = Self::COUNT - 1;

    fn at(index: usize) -> Self {
        Self {
            score: Score::from_basis_points((index / 2) as u16),
            phase: match index % 2 {
                0 => Phase::Removing,
                _ => Phase::Shortening,
            },
        }
    }
}

/// The first index in `range` at which `holds` fails, or the range's end
/// when it never does, given that it holds up to some index and fails
/// from there on.
fn partition_point(range: std::ops::Range<usize>, mut holds: impl FnMut(usize) -> bool) -> usize {
    let (mut low, mut high) = (range.start, range.end);
    while low < high {
        let middle = low + (high - low) / 2;
        if holds(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// The shortenings one cell offers, found by searching the threshold of
/// `next_shorten_worse_than`. Shorter offers score lower.
///
/// Offers that break the contract count as none: one that does not score
/// below the threshold asked for, and one that empties a non-empty cell,
/// as a shortening never empties a column.
struct Offers<'a> {
    cell: &'a dyn ShortenAny,
    unshortened: ShortenResult,
}

impl<'a> Offers<'a> {
    fn new(cell: &'a dyn ShortenAny) -> Self {
        Self {
            cell,
            unshortened: cell.unshortened(),
        }
    }

    /// The best offer scoring below the threshold of `basis_points`; above
    /// `PERFECT`, that is the unshortened text.
    fn below(&self, basis_points: usize) -> Option<ShortenResult> {
        match u16::try_from(basis_points) {
            Ok(points) if points <= Score::PERFECT.as_basis_points() => {
                let threshold = Score::from_basis_points(points);
                self.cell
                    .next_shorten_worse_than(threshold)
                    .filter(|offer| offer.score() < threshold)
                    .filter(|offer| !offer.is_empty() || self.unshortened.is_empty())
            }
            _ => Some(self.unshortened),
        }
    }

    /// The offer with the lowest score that is at least `score`, the
    /// longest of the offers sharing that score, else the unshortened
    /// text.
    fn at_or_above(&self, score: Score) -> ShortenResult {
        let lowest = score.as_basis_points() as usize + 1;
        let threshold = partition_point(lowest..THRESHOLDS, |threshold| {
            !self
                .below(threshold)
                .is_some_and(|offer| offer.score() >= score)
        });
        self.below(threshold).unwrap_or(self.unshortened)
    }

    /// The best-scoring offer at most `width` long, else the unshortened
    /// text.
    fn within(&self, width: usize) -> ShortenResult {
        let too_long = partition_point(0..THRESHOLDS, |threshold| {
            self.below(threshold)
                .is_none_or(|offer| offer.len() <= width)
        });
        self.below(too_long.saturating_sub(1))
            .filter(|offer| offer.len() <= width)
            .unwrap_or(self.unshortened)
    }
}

/// One column for all rows at once, and the level below which it is
/// removed.
struct Cells<'a> {
    offers: Vec<Offers<'a>>,
    removed_below: Option<Level>,
}

impl<'a> Cells<'a> {
    /// A column with `policy` is removed below the policy's level only
    /// when it can shrink below its threshold: one that can't is kept.
    fn new(offers: Vec<Offers<'a>>, policy: RemovalPolicy) -> Self {
        let mut cells = Self {
            offers,
            removed_below: None,
        };
        cells.removed_below = policy
            .removed_below()
            .filter(|level| cells.width_at(Score::USELESS) < cells.width_at(level.score));
        cells
    }

    /// The width of the widest cell at its lowest-scoring offer that keeps
    /// `score`; a column without cells is 0 wide.
    fn width_at(&self, score: Score) -> usize {
        self.offers
            .iter()
            .map(|offers| offers.at_or_above(score).len())
            .max()
            .unwrap_or(0)
    }

    /// The column shown at its width at `level`.
    fn shown_at(&self, level: Level) -> Column {
        Column::Shown {
            width: self.width_at(level.score),
        }
    }

    fn at(&self, level: Level) -> Column {
        match self.removed_below {
            Some(removed_below) if level < removed_below => Column::Removed,
            _ => self.shown_at(level),
        }
    }

    /// `column` at `level` with its removal kept: a removed column stays
    /// removed, a shown one takes its width at `level`.
    fn regrown(&self, column: Column, level: Level) -> Column {
        match column {
            Column::Shown { .. } => self.shown_at(level),
            Column::Removed => Column::Removed,
        }
    }

    /// The cell of `row`, at its best offer that fits `column`; a removed
    /// column renders `""`.
    fn render(&self, column: Column, row: usize) -> String {
        match column {
            Column::Shown { width } => {
                let offers = &self.offers[row];
                offers.cell.do_shorten(offers.within(width).len())
            }
            Column::Removed => String::new(),
        }
    }
}

/// How one column is laid out: shown at a width, or removed.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Column {
    Shown { width: usize },
    Removed,
}

impl Column {
    fn width(&self) -> usize {
        match self {
            Column::Shown { width } => *width,
            Column::Removed => 0,
        }
    }
}

fn layout_at(columns: &[Cells], level: usize) -> Vec<Column> {
    let level = Level::at(level);
    columns.iter().map(|cells| cells.at(level)).collect()
}

/// Every set of `size` of the numbers below `count`, each as an ascending
/// list, in lexicographic order.
fn subsets(count: usize, size: usize) -> impl Iterator<Item = Vec<usize>> {
    let mut next = (size <= count).then(|| (0..size).collect::<Vec<_>>());
    std::iter::from_fn(move || {
        let current = next.take()?;
        next = (0..size)
            .rev()
            .find(|&position| current[position] < count - size + position)
            .map(|position| {
                let mut advanced = current.clone();
                advanced[position] += 1;
                for later in position + 1..size {
                    advanced[later] = advanced[later - 1] + 1;
                }
                advanced
            });
        Some(current)
    })
}

/// `above` with the fewest of its columns that differ from `fitting` taken
/// from `fitting` so the row fits. Among sets of that size, the one leaving
/// the widest row, so the least room is wasted; then the lowest column
/// indexes, comparing the sorted index lists lexicographically.
///
/// The sets are tried by increasing size, stopping at the first size with
/// one that fits. Taking every change gives `fitting`, so when `fitting`
/// fits, a set is always found; when it doesn't, `fitting` is returned.
/// With `m` differing columns, `m` at most `N`, that costs up to `2^m`
/// fitted-width checks and no calls for offers, so the cost does not
/// depend on how many characters are cut.
fn fewest_changes<const N: usize>(
    config: &ColumnSizingConfig<N>,
    above: Vec<Column>,
    fitting: &[Column],
) -> Vec<Column> {
    let changes: Vec<usize> = (0..above.len())
        .filter(|&column| above[column] != fitting[column])
        .collect();
    let changed = |set: Vec<usize>| {
        let mut layout = above.clone();
        for position in set {
            layout[changes[position]] = fitting[changes[position]];
        }
        layout
    };
    (0..=changes.len())
        .find_map(|size| {
            subsets(changes.len(), size)
                .map(changed)
                .filter(|layout| config.fits(layout))
                .min_by_key(|layout| {
                    std::cmp::Reverse(config.fitted_width(layout.iter().map(Column::width)))
                })
        })
        .unwrap_or_else(|| fitting.to_vec())
}

/// The layout of `ladder` at the highest level that fits, or, when none
/// does, the narrowest. `ladder` gives the layout at each level index up
/// to [`Level::TOP`], and no column's width goes down as the index rises.
/// Between the level that fits and the one above it, which doesn't, each
/// column changes at most once; of those changes, the fewest that make the
/// row fit are taken from the level above, as [`fewest_changes`] picks.
fn shorten_columns<const N: usize>(
    config: &ColumnSizingConfig<N>,
    ladder: impl Fn(usize) -> Vec<Column>,
) -> Vec<Column> {
    let top = ladder(Level::TOP);
    if config.fits(&top) {
        return top;
    }
    let bottom = ladder(0);
    if !config.fits(&bottom) {
        return bottom;
    }
    let above = partition_point(1..Level::TOP, |level| config.fits(&ladder(level)));
    fewest_changes(config, ladder(above), &ladder(above - 1))
}

/// The first search: the layout of `columns` at their own levels, which
/// decides which columns are removed.
fn decide_removals<const N: usize>(
    config: &ColumnSizingConfig<N>,
    columns: &[Cells],
) -> Vec<Column> {
    shorten_columns(config, |level| layout_at(columns, level))
}

/// The layout of `columns`: the first search decides which columns are
/// removed, and, when it removes any, a second one searches the shown
/// columns again with those removals fixed, so the room they free goes
/// back to the shown columns. Without removals, the second search would
/// find the same layout.
fn fit_columns<const N: usize>(config: &ColumnSizingConfig<N>, columns: &[Cells]) -> Vec<Column> {
    let removals = decide_removals(config, columns);
    if !removals.contains(&Column::Removed) {
        return removals;
    }
    shorten_columns(config, |level| {
        let level = Level::at(level);
        columns
            .iter()
            .zip(&removals)
            .map(|(cells, column)| cells.regrown(*column, level))
            .collect()
    })
}

/// The cells of `rows`, column by column, each with its policy.
fn columns_of<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    rows: &'a [impl Row<N>],
) -> Vec<Cells<'a>> {
    config
        .column_removal_policies
        .iter()
        .enumerate()
        .map(|(column, policy)| {
            Cells::new(
                rows.iter()
                    .map(|row| Offers::new(row.get_cell(column)))
                    .collect(),
                *policy,
            )
        })
        .collect()
}

/// Shortens the cells of `rows` until each row fits `terminal_width`.
///
/// It finds the highest score that every cell can keep with the row still
/// fitting, and shortens each column to the widest of its cells at that
/// score. Of the columns that would lose the same, it shortens or removes
/// the fewest that make the row fit; among sets of that size, the one
/// leaving the widest row, then the one with the lowest column indexes.
/// Shortenings and removals tie by the same rule. Finding the fewest is
/// exact, so its cost grows exponentially with the number `m` of columns
/// that tie at one level: it tries every set of each size until one fits,
/// up to `2^m` layouts, about `C(m, m/2)` at the worst size alone. That
/// suits terminal-sized rows of around a dozen columns; at 20 tying
/// columns a call takes tenths of a second, and at 30 it is unusable.
/// Otherwise the search ends by itself, however many characters must go. Each cell is rendered at its
/// best offer that fits its column, so a narrow cell in a wide column is
/// not shortened further than the column needs. Once removals are decided, the shown columns are
/// searched again with them fixed, and the room the removals free goes
/// back evenly by score.
///
/// The fitted width counts `gap_size` between each two visible columns,
/// where a column is visible when its widest cell is above 0. The result
/// only reserves room for the gaps; it adds no gaps or padding. Callers
/// join the columns of a row with `gap_size` characters and skip a column
/// that is empty in every row.
///
/// A column with [`RemovalPolicy::BelowScore`] is removed, in every row,
/// rather than shortened below its threshold `s`: only once every
/// column's shortenings that score exactly `s` have been tried, and
/// before any column is shortened below `s`. Unlike 0.2.0, which tied a
/// removal at `s` against a shortening at `s` by fitted width, no column
/// is removed at `s` while another can still shorten at `s`. Of the
/// columns removed at the same threshold, the fewest that make the row
/// fit go, by the rule above. A removed column is `""` in every row and
/// takes no gap. A column that can't shrink below its threshold is kept.
/// Shortening never empties a column: a column that is not removed stays
/// at least one character wide.
///
/// When no shortening fits, it returns the narrowest result, which may be
/// wider than `terminal_width`.
pub fn resize_columns<const N: usize>(
    config: ColumnSizingConfig<N>,
    rows: &[impl Row<N>],
) -> Vec<[String; N]> {
    let columns = columns_of(&config, rows);
    let layout = fit_columns(&config, &columns);
    (0..rows.len())
        .map(|row| std::array::from_fn(|column| columns[column].render(layout[column], row)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    mod removed_below {
        use super::*;

        fn level(basis_points: u16, phase: Phase) -> Level {
            Level {
                score: Score::from_basis_points(basis_points),
                phase,
            }
        }

        #[test]
        fn never_is_never_removed() {
            assert_eq!(None, RemovalPolicy::Never.removed_below());
        }

        #[test]
        fn below_score_is_removed_below_its_shortenings_at_the_threshold() {
            assert_eq!(
                Some(level(6000, Phase::Shortening)),
                RemovalPolicy::BelowScore(Score::INFORMATIVE).removed_below()
            );
        }

        #[test]
        fn removal_comes_after_the_shortenings_at_its_score() {
            assert!(level(6000, Phase::Removing) < level(6000, Phase::Shortening));
        }

        #[test]
        fn removal_comes_before_any_shortening_below_its_score() {
            assert!(level(5999, Phase::Shortening) < level(6000, Phase::Removing));
        }

        #[test]
        fn levels_index_from_the_lowest_to_the_top() {
            assert_eq!(level(0, Phase::Removing), Level::at(0));
            assert_eq!(level(10_000, Phase::Shortening), Level::at(Level::TOP));
            assert!((1..=Level::TOP).all(|index| Level::at(index - 1) < Level::at(index)));
        }
    }

    mod offers {
        use super::*;
        use crate::Shorten;
        use crate::shortener::FreeText;

        struct Text(&'static str);
        impl AsRef<str> for Text {
            fn as_ref(&self) -> &str {
                self.0
            }
        }
        impl Shorten for Text {
            type Algorithm = FreeText;
        }

        /// Offers one character fewer at the score asked for, which is not
        /// below it, and an empty result below that.
        struct ContractBreaker(&'static str);
        impl ShortenAny for ContractBreaker {
            fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
                match score {
                    Score::PERFECT => Some(ShortenResult::new(self.0.len() - 1, score)),
                    _ => Some(ShortenResult::new(0, Score::USELESS)),
                }
            }
            fn unshortened(&self) -> ShortenResult {
                ShortenResult::new(self.0.len(), Score::PERFECT)
            }
            fn do_shorten(&self, to_length: usize) -> String {
                self.0[..to_length].to_owned()
            }
        }

        #[test]
        fn at_or_above_is_the_lowest_scoring_offer_keeping_the_score() {
            // "hello world" keeps 7/11 = 0.6363 at 7 characters, 6/11 at 6.
            let text = Text("hello world");
            assert_eq!(7, Offers::new(&text).at_or_above(Score::INFORMATIVE).len());
        }

        #[test]
        fn at_or_above_perfect_is_unshortened() {
            let text = Text("hello");
            assert_eq!(
                Shorten::unshortened(&text),
                Offers::new(&text).at_or_above(Score::PERFECT)
            );
        }

        #[test]
        fn within_is_the_best_offer_that_fits() {
            let text = Text("hello world");
            assert_eq!(7, Offers::new(&text).within(7).len());
            assert_eq!(11, Offers::new(&text).within(20).len());
        }

        #[test]
        fn within_too_narrow_is_unshortened() {
            let text = Text("hello");
            assert_eq!(Shorten::unshortened(&text), Offers::new(&text).within(0));
        }

        #[test]
        fn offers_that_break_the_contract_count_as_none() {
            let breaker = ContractBreaker("hello");
            let offers = Offers::new(&breaker);
            assert_eq!(breaker.unshortened(), offers.at_or_above(Score::USELESS));
            assert_eq!(breaker.unshortened(), offers.within(4));
        }
    }

    mod fitted_width {
        use super::*;

        fn fitted(gap_size: usize, widths: &[usize]) -> usize {
            ColumnSizingConfigBuilder::<0>::new()
                .gap_size(gap_size)
                .build()
                .fitted_width(widths.iter().copied())
        }

        #[test]
        fn no_columns_are_zero_wide() {
            assert_eq!(0, fitted(2, &[]));
        }

        #[test]
        fn columns_of_width_zero_are_zero_wide() {
            assert_eq!(0, fitted(2, &[0, 0, 0]));
        }

        #[test]
        fn one_visible_column_takes_no_gap() {
            assert_eq!(5, fitted(2, &[0, 5, 0]));
        }

        #[test]
        fn a_gap_goes_between_each_two_visible_columns() {
            assert_eq!(5 + 2 + 3 + 2 + 4, fitted(2, &[5, 3, 4]));
        }

        #[test]
        fn a_column_of_width_zero_takes_no_gap() {
            assert_eq!(5 + 2 + 3, fitted(2, &[5, 0, 3]));
        }

        #[test]
        fn a_huge_gap_saturates_instead_of_overflowing() {
            assert_eq!(usize::MAX, fitted(usize::MAX, &[1, 1]));
        }

        #[test]
        fn huge_widths_saturate_instead_of_overflowing() {
            assert_eq!(usize::MAX, fitted(1, &[usize::MAX, usize::MAX]));
        }

        #[test]
        fn gap_zero_is_the_plain_sum() {
            assert_eq!(8, fitted(0, &[5, 3]));
        }
    }

    mod single_str_column {
        use super::*;
        use crate::shortener::FreeText;
        use crate::{Shorten, ShortenAlgorithm};

        impl Shorten for String {
            type Algorithm = FreeText;
        }

        struct ExpensiveFreeTextAlgorithm();
        impl ShortenAlgorithm for ExpensiveFreeTextAlgorithm {
            fn next_shorten_worse_than<T: AsRef<str>>(
                text: &T,
                score: Score,
            ) -> Option<ShortenResult> {
                // Each character lost costs twice FreeText's: `len` of
                // `L` scores 2·len/L − 1, and the best offer strictly
                // below `score` is returned.
                let char_count = text.as_ref().chars().count();
                (1..char_count)
                    .rev()
                    .map(|len| {
                        let perfect = Score::PERFECT.as_basis_points() as usize;
                        let points = (2 * len * perfect / char_count).saturating_sub(perfect);
                        ShortenResult::new(len, Score::from_basis_points(points as u16))
                    })
                    .find(|result| result.score() < score)
            }

            fn do_shorten<T: AsRef<str>>(text: &T, new_len: usize) -> String {
                text.as_ref().chars().take(new_len).collect()
            }
        }

        struct DoubleValueText(String);
        impl AsRef<str> for DoubleValueText {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl Shorten for DoubleValueText {
            type Algorithm = ExpensiveFreeTextAlgorithm;
        }

        impl<const N: usize> Row<N> for [String; N] {
            fn get_cell(&self, index: usize) -> &dyn ShortenAny {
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
                fn get_cell(&self, index: usize) -> &dyn ShortenAny {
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
                        .terminal_width(3 + 1 + 3)
                        .gap_size(1)
                        .build(),
                    &[["hello".to_owned(), "world".to_owned()]],
                );
                assert_eq!(vec![["hel".to_owned(), "wor".to_owned()]], resized);
            }

            #[test]
            fn shortens_columns_with_right_ellipsis_when_exceeding_width() {
                // This reproduces the bug where RightEllipsis stalls because
                // next_shorten_worse_than returns the same length as the original.
                use crate::shortener::{FreeText, RightEllipsis};

                struct EllipsisText(String);
                impl AsRef<str> for EllipsisText {
                    fn as_ref(&self) -> &str {
                        &self.0
                    }
                }
                impl Shorten for EllipsisText {
                    type Algorithm = RightEllipsis<'…', FreeText>;
                }

                struct TwoEllipsis(EllipsisText, EllipsisText);
                impl Row<2> for TwoEllipsis {
                    fn get_cell(&self, index: usize) -> &dyn ShortenAny {
                        match index {
                            0 => &self.0,
                            1 => &self.1,
                            _ => panic!("out of bounds"),
                        }
                    }
                }

                let row = TwoEllipsis(
                    EllipsisText("Carbon Based Lifeforms".to_owned()), // 22 chars
                    EllipsisText("Silverhaze (DJ MARIA. Remix)".to_owned()), // 27 chars
                );
                // Total content = 22 + 28 = 50, plus gap = 51. Fit into 30 cols.
                let gap = 1;
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([RemovalPolicy::Never, RemovalPolicy::Never])
                        .terminal_width(30)
                        .gap_size(gap)
                        .build(),
                    &[row],
                );

                // Total rendered width must fit: col0 + gap + col1 <= 30
                let total = resized[0][0].chars().count() + gap + resized[0][1].chars().count();
                assert!(
                    total <= 30,
                    "Total width {} exceeds 30. Col0='{}' ({}), Col1='{}' ({})",
                    total,
                    resized[0][0],
                    resized[0][0].chars().count(),
                    resized[0][1],
                    resized[0][1].chars().count(),
                );
            }

            #[test]
            fn shortens_the_column_that_loses_least_first() {
                // One character off "abc" keeps 2/3 of it; one off
                // "abcdefghij" keeps 9/10, so the long column is shortened.
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .terminal_width(3 + 1 + 9)
                        .gap_size(1)
                        .build(),
                    &[["abc".to_owned(), "abcdefghij".to_owned()]],
                );
                assert_eq!(vec![["abc".to_owned(), "abcdefghi".to_owned()]], resized);
            }

            #[test]
            fn shortens_expensive_half_as_much() {
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                            RemovalPolicy::BelowScore(Score::BASIC), // Changed from LOW
                        ])
                        .terminal_width(2 + 1 + 4)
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

        mod gap {
            use super::*;

            fn hello_world() -> [[String; 2]; 1] {
                [["Hello".to_owned(), "World".to_owned()]]
            }

            fn resize<const N: usize>(
                gap_size: usize,
                terminal_width: usize,
                rows: &[[String; N]],
            ) -> Vec<[String; N]> {
                resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .gap_size(gap_size)
                        .terminal_width(terminal_width)
                        .build(),
                    rows,
                )
            }

            #[test]
            fn a_narrow_cell_is_not_shortened_beyond_its_column_width() {
                // The column is 6 wide at 6/10; "abcde" fits 6 unshortened,
                // though 3/5 would keep that score too.
                let rows = [["abcdefghij".to_owned()], ["abcde".to_owned()]];
                assert_eq!(
                    vec![["abcdef".to_owned()], ["abcde".to_owned()]],
                    resize(1, 6, &rows)
                );
            }

            #[test]
            fn one_gap_fits_unshortened_at_eleven() {
                assert_eq!(hello_world().to_vec(), resize(1, 11, &hello_world()));
            }

            #[test]
            fn one_gap_shortens_at_ten() {
                // Both cells offer 4 at the same score and fitted width, so
                // the lower column index is shortened, and 4 + 1 + 5 fits 10.
                assert_eq!(
                    vec![["Hell".to_owned(), "World".to_owned()]],
                    resize(1, 10, &hello_world())
                );
            }

            #[test]
            fn three_wide_gap_fits_unshortened_at_thirteen() {
                assert_eq!(hello_world().to_vec(), resize(3, 13, &hello_world()));
            }

            #[test]
            fn three_wide_gap_shortens_at_twelve() {
                // As at gap 1: column 0 drops to 4, and 4 + 3 + 5 fits 12.
                assert_eq!(
                    vec![["Hell".to_owned(), "World".to_owned()]],
                    resize(3, 12, &hello_world())
                );
            }

            #[test]
            fn a_huge_gap_never_fits_between_two_visible_columns() {
                // A gap of usize::MAX never fits 80, so the row never fits
                // while both columns are visible. Neither column may be
                // removed, and shortening never empties a column, so both
                // stop at one character and the narrowest result is returned.
                assert_eq!(
                    vec![["H".to_owned(), "W".to_owned()]],
                    resize(usize::MAX, 80, &hello_world())
                );
            }

            #[test]
            fn columns_never_removed_keep_a_character_at_width_zero() {
                assert_eq!(
                    vec![["H".to_owned(), "W".to_owned()]],
                    resize(1, 0, &hello_world())
                );
            }

            #[test]
            fn no_gap_fits_unshortened_at_ten() {
                assert_eq!(hello_world().to_vec(), resize(0, 10, &hello_world()));
            }

            #[test]
            fn a_column_empty_in_every_row_takes_no_gap() {
                let rows = [
                    ["Hello".to_owned(), String::new(), "World".to_owned()],
                    ["Hi".to_owned(), String::new(), "All".to_owned()],
                ];
                assert_eq!(rows.to_vec(), resize(1, 11, &rows));
            }

            #[test]
            fn no_columns_give_empty_rows() {
                let rows: [[String; 0]; 2] = [[], []];
                assert_eq!(rows.to_vec(), resize(1, 0, &rows));
            }

            #[test]
            fn no_rows_give_no_rows() {
                let rows: [[String; 2]; 0] = [];
                assert!(resize(1, 0, &rows).is_empty());
            }
        }

        mod removal {
            use super::*;

            fn resize<const N: usize>(
                policies: [RemovalPolicy; N],
                terminal_width: usize,
                rows: &[[String; N]],
            ) -> Vec<[String; N]> {
                resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies(policies)
                        .gap_size(1)
                        .terminal_width(terminal_width)
                        .build(),
                    rows,
                )
            }

            fn row(cells: [&str; 2]) -> [String; 2] {
                cells.map(str::to_owned)
            }

            #[test]
            fn a_removed_column_frees_its_gap() {
                // Every shortening of "world" scores below PERFECT, so it is
                // removed at once; "hello" fits 5 only without the gap.
                assert_eq!(
                    vec![row(["hello", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::PERFECT)
                        ],
                        5,
                        &[row(["hello", "world"])],
                    )
                );
            }

            #[test]
            fn a_removed_column_is_empty_in_every_row() {
                assert_eq!(
                    vec![row(["hello", ""]), row(["hi", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::PERFECT)
                        ],
                        5,
                        &[row(["hello", "world"]), row(["hi", "abc"])],
                    )
                );
            }

            #[test]
            fn a_column_is_removed_rather_than_another_shortened_below_its_threshold() {
                // "abcd" would drop to 3/4, below SUBSTANTIAL; "abc" keeps
                // SUBSTANTIAL only unshortened, so it is removed instead.
                assert_eq!(
                    vec![row(["abcd", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::SUBSTANTIAL)
                        ],
                        4 + 1 + 3 - 1,
                        &[row(["abcd", "abc"])],
                    )
                );
            }

            #[test]
            fn another_column_is_shortened_rather_than_one_removed_above_its_threshold() {
                // "abcdefghij" drops to 9/10, above SUBSTANTIAL, below which
                // "abc" is removed.
                assert_eq!(
                    vec![row(["abcdefghi", "abc"])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::SUBSTANTIAL)
                        ],
                        10 + 1 + 3 - 1,
                        &[row(["abcdefghij", "abc"])],
                    )
                );
            }

            #[test]
            fn a_column_is_shortened_down_to_its_threshold_before_removal() {
                // "hello world" steps one character at a time: 10/11 down to
                // 7/11 are all above INFORMATIVE, so it shortens to 7 before
                // its next, 6/11, would be below it; narrower than that, it
                // is removed. "a" can't shorten without emptying.
                let resize_to = |terminal_width| {
                    resize(
                        [
                            RemovalPolicy::BelowScore(Score::INFORMATIVE),
                            RemovalPolicy::Never,
                        ],
                        terminal_width,
                        &[row(["hello world", "a"])],
                    )
                };
                assert_eq!(vec![row(["hello wo", "a"])], resize_to(8 + 1 + 1));
                assert_eq!(vec![row(["hello w", "a"])], resize_to(7 + 1 + 1));
                assert_eq!(vec![row(["", "a"])], resize_to(7 + 1 + 1 - 1));
            }

            #[test]
            fn a_column_shortened_before_a_removal_grows_back() {
                assert_eq!(
                    vec![row(["hello", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::SUBSTANTIAL)
                        ],
                        5,
                        &[row(["hello", "world"])],
                    )
                );
            }

            #[test]
            fn a_column_grows_back_to_unshortened() {
                assert_eq!(
                    vec![row(["abcdefghij", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::from_basis_points(9000))
                        ],
                        12,
                        &[row(["abcdefghij", "abcdefghij"])],
                    )
                );
            }

            const TWO_NEVER_AND_SUBSTANTIAL: [RemovalPolicy; 3] = [
                RemovalPolicy::Never,
                RemovalPolicy::Never,
                RemovalPolicy::BelowScore(Score::SUBSTANTIAL),
            ];

            fn two_long_and_abc() -> [[String; 3]; 1] {
                [["aaaaaaaaaa", "bbbbbbbbbb", "abc"].map(str::to_owned)]
            }

            fn three(cells: [&str; 3]) -> [String; 3] {
                cells.map(str::to_owned)
            }

            #[test]
            fn the_room_a_removal_frees_goes_back_evenly() {
                // Removing "abc" leaves 8 + 1 + 8; 9 + 1 + 9 fits 19.
                assert_eq!(
                    vec![three(["aaaaaaaaa", "bbbbbbbbb", ""])],
                    resize(TWO_NEVER_AND_SUBSTANTIAL, 19, &two_long_and_abc())
                );
            }

            #[test]
            fn the_room_a_removal_frees_goes_back_with_the_lowest_index_giving_way() {
                // 9 + 1 + 9 is one too wide for 18; the columns tie, and
                // column 0 gives way.
                assert_eq!(
                    vec![three(["aaaaaaaa", "bbbbbbbbb", ""])],
                    resize(TWO_NEVER_AND_SUBSTANTIAL, 18, &two_long_and_abc())
                );
            }

            #[test]
            fn a_removal_before_any_shortening_leaves_nothing_to_grow_back() {
                // "abc" goes at once below PERFECT; the others then shorten
                // to 7 + 1 + 7, as in 0.3.0.
                assert_eq!(
                    vec![three(["aaaaaaa", "bbbbbbb", ""])],
                    resize(
                        [
                            RemovalPolicy::Never,
                            RemovalPolicy::Never,
                            RemovalPolicy::BelowScore(Score::PERFECT),
                        ],
                        15,
                        &two_long_and_abc()
                    )
                );
            }

            /// The pass-1 and grown layouts of `rows` at each width from 0
            /// to 30, after checking that growing back keeps the removals,
            /// narrows no shown column, and fits whenever pass 1 did.
            fn assert_grows_back<const N: usize>(
                policies: [RemovalPolicy; N],
                rows: &[[String; N]],
            ) -> Vec<Vec<Column>> {
                (0..=30)
                    .map(|terminal_width| {
                        let config = ColumnSizingConfigBuilder::new()
                            .removal_policies(policies)
                            .gap_size(1)
                            .terminal_width(terminal_width)
                            .build();
                        let columns = columns_of(&config, rows);
                        let removals = decide_removals(&config, &columns);
                        let grown = fit_columns(&config, &columns);
                        assert!(
                            !config.fits(&removals) || config.fits(&grown),
                            "at {terminal_width}: {grown:?} does not fit"
                        );
                        for (before, after) in removals.iter().zip(&grown) {
                            match (before, after) {
                                (Column::Removed, Column::Removed) => {}
                                (
                                    Column::Shown { width: before },
                                    Column::Shown { width: after },
                                ) => assert!(
                                    after >= before,
                                    "at {terminal_width}: {after} < {before}"
                                ),
                                _ => panic!("at {terminal_width}: {before:?} became {after:?}"),
                            }
                        }
                        removals
                    })
                    .collect()
            }

            #[test]
            fn growing_back_keeps_the_removals_and_narrows_nothing() {
                assert_grows_back(TWO_NEVER_AND_SUBSTANTIAL, &two_long_and_abc());
            }

            #[test]
            fn growing_back_keeps_removals_the_tie_pass_chose() {
                // "abcdef" and "abc" are both removed below SUBSTANTIAL, so
                // the tie pass decides which go; at some width only one does.
                let removals = assert_grows_back(
                    [
                        RemovalPolicy::Never,
                        RemovalPolicy::BelowScore(Score::SUBSTANTIAL),
                        RemovalPolicy::BelowScore(Score::SUBSTANTIAL),
                        RemovalPolicy::BelowScore(Score::INFORMATIVE),
                    ],
                    &[["aaaaaaaaaa", "abcdef", "abc", "bbbbbbbbbb"].map(str::to_owned)],
                );
                assert!(removals.iter().any(|layout| {
                    (layout[1] == Column::Removed) != (layout[2] == Column::Removed)
                }));
            }

            #[test]
            fn a_column_is_kept_when_an_offer_at_its_threshold_fits() {
                // 7/11 keeps INFORMATIVE, so "hello world" is shortened to
                // 7 rather than removed.
                assert_eq!(
                    vec![["hello w".to_owned()]],
                    resize(
                        [RemovalPolicy::BelowScore(Score::INFORMATIVE)],
                        7,
                        &[["hello world".to_owned()]],
                    )
                );
            }
        }
    }
    mod path_column {
        use super::*;
        use crate::shortener::PathColumn;

        struct PathRow(PathColumn);
        impl Row<1> for PathRow {
            fn get_cell(&self, _index: usize) -> &dyn ShortenAny {
                &self.0
            }
        }

        #[test]
        fn shrinks_a_path_to_fit_the_terminal_width() {
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies([RemovalPolicy::Never])
                    .terminal_width(8)
                    .build(),
                &[PathRow(PathColumn::new("/aaaa/bbbb/cccc"))],
            );

            // The longest offer that fits is 8; balancing 15 down to 8
            // shrinks a, b, c to 3, then to 2, then a to 1.
            assert_eq!(vec![["/a/bb/cc".to_owned()]], resized);
        }

        #[test]
        fn shrinks_a_path_to_its_minimum_when_only_that_fits() {
            // Only the 7-char minimum fits; the rendered result is that
            // minimum. That the minimum is offered, though FreeText's lengths
            // for 15 chars skip from 8 to 6, is shown in shortener/path.rs.
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies([RemovalPolicy::Never])
                    .terminal_width(7)
                    .build(),
                &[PathRow(PathColumn::new("a/b/c/ddddddddd"))],
            );

            assert_eq!(vec![["a/b/c/d".to_owned()]], resized);
        }

        fn resize_path(
            policy: RemovalPolicy,
            terminal_width: usize,
            path: &str,
        ) -> Vec<[String; 1]> {
            resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies([policy])
                    .terminal_width(terminal_width)
                    .build(),
                &[PathRow(PathColumn::new(path))],
            )
        }

        #[test]
        fn a_removed_path_is_empty_not_its_minimum() {
            // Not even the 6-char minimum fits 3, so the path is removed
            // rather than shortened below SUBSTANTIAL.
            assert_eq!(
                vec![[String::new()]],
                resize_path(
                    RemovalPolicy::BelowScore(Score::SUBSTANTIAL),
                    3,
                    "/aaaa/bbbb/cccc"
                )
            );
        }

        #[test]
        fn a_path_that_cannot_shrink_further_is_kept() {
            // "a/b/c" is its own minimum, so it has no next shortening to
            // score below the threshold.
            assert_eq!(
                vec![["a/b/c".to_owned()]],
                resize_path(RemovalPolicy::BelowScore(Score::PERFECT), 1, "a/b/c")
            );
        }

        struct StuckPathsAndText([PathColumn; 3], String);
        impl Row<4> for StuckPathsAndText {
            fn get_cell(&self, index: usize) -> &dyn ShortenAny {
                match index {
                    3 => &self.1,
                    path => &self.0[path],
                }
            }
        }

        #[test]
        fn columns_that_cannot_shorten_do_not_stop_the_search() {
            // The three paths are at their minimum and score PERFECT, as
            // does "hello"; they come first, yet only "hello" can shorten.
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .terminal_width(5 * 4 + 3 - 1)
                    .gap_size(1)
                    .build(),
                &[StuckPathsAndText(
                    std::array::from_fn(|_| PathColumn::new("a/b/c")),
                    "hello".to_owned(),
                )],
            );

            assert_eq!(
                vec![[
                    "a/b/c".to_owned(),
                    "a/b/c".to_owned(),
                    "a/b/c".to_owned(),
                    "hell".to_owned()
                ]],
                resized
            );
        }

        const LONG_PATH: &str =
            "/home/user/projects/corsett/.claude/worktrees/agent-1/src/shortener";

        #[test]
        fn a_long_path_fits_width_40_with_the_defaults() {
            assert!(LONG_PATH.chars().count() > 60);
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new().terminal_width(40).build(),
                &[PathRow(PathColumn::new(LONG_PATH))],
            );

            assert_eq!(
                vec![["/ho/us/proj/cors/.cla/workt/agen/s/short".to_owned()]],
                resized
            );
        }

        struct PathAndTitle(PathColumn, Title);
        impl Row<2> for PathAndTitle {
            fn get_cell(&self, index: usize) -> &dyn ShortenAny {
                match index {
                    0 => &self.0,
                    _ => &self.1,
                }
            }
        }

        struct Title(&'static str);
        impl AsRef<str> for Title {
            fn as_ref(&self) -> &str {
                self.0
            }
        }
        impl crate::Shorten for Title {
            type Algorithm = crate::shortener::RightEllipsis<'…', crate::shortener::FreeText>;
        }

        #[test]
        fn a_long_path_and_a_title_fit_width_40_together() {
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new().terminal_width(40).build(),
                &[PathAndTitle(
                    PathColumn::new(LONG_PATH),
                    Title("Shortens text and fits rows into terminal columns"),
                )],
            );

            assert_eq!(
                vec![[
                    "/h/u/pr/c/./wo/ag/s/sh".to_owned(),
                    "Shortens text an…".to_owned()
                ]],
                resized
            );
        }

        #[test]
        #[allow(deprecated)]
        fn max_depth_changes_nothing() {
            let resize = |config: ColumnSizingConfigBuilder<1>| {
                resize_columns(
                    config.terminal_width(40).build(),
                    &[PathRow(PathColumn::new(LONG_PATH))],
                )
            };
            assert_eq!(
                resize(ColumnSizingConfigBuilder::new()),
                resize(ColumnSizingConfigBuilder::new().max_depth(1))
            );
        }
    }

    mod calls {
        use super::*;
        use crate::shortener::FreeText;
        use crate::{Shorten, ShortenAlgorithm};

        /// FreeText that counts how often it is asked for an offer.
        struct Counting {
            text: String,
            calls: std::cell::Cell<usize>,
        }

        impl Counting {
            fn new(len: usize) -> Self {
                Self {
                    text: "x".repeat(len),
                    calls: std::cell::Cell::new(0),
                }
            }
        }

        impl ShortenAny for Counting {
            fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
                self.calls.set(self.calls.get() + 1);
                FreeText::next_shorten_worse_than(&self.text, score)
            }

            fn unshortened(&self) -> ShortenResult {
                Shorten::unshortened(&self.text)
            }

            fn do_shorten(&self, to_length: usize) -> String {
                FreeText::do_shorten(&self.text, to_length)
            }
        }

        struct CountingRow(Counting);
        impl Row<1> for CountingRow {
            fn get_cell(&self, _index: usize) -> &dyn ShortenAny {
                &self.0
            }
        }

        fn calls_to_fit_40(len: usize) -> usize {
            let rows = [CountingRow(Counting::new(len))];
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new().terminal_width(40).build(),
                &rows,
            );
            assert!(resized[0][0].chars().count() <= 40);
            rows[0].0.calls.get()
        }

        #[test]
        fn a_100_char_cell_fits_40_in_few_calls() {
            let calls = calls_to_fit_40(100);
            assert!(calls <= 450, "{calls} calls");
        }

        #[test]
        fn a_10000_char_cell_fits_40_in_few_calls() {
            let calls = calls_to_fit_40(10_000);
            assert!(calls <= 450, "{calls} calls");
        }

        struct CountingPair([Counting; 2]);
        impl Row<2> for CountingPair {
            fn get_cell(&self, index: usize) -> &dyn ShortenAny {
                &self.0[index]
            }
        }

        /// Calls per cell to fit two cells of `len` into 40, the second
        /// removed below SUBSTANTIAL, so the shown one is searched twice.
        fn calls_to_fit_40_with_a_removal(len: usize) -> [usize; 2] {
            let rows = [CountingPair([Counting::new(len), Counting::new(len)])];
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies([
                        RemovalPolicy::Never,
                        RemovalPolicy::BelowScore(Score::SUBSTANTIAL),
                    ])
                    .terminal_width(40)
                    .build(),
                &rows,
            );
            assert_eq!(40, resized[0][0].chars().count());
            assert_eq!("", resized[0][1]);
            rows[0].0.each_ref().map(|cell| cell.calls.get())
        }

        #[test]
        fn a_100_char_row_with_a_removal_fits_40_in_few_calls() {
            let calls = calls_to_fit_40_with_a_removal(100);
            assert!(calls.iter().all(|&calls| calls <= 900), "{calls:?} calls");
        }

        #[test]
        fn a_10000_char_row_with_a_removal_fits_40_in_few_calls() {
            let calls = calls_to_fit_40_with_a_removal(10_000);
            assert!(calls.iter().all(|&calls| calls <= 900), "{calls:?} calls");
        }
    }

    mod tie_pass {
        use super::*;

        /// Text whose only shortening is to `len` at `score`.
        struct OneOffer {
            text: &'static str,
            offer: ShortenResult,
        }

        impl ShortenAny for OneOffer {
            fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
                Some(self.offer).filter(|offer| offer.score() < score)
            }
            fn unshortened(&self) -> ShortenResult {
                ShortenResult::new(self.text.chars().count(), Score::PERFECT)
            }
            fn do_shorten(&self, to_length: usize) -> String {
                self.text.chars().take(to_length).collect()
            }
        }

        struct OneOfferEach<const N: usize>([OneOffer; N]);
        impl<const N: usize> Row<N> for OneOfferEach<N> {
            fn get_cell(&self, index: usize) -> &dyn ShortenAny {
                &self.0[index]
            }
        }

        /// `cells` at gap 0 into `terminal_width`; the first column is
        /// never removed, the others are removed below PERFECT.
        fn remove_from<const N: usize>(terminal_width: usize, cells: [&str; N]) -> [String; N] {
            let policies = std::array::from_fn(|column| match column {
                0 => RemovalPolicy::Never,
                _ => RemovalPolicy::BelowScore(Score::PERFECT),
            });
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies(policies)
                    .gap_size(0)
                    .terminal_width(terminal_width)
                    .build(),
                &[cells.map(str::to_owned)],
            );
            resized[0].clone()
        }

        #[test]
        fn the_fewest_removals_that_fit_are_taken() {
            // The removals free 2, 2 and 6 against a need of 6: removing
            // "efghij" alone fits, so "ab" and "cd" stay. The row is then
            // exactly 5, with nothing to grow back.
            assert_eq!(
                ["x", "ab", "cd", ""].map(str::to_owned),
                remove_from(5, ["x", "ab", "cd", "efghij"])
            );
        }

        #[test]
        fn the_fewest_shortenings_that_fit_are_taken() {
            // All three shorten to 5 at BASIC, freeing 1, 1 and 5 against a
            // need of 5: shortening the third alone gives 6 + 1 + 6 + 1 + 5.
            let offer = |text| OneOffer {
                text,
                offer: ShortenResult::new(5, Score::BASIC),
            };
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new().terminal_width(19).build(),
                &[OneOfferEach([
                    offer("aaaaaa"),
                    offer("bbbbbb"),
                    offer("cccccccccc"),
                ])],
            );
            assert_eq!(
                vec![["aaaaaa", "bbbbbb", "ccccc"].map(str::to_owned)],
                resized
            );
        }

        #[test]
        fn of_equally_few_changes_the_widest_row_that_fits_is_taken() {
            // 14 into 10: removing "abcdef" leaves 8, "abcd" 10, and "abc"
            // alone, 11, does not fit. So "abcd" goes, though "abcdef" has
            // the lower index.
            assert_eq!(
                ["x", "abcdef", "", "abc"].map(str::to_owned),
                remove_from(10, ["x", "abcdef", "abcd", "abc"])
            );
        }

        #[test]
        fn of_equal_changes_the_lowest_index_is_taken() {
            assert_eq!(
                ["x", "", "cd"].map(str::to_owned),
                remove_from(3, ["x", "ab", "cd"])
            );
        }

        fn shown(widths: &[usize]) -> Vec<Column> {
            widths
                .iter()
                .map(|&width| Column::Shown { width })
                .collect()
        }

        #[test]
        fn the_search_is_exact_where_greedy_is_not() {
            // The changes free 2, 6, 6 and 11 against a need of 12. Taking
            // the largest first gives {11, 2}, 43 wide; smallest first takes
            // three. {6, 6} is two changes and fills all 44.
            let config = ColumnSizingConfigBuilder::<4>::new()
                .gap_size(0)
                .terminal_width(44)
                .build();
            assert_eq!(
                shown(&[12, 6, 6, 20]),
                fewest_changes(&config, shown(&[12, 12, 12, 20]), &shown(&[10, 6, 6, 9]))
            );
        }

        /// The best layout by trying every set of changes: the fewest
        /// changed columns, then the widest row, then the lowest indexes.
        fn brute_force<const N: usize>(
            config: &ColumnSizingConfig<N>,
            above: &[Column],
            fitting: &[Column],
        ) -> Vec<Column> {
            let changes: Vec<usize> = (0..above.len())
                .filter(|&column| above[column] != fitting[column])
                .collect();
            (0..1usize << changes.len())
                .map(|mask| {
                    let set: Vec<usize> = (0..changes.len())
                        .filter(|bit| mask & (1 << bit) != 0)
                        .map(|bit| changes[bit])
                        .collect();
                    let mut layout = above.to_vec();
                    for &column in &set {
                        layout[column] = fitting[column];
                    }
                    (set, layout)
                })
                .filter(|(_, layout)| config.fits(layout))
                .min_by_key(|(set, layout)| {
                    (
                        set.len(),
                        std::cmp::Reverse(config.fitted_width(layout.iter().map(Column::width))),
                        set.clone(),
                    )
                })
                .map(|(_, layout)| layout)
                .unwrap()
        }

        #[test]
        fn the_search_agrees_with_trying_every_set() {
            // A fixed linear congruential sequence makes small layouts,
            // with removals and gaps, at every width they can be fitted
            // to, up to the one where `above` already fits. Every tenth
            // case changes no column, and a column removed in `above` is
            // removed in `fitting` too, as widths never go down as the
            // level rises.
            let mut seed = 12345u64;
            let mut next = |below: usize| {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (seed >> 33) as usize % below
            };
            for case in 0..200 {
                let above: Vec<Column> = (0..5)
                    .map(|_| match next(4) {
                        0 => Column::Removed,
                        _ => Column::Shown { width: 1 + next(8) },
                    })
                    .collect();
                let fitting: Vec<Column> = above
                    .iter()
                    .map(|column| match (column, case % 10, next(3)) {
                        (Column::Removed, _, _) | (_, 0, _) | (_, _, 0) => *column,
                        (_, _, 1) => Column::Removed,
                        _ => Column::Shown {
                            width: 1 + next(column.width()),
                        },
                    })
                    .collect();
                let gap_size = next(3);
                let width = |layout: &[Column]| {
                    ColumnSizingConfigBuilder::<5>::new()
                        .gap_size(gap_size)
                        .build()
                        .fitted_width(layout.iter().map(Column::width))
                };
                for terminal_width in width(&fitting)..=width(&above) {
                    let config = ColumnSizingConfigBuilder::<5>::new()
                        .gap_size(gap_size)
                        .terminal_width(terminal_width)
                        .build();
                    assert_eq!(
                        brute_force(&config, &above, &fitting),
                        fewest_changes(&config, above.clone(), &fitting),
                        "{above:?} to {fitting:?} into {terminal_width}, gap {gap_size}"
                    );
                }
            }
        }

        #[test]
        fn subsets_come_by_size_in_lexicographic_order() {
            assert_eq!(vec![Vec::<usize>::new()], subsets(3, 0).collect::<Vec<_>>());
            assert_eq!(
                vec![vec![0, 1], vec![0, 2], vec![1, 2]],
                subsets(3, 2).collect::<Vec<_>>()
            );
            assert_eq!(0, subsets(2, 3).count());
        }

        #[test]
        fn of_equally_few_shortenings_the_widest_row_wins_over_the_lower_index() {
            // Both columns shorten to 4 at BASIC: column 0 frees 2
            // characters, column 1 frees 1. One is enough at 11, so column
            // 1 goes, though column 0 has the lower index.
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .terminal_width(6 + 1 + 5 - 1)
                    .build(),
                &[OneOfferEach([
                    OneOffer {
                        text: "aaaaaa",
                        offer: ShortenResult::new(4, Score::BASIC),
                    },
                    OneOffer {
                        text: "bbbbb",
                        offer: ShortenResult::new(4, Score::BASIC),
                    },
                ])],
            );
            assert_eq!(vec![["aaaaaa".to_owned(), "bbbb".to_owned()]], resized);
        }

        #[test]
        fn of_equally_few_removals_the_widest_row_wins_over_the_lower_index() {
            // Both are removed below PERFECT; removing "abc" leaves the
            // wider row, and that fits, though it has the higher index.
            let resized = resize_columns(
                ColumnSizingConfigBuilder::new()
                    .removal_policies([
                        RemovalPolicy::BelowScore(Score::PERFECT),
                        RemovalPolicy::BelowScore(Score::PERFECT),
                    ])
                    .terminal_width(6 + 1 + 3 - 1)
                    .build(),
                &[["abcdef".to_owned(), "abc".to_owned()]],
            );
            assert_eq!(vec![["abcdef".to_owned(), String::new()]], resized);
        }
    }
}
