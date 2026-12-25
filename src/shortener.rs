use std::marker::PhantomData;

use crate::{Score, ShortenAlgorithm, ShortenResult};

mod ellipsis;
mod free_text;
mod path;
mod with_icon;

pub use ellipsis::{LeftEllipsis, RightEllipsis};
pub use free_text::FreeText;
pub use path::{PathColumn, PathShortener};
pub use with_icon::WithIcon;

pub struct MinLength<A: ShortenAlgorithm, const MIN: usize>(PhantomData<A>);

impl<A, const MIN: usize> ShortenAlgorithm for MinLength<A, MIN>
where
    A: ShortenAlgorithm,
{
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        match A::next_shorten_worse_than(text, score) {
            Some(result) if result.len() <= MIN => None,
            v => v,
        }
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        A::do_shorten(text, to_length)
    }
}

#[cfg(test)]
mod tests {
    use crate::ScoreLevel;

    use super::{FreeText, MinLength, ShortenAlgorithm};

    type FreeMin5 = MinLength<FreeText, 5>;
    #[test]
    fn cannot_shorten_a_string_shorter_than_min() {
        let result = FreeMin5::next_shorten_worse_than(&"1234", ScoreLevel::Substantial.into());
        assert_eq!(None, result);
    }
}

/// The `next_shorten_worse_than` contract, checked for every built-in over
/// every score from 0 to 10000.
#[cfg(test)]
mod contract {
    use super::*;

    const LONG: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
                        eiusmod tempor incididunt ut labore et dolore magna aliqua";

    const TEXTS: [&str; 7] = [
        "",
        "a",
        "ab",
        "short",
        "🦀é/ü",
        "/home/someone/projects/corsett/src/lib",
        LONG,
    ];

    /// Asserts the contract of `A` on every sample text: results score below
    /// `t`, are monotone in `t`, and a longer result never scores lower.
    ///
    /// "Best" is checked only against the offers `A` makes at some `t`: no
    /// offer scoring below `t` is longer than the result at `t`. A shortening
    /// `A` never offers at all is out of reach of this check.
    fn assert_contract<A: ShortenAlgorithm>() {
        for text in TEXTS {
            let results: Vec<Option<ShortenResult>> = (0..=Score::PERFECT.as_basis_points())
                .map(|t| A::next_shorten_worse_than(&text, Score::from_basis_points(t)))
                .collect();

            for (t, result) in results.iter().enumerate() {
                if let Some(result) = result {
                    assert!(
                        usize::from(result.score().as_basis_points()) < t,
                        "{text:?} at {t}: {result:?} does not score below it"
                    );
                }
            }

            for (t, pair) in results.windows(2).enumerate() {
                let lower = pair[0].map(|r| r.score());
                let higher = pair[1].map(|r| r.score());
                assert!(
                    higher >= lower,
                    "{text:?}: {:?} at {} scores below {:?} at {t}",
                    pair[1],
                    t + 1,
                    pair[0]
                );
            }

            // The best below t: no result it offers at any score is longer
            // and still scores below t.
            let mut longest_by_score = vec![None::<usize>; results.len()];
            for result in results.iter().flatten() {
                let slot = &mut longest_by_score[usize::from(result.score().as_basis_points())];
                *slot = (*slot).max(Some(result.len()));
            }
            let mut longest_below = None;
            for (t, result) in results.iter().enumerate() {
                assert!(
                    result.map(|r| r.len()) >= longest_below,
                    "{text:?} at {t}: {result:?} is not the longest offer below, {longest_below:?}"
                );
                longest_below = longest_below.max(longest_by_score[t]);
            }

            let mut results: Vec<ShortenResult> = results.into_iter().flatten().collect();
            results.sort_by_key(|r| r.score());
            let mut longest_lower: Option<ShortenResult> = None;
            for group in results.chunk_by(|a, b| a.score() == b.score()) {
                for result in group {
                    assert!(
                        longest_lower.is_none_or(|lower| result.len() >= lower.len()),
                        "{text:?}: {result:?} is shorter than {longest_lower:?}, which scores lower"
                    );
                }
                longest_lower = longest_lower
                    .into_iter()
                    .chain(group.iter().copied())
                    .max_by_key(|r| r.len());
            }
        }
    }

    #[test]
    fn free_text() {
        assert_contract::<FreeText>();
    }

    #[test]
    fn path_shortener() {
        assert_contract::<PathShortener>();
    }

    #[test]
    fn min_length() {
        assert_contract::<MinLength<FreeText, 3>>();
    }

    #[test]
    fn right_ellipsis() {
        assert_contract::<RightEllipsis<'…', FreeText>>();
    }

    #[test]
    fn left_ellipsis() {
        assert_contract::<LeftEllipsis<'…', FreeText>>();
    }

    #[test]
    fn right_ellipsis_over_path_shortener() {
        assert_contract::<RightEllipsis<'…', PathShortener>>();
    }

    #[test]
    fn with_icon_over_left_ellipsis_over_path_shortener() {
        assert_contract::<WithIcon<LeftEllipsis<'…', PathShortener>, '📁', 4000>>();
    }

    #[test]
    fn with_icon_over_right_ellipsis() {
        assert_contract::<WithIcon<RightEllipsis<'…', FreeText>, '!', 2000>>();
    }

    #[test]
    fn with_icon_over_free_text() {
        assert_contract::<WithIcon<FreeText, '!', 4000>>();
    }

    #[test]
    fn with_icon_over_path_shortener() {
        assert_contract::<WithIcon<PathShortener, '📁', 6000>>();
    }

    #[test]
    fn with_icon_over_min_length() {
        assert_contract::<WithIcon<MinLength<FreeText, 10>, '!', 2000>>();
    }
}
