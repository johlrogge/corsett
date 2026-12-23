use super::FreeText;
use crate::{Score, Shorten, ShortenAlgorithm, ShortenResult};

const SEPARATOR: char = '/';

/// A file path, shortened with [`PathShortener`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathColumn {
    path: String,
}

impl PathColumn {
    /// Keeps the path as given.
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    /// Writes `home` as `~` when the path is `home` or lies under it.
    ///
    /// A `home` that is empty or `/` abbreviates nothing.
    ///
    /// ```
    /// use corsett::PathColumn;
    ///
    /// let path = PathColumn::with_home("/home/u/projects", "/home/u");
    /// assert_eq!(path.as_ref(), "~/projects");
    /// ```
    pub fn with_home(path: &str, home: &str) -> Self {
        let home = home.trim_end_matches(SEPARATOR);
        let under_home = path
            .strip_prefix(home)
            .filter(|rest| !home.is_empty() && (rest.is_empty() || rest.starts_with(SEPARATOR)));
        match under_home {
            Some(rest) => Self::new(format!("~{rest}")),
            None => Self::new(path),
        }
    }
}

impl AsRef<str> for PathColumn {
    fn as_ref(&self) -> &str {
        &self.path
    }
}

impl Shorten for PathColumn {
    type Algorithm = PathShortener;
}

/// Shortens a path by balancing its segment lengths, keeping every
/// segment at least one character long.
pub struct PathShortener;

impl PathShortener {
    fn segment_lengths(text: &str) -> Vec<usize> {
        text.split(SEPARATOR).map(|s| s.chars().count()).collect()
    }

    /// The length of the segments joined by separators.
    fn joined_len(lengths: &[usize]) -> usize {
        lengths.iter().sum::<usize>() + lengths.len().saturating_sub(1)
    }

    /// The shortest a path gets: one character per non-empty segment, plus
    /// the separators.
    fn min_len(text: &str) -> usize {
        let one_char_each: Vec<usize> = Self::segment_lengths(text)
            .into_iter()
            .map(|len| len.min(1))
            .collect();
        Self::joined_len(&one_char_each)
    }
}

impl ShortenAlgorithm for PathShortener {
    /// Offers FreeText's next length, but never less than [`Self::min_len`].
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        let text = text.as_ref();
        let original_len = text.chars().count();
        FreeText::next_shorten_worse_than(&text, score)
            .map(|result| result.len().max(Self::min_len(text)))
            .map(|len| ShortenResult::new(len, Score::from_fraction_floor(len, original_len)))
            .filter(|result| result.score() < score)
    }

    /// Shrinks the segment with the most left, one character at a time,
    /// until the path fits `to_length`.
    ///
    /// No segment shrinks below one character, so asked for less than the
    /// minimum (one character per non-empty segment, plus the separators),
    /// it returns the minimum, which is longer than `to_length`.
    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        let segments: Vec<&str> = text.as_ref().split(SEPARATOR).collect();
        let original = Self::segment_lengths(text.as_ref());
        let mut lengths = original.clone();

        while Self::joined_len(&lengths) > to_length {
            let roomiest = lengths
                .iter()
                .zip(&original)
                .enumerate()
                .filter(|(_, (len, _))| **len > 1)
                .map(|(i, (&len, &orig))| (i, Score::from_fraction_floor(len, orig)))
                .fold(None, |best: Option<(usize, Score)>, candidate| match best {
                    Some(b) if b.1 >= candidate.1 => Some(b),
                    _ => Some(candidate),
                });
            match roomiest {
                Some((i, _)) => lengths[i] -= 1,
                None => break,
            }
        }

        segments
            .iter()
            .zip(&lengths)
            .map(|(segment, &len)| segment.chars().take(len).collect::<String>())
            .collect::<Vec<_>>()
            .join(&SEPARATOR.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod with_home {
        use super::*;

        fn abbreviated(path: &str, home: &str) -> String {
            PathColumn::with_home(path, home).as_ref().to_owned()
        }

        #[test]
        fn home_itself_becomes_tilde() {
            assert_eq!("~", abbreviated("/home/u", "/home/u"));
        }

        #[test]
        fn path_under_home_starts_with_tilde() {
            assert_eq!("~/rest", abbreviated("/home/u/rest", "/home/u"));
            assert_eq!("~/x", abbreviated("/Users/j/x", "/Users/j"));
        }

        #[test]
        fn path_outside_home_is_unchanged() {
            assert_eq!("/var/log", abbreviated("/var/log", "/home/u"));
        }

        #[test]
        fn home_that_is_only_a_name_prefix_is_not_abbreviated() {
            assert_eq!("/home/user2/x", abbreviated("/home/user2/x", "/home/u"));
        }

        #[test]
        fn empty_home_abbreviates_nothing() {
            assert_eq!("/home/u/x", abbreviated("/home/u/x", ""));
        }

        #[test]
        fn root_home_abbreviates_nothing() {
            assert_eq!("/home/u/x", abbreviated("/home/u/x", "/"));
        }

        #[test]
        fn new_keeps_the_path_as_given() {
            assert_eq!("/home/u/x", PathColumn::new("/home/u/x").as_ref());
        }
    }

    mod path_shortener {
        use super::*;

        #[test]
        fn keeps_leading_separator() {
            assert_eq!(
                "/aa/bb/cc",
                PathShortener::do_shorten(&"/aaaa/bbbb/cccc", 9)
            );
        }

        #[test]
        fn keeps_trailing_separator() {
            assert_eq!("aa/bb/", PathShortener::do_shorten(&"aaaa/bbbb/", 6));
        }

        #[test]
        fn shrinks_the_segment_with_most_left_first() {
            assert_eq!(
                "~/proj/repos",
                PathShortener::do_shorten(&"~/projects/repository", 12)
            );
        }

        #[test]
        fn collapses_segments_to_one_character() {
            assert_eq!("~/p/m", PathShortener::do_shorten(&"~/projects/myrepo", 0));
        }

        #[test]
        fn leaves_a_path_that_fits() {
            assert_eq!("~/repo", PathShortener::do_shorten(&"~/repo", 100));
        }

        #[test]
        fn handles_multibyte_segments() {
            assert_eq!("/ca/日本", PathShortener::do_shorten(&"/café/日本語", 6));
        }

        /// Every length offered, walking the score down until none is left.
        fn offers(text: &str) -> Vec<ShortenResult> {
            std::iter::successors(
                PathShortener::next_shorten_worse_than(&text, Score::PERFECT),
                |last| PathShortener::next_shorten_worse_than(&text, last.score()),
            )
            .collect()
        }

        #[test]
        fn min_len_is_one_character_per_segment_plus_separators() {
            assert_eq!(6, PathShortener::min_len("/aaaa/bbbb/cccc"));
            assert_eq!(7, PathShortener::min_len("a/b/c/ddddddddd"));
            assert_eq!(1, PathShortener::min_len("/"));
            assert_eq!(0, PathShortener::min_len(""));
        }

        #[test]
        fn last_offer_is_the_minimum_and_none_is_below_it() {
            for text in [
                "/aaaa/bbbb/cccc",
                "a/b/c/ddddddddd",
                "~/projects/repository",
            ] {
                let lengths: Vec<usize> = offers(text).iter().map(|r| r.len()).collect();
                let min = PathShortener::min_len(text);
                assert_eq!(Some(&min), lengths.last(), "{text}: offers {lengths:?}");
                assert!(lengths.iter().all(|&len| len >= min), "{text}: {lengths:?}");
            }
        }

        #[test]
        fn results_score_strictly_below_the_given_score() {
            // "a/b/c/ddddddddd" ends on a length clamped up to its minimum.
            for text in [
                "/aaaa/bbbb/cccc",
                "a/b/c/ddddddddd",
                "~/projects/repository",
                "/a",
                "/",
                "日本/語",
            ] {
                let mut score = Score::PERFECT;
                for result in offers(text) {
                    assert!(
                        result.score() < score,
                        "{text}: {} is not below {score}",
                        result.score()
                    );
                    let shortened = PathShortener::do_shorten(&text, result.len());
                    assert_eq!(result.len(), shortened.chars().count(), "{text}");
                    score = result.score();
                }
            }
        }

        #[test]
        fn asked_for_less_than_the_minimum_returns_the_minimum() {
            assert_eq!("/a/b/c", PathShortener::do_shorten(&"/aaaa/bbbb/cccc", 2));
        }

        #[test]
        fn cannot_shorten_an_empty_path() {
            assert_eq!(
                None,
                PathShortener::next_shorten_worse_than(&"", Score::PERFECT)
            );
        }
    }
}
