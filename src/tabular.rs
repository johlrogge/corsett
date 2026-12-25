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
    /// The score of removing the column instead of taking its next
    /// shortening, whose score is `offer`: the threshold when `offer`
    /// scores below it, else `None`, which keeps the column. Without an
    /// offer, when the column can't shrink further, it is kept.
    pub(crate) fn removal_instead_of(&self, offer: Option<Score>) -> Option<Score> {
        match self {
            RemovalPolicy::Never => None,
            RemovalPolicy::BelowScore(threshold) => {
                offer.filter(|score| score < threshold).map(|_| *threshold)
            }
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
}

impl<const N: usize> Default for ColumnSizingConfigBuilder<N> {
    fn default() -> Self {
        Self::new()
    }
}

type Cell<'a> = (ShortenResult, &'a dyn ShortenAny);

/// One column for all rows at once: shown, with each row's cell at its
/// current shortening, or removed.
#[derive(Clone)]
enum Column<'a> {
    Shown(Vec<Cell<'a>>),
    Removed,
}

impl Column<'_> {
    /// The width of the widest cell; a removed column, or one without
    /// cells, is 0 wide.
    fn width(&self) -> usize {
        match self {
            Column::Shown(cells) => widest(cells),
            Column::Removed => 0,
        }
    }

    /// The cell of `row`, shortened; a removed column renders `""`.
    fn render(&self, row: usize) -> String {
        match self {
            Column::Shown(cells) => {
                let (result, shortener) = cells[row];
                shortener.do_shorten(result.length)
            }
            Column::Removed => String::new(),
        }
    }
}

fn widest(cells: &[Cell]) -> usize {
    cells.iter().map(|cell| cell.0.length).max().unwrap_or(0)
}

fn shorten_columns<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    mut columns: Vec<Column<'a>>,
) -> Vec<Column<'a>> {
    for _ in 0..config.max_depth {
        if config.fitted_width(columns.iter().map(Column::width)) <= config.terminal_width {
            break;
        }
        match least_losing_step(config, &columns) {
            Some(step) => columns[step.column] = step.next,
            None => break,
        }
    }
    columns
}

/// One step of the search: one column taking its next shortening, or
/// being removed.
struct Step<'a> {
    column: usize,
    next: Column<'a>,
    score: Score,
    /// The fitted width of the row after the step.
    fitted_width: usize,
}

impl<'a> Step<'a> {
    fn new<const N: usize>(
        config: &ColumnSizingConfig<N>,
        columns: &[Column<'a>],
        column: usize,
        next: Column<'a>,
        score: Score,
    ) -> Self {
        let mut widths: Vec<usize> = columns.iter().map(Column::width).collect();
        widths[column] = next.width();
        Self {
            column,
            next,
            score,
            fitted_width: config.fitted_width(widths.into_iter()),
        }
    }
}

/// The step, among every column that has one, that loses least: the one
/// with the highest score, then the widest fitted width, then the lowest
/// column index. `None` when no column has a step.
fn least_losing_step<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    columns: &[Column<'a>],
) -> Option<Step<'a>> {
    (0..N)
        .filter_map(|column| step(config, columns, column))
        .max_by_key(|step| {
            (
                step.score,
                step.fitted_width,
                std::cmp::Reverse(step.column),
            )
        })
}

/// The step of `column`: removal when its policy refuses its next
/// shortening, else that shortening. A removal scores the policy's
/// threshold: removing gives the column up at that quality, so a column
/// is removed rather than another being shortened below the threshold.
///
/// A shortening never leaves a column 0 wide: only removal empties a
/// column, so a column that is never removed stays at least one
/// character wide. `None` when the column is removed already, or neither
/// shortens nor is removed.
fn step<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    columns: &[Column<'a>],
    column: usize,
) -> Option<Step<'a>> {
    let Column::Shown(cells) = &columns[column] else {
        return None;
    };
    let shortening = shorten_widest(cells);
    let offer = shortening.as_ref().map(|(_, score)| *score);
    match config.column_removal_policies[column].removal_instead_of(offer) {
        Some(score) => Some(Step::new(config, columns, column, Column::Removed, score)),
        None => shortening
            .filter(|(next, _)| widest(next) > 0)
            .map(|(next, score)| Step::new(config, columns, column, Column::Shown(next), score)),
    }
}

/// `cells` with the widest ones at their next shortening, and the lowest
/// score among those shortened. `None` when that leaves them as wide as
/// before.
fn shorten_widest<'a>(cells: &[Cell<'a>]) -> Option<(Vec<Cell<'a>>, Score)> {
    let width = widest(cells);
    let mut next = cells.to_vec();
    let score = next
        .iter_mut()
        .filter(|cell| cell.0.length >= width)
        .filter_map(|cell| {
            let shortened = cell.1.next_shorten_worse_than(cell.0.score)?;
            cell.0 = shortened;
            Some(shortened.score)
        })
        .min()?;
    (widest(&next) < width).then_some((next, score))
}

/// Shortens the cells of `rows` until each row fits `terminal_width`.
///
/// The fitted width counts `gap_size` between each two visible columns,
/// where a column is visible when its widest cell is above 0. The result
/// only reserves room for the gaps; it adds no gaps or padding. Callers
/// join the columns of a row with `gap_size` characters and skip a column
/// that is empty in every row.
///
/// A column with [`RemovalPolicy::BelowScore`] is removed, in every row,
/// rather than shortened below its threshold; a removed column is `""` in
/// every row and takes no gap. A column that can't shrink further is
/// kept. Shortening never empties a column: a column that is not removed
/// stays at least one character wide.
///
/// When no shortening fits, it returns the narrowest result it found,
/// which may be wider than `terminal_width`.
pub fn resize_columns<const N: usize>(
    config: ColumnSizingConfig<N>,
    rows: &[impl Row<N>],
) -> Vec<[String; N]> {
    let columns = shorten_columns(&config, create_full_size_columns(rows));
    (0..rows.len())
        .map(|row| std::array::from_fn(|column| columns[column].render(row)))
        .collect()
}

fn create_full_size_columns<const N: usize>(rows: &[impl Row<N>]) -> Vec<Column<'_>> {
    (0..N)
        .map(|column| {
            Column::Shown(
                rows.iter()
                    .map(|row| (row.get_cell(column).unshortened(), row.get_cell(column)))
                    .collect(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    mod removal_instead_of {
        use super::*;

        const THRESHOLD: RemovalPolicy = RemovalPolicy::BelowScore(Score::INFORMATIVE);

        #[test]
        fn never_keeps_a_column_whatever_its_offer() {
            assert_eq!(
                None,
                RemovalPolicy::Never.removal_instead_of(Some(Score::USELESS))
            );
            assert_eq!(None, RemovalPolicy::Never.removal_instead_of(None));
        }

        #[test]
        fn below_score_removes_at_the_threshold_when_the_offer_scores_below_it() {
            assert_eq!(
                Some(Score::INFORMATIVE),
                THRESHOLD.removal_instead_of(Some(Score::BASIC))
            );
        }

        #[test]
        fn below_score_keeps_a_column_whose_offer_scores_the_threshold() {
            assert_eq!(None, THRESHOLD.removal_instead_of(Some(Score::INFORMATIVE)));
        }

        #[test]
        fn below_score_keeps_a_column_whose_offer_scores_above_the_threshold() {
            assert_eq!(None, THRESHOLD.removal_instead_of(Some(Score::SUBSTANTIAL)));
        }

        #[test]
        fn below_score_keeps_a_column_that_cannot_shrink_further() {
            assert_eq!(None, THRESHOLD.removal_instead_of(None));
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
                let char_count = text.as_ref().chars().count(); // Fixed: use chars().count() instead of len()
                let score_f32: f32 = score.into(); // Use the proper conversion
                let new_len = (score_f32 * (char_count as f32)).trunc() as usize - 1;
                if new_len > 0 && new_len < char_count {
                    Some(ShortenResult {
                        length: new_len,
                        score: (((new_len * 2) as f32) / (char_count as f32)).into(),
                    })
                } else {
                    None
                }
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
                // Use enough depth to converge (need to remove ~21 chars in steps).
                let gap = 1;
                let resized = resize_columns(
                    ColumnSizingConfigBuilder::new()
                        .removal_policies([RemovalPolicy::Never, RemovalPolicy::Never])
                        .terminal_width(30)
                        .gap_size(gap)
                        .max_depth(50)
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
                        .max_depth(50)
                        .build(),
                    rows,
                )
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
                        .max_depth(50)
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
                // "abcd" would drop to 3/4, below SUBSTANTIAL; removing "abc",
                // whose next shortening is 2/3, scores SUBSTANTIAL.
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
                // "abcdefghij" drops to 9/10, above SUBSTANTIAL, where
                // removing "abc" scores.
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
                let resized = resize(
                    [
                        RemovalPolicy::BelowScore(Score::INFORMATIVE),
                        RemovalPolicy::Never,
                    ],
                    8 + 1 + 1,
                    &[row(["hello world", "a"])],
                );
                assert_eq!(vec![row(["hello wo", "a"])], resized);
                assert_eq!(
                    vec![row(["hello w", "a"])],
                    resize(
                        [
                            RemovalPolicy::BelowScore(Score::INFORMATIVE),
                            RemovalPolicy::Never,
                        ],
                        8 + 1 + 1 - 1,
                        &[row(["hello world", "a"])],
                    )
                );
                assert_eq!(
                    vec![row(["", "a"])],
                    resize(
                        [
                            RemovalPolicy::BelowScore(Score::INFORMATIVE),
                            RemovalPolicy::Never,
                        ],
                        8 + 1 + 1 - 2,
                        &[row(["hello world", "a"])],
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
                    .max_depth(50)
                    .build(),
                &[PathRow(PathColumn::new("/aaaa/bbbb/cccc"))],
            );

            // Offers run 14, 12, 11, 9, 8; balancing 15 down to 8 shrinks
            // a, b, c to 3, then to 2, then a to 1.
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
                    .max_depth(50)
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
                    .max_depth(50)
                    .build(),
                &[PathRow(PathColumn::new(path))],
            )
        }

        #[test]
        fn a_removed_path_is_empty_not_its_minimum() {
            // Offers run 14, 12, then 11, which scores below SUBSTANTIAL.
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
    }
}
