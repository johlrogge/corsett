use crate::{Score, ShortenAny, ShortenResult};

/// When a column can be removed from display
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemovalPolicy {
    /// Column can never be removed
    Never,
    /// Column can be removed if its score falls below threshold
    BelowScore(Score),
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

type Column<'a> = Vec<(ShortenResult, &'a dyn ShortenAny)>;
type Columns<'a> = Vec<Column<'a>>;

fn shorten_columns<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    remaining: usize,
    columns: &[Column<'a>],
) -> Columns<'a> {
    let widest: [ShortenResult; N] = std::array::from_fn(|index| widest_cell(&columns[index]));
    if remaining == 0
        || config.fitted_width(widest.iter().map(|cell| cell.length)) <= config.terminal_width
    {
        return columns.to_vec();
    }
    let beam = create_beam(N.min(3), &widest);
    match least_losing_step(config, &widest, beam, columns) {
        Some(step) => shorten_columns(config, remaining - 1, &step.columns),
        None => columns.to_vec(),
    }
}

/// The widest cell of `column`; a column without cells is 0 wide.
fn widest_cell(column: &Column) -> ShortenResult {
    column
        .iter()
        .map(|cell| cell.0)
        .max_by_key(|cell| cell.length)
        .unwrap_or(ShortenResult::new(0, Score::USELESS))
}

/// One step of the search: one column whose widest cells have taken
/// their next shortening.
struct Step<'a> {
    column: usize,
    columns: Columns<'a>,
    /// The lowest score among the cells the step shortened.
    score: Score,
    fitted_width: usize,
}

/// The step, among the columns in `beam`, that loses least: the one with
/// the highest score, then the widest fitted width, then the lowest column
/// index. `None` when no column in the beam gets narrower.
fn least_losing_step<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    widest: &[ShortenResult; N],
    beam: Vec<usize>,
    columns: &[Column<'a>],
) -> Option<Step<'a>> {
    beam.into_iter()
        .filter_map(|column| step(config, widest[column].length, column, columns))
        .max_by_key(|step| {
            (
                step.score,
                step.fitted_width,
                std::cmp::Reverse(step.column),
            )
        })
}

/// Shortens the cells of `column` that are `width` wide to their next
/// shortening. `None` when that leaves the column as wide as before.
fn step<'a, const N: usize>(
    config: &ColumnSizingConfig<N>,
    width: usize,
    column: usize,
    columns: &[Column<'a>],
) -> Option<Step<'a>> {
    let mut next = columns.to_vec();
    let score = next[column]
        .iter_mut()
        .filter(|cell| cell.0.length >= width)
        .filter_map(|cell| {
            let shortened = cell.1.next_shorten_worse_than(cell.0.score)?;
            cell.0 = shortened;
            Some(shortened.score)
        })
        .min()?;
    (widest_cell(&next[column]).length < width).then(|| Step {
        column,
        fitted_width: config.fitted_width(next.iter().map(|cells| widest_cell(cells).length)),
        columns: next,
        score,
    })
}

/// The columns to try shortening next: the `beam_width` distinct columns
/// whose widest cells score highest, longer first on equal scores, then in
/// column order.
fn create_beam(beam_width: usize, widest: &[ShortenResult]) -> Vec<usize> {
    let mut beam: Vec<usize> = (0..widest.len()).collect();
    beam.sort_by_key(|index| std::cmp::Reverse((widest[*index].score, widest[*index].length)));
    beam.truncate(beam_width);
    beam
}

/// Shortens the cells of `rows` until each row fits `terminal_width`.
///
/// The fitted width counts `gap_size` between each two visible columns,
/// where a column is visible when its widest cell is above 0. The result
/// only reserves room for the gaps; it adds no gaps or padding. Callers
/// join the columns of a row with `gap_size` characters and skip a column
/// that is empty in every row.
///
/// When no shortening fits, it returns the narrowest result it found,
/// which may be wider than `terminal_width`.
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
            let column: &Vec<(ShortenResult, &dyn ShortenAny)> =
                shortened_columns.get(column_index).unwrap();
            let (ShortenResult { length, score: _ }, shortener) = column.get(row_index).unwrap();
            row.push(shortener.do_shorten(*length));
        }

        result.push(row.try_into().unwrap())
    }

    result
}

fn create_full_size_columns<const N: usize>(rows: &[impl Row<N>]) -> Columns<'_> {
    let mut columns: Columns = vec![];

    for column in 0..N {
        let mut unshortened_column: Vec<(ShortenResult, &dyn ShortenAny)> = Vec::with_capacity(N);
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

        #[test]
        fn holds_distinct_columns_when_scores_differ() {
            let beam = create_beam(
                2,
                &[
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                ],
            );
            assert_eq!(vec![0, 1], beam);
        }

        #[test]
        fn holds_distinct_columns_when_a_later_column_scores_higher() {
            let beam = create_beam(
                3,
                &[
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                    ShortenResult::new(8, Score::PERFECT),
                    ShortenResult::new(8, Score::SUBSTANTIAL),
                ],
            );
            assert_eq!(vec![1, 0, 2], beam);
        }

        #[test]
        fn is_no_wider_than_the_columns() {
            let beam = create_beam(3, &[ShortenResult::new(8, Score::PERFECT)]);
            assert_eq!(vec![0], beam);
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
                // while both columns are visible. The column that loses least
                // is shortened, column 0 on ties, so they take turns from
                // (5, 5) to (0, 1); then column 0 takes no gap and fits.
                assert_eq!(
                    vec![[String::new(), "W".to_owned()]],
                    resize(usize::MAX, 80, &hello_world())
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
    }
}
