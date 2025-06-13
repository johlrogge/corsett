use std::marker::PhantomData;

use crate::{Score, ShortenAlgorithm, ShortenResult};

/// A decorator that adds a right ellipsis (…) to shortened text when not perfect quality.
///
/// The ellipsis is only added when:
/// - The score is not perfect (< 1.0)
/// - The resulting length would be > 1 character
///
/// When adding an ellipsis, the underlying algorithm is asked to shorten to
/// (target_length - 1) to make room for the ellipsis character.
pub struct RightEllipsis<A: ShortenAlgorithm> {
    _algorithm: PhantomData<A>,
}

impl<A: ShortenAlgorithm> ShortenAlgorithm for RightEllipsis<A> {
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        // If the underlying algorithm can't shorten, we can't either
        A::next_shorten_worse_than(text, score).map(|result| {
            // Just add +1 to the length for the ellipsis
            // (The score stays the same since information content is unchanged)
            ShortenResult::new(result.len() + 1, result.score())
        })
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        if to_length <= 1 {
            // No room for ellipsis, just use underlying algorithm
            A::do_shorten(text, to_length)
        } else {
            // Reserve 1 character for ellipsis, shorten the rest
            let shortened = A::do_shorten(text, to_length - 1);

            // Only add ellipsis if we actually shortened something
            if shortened.chars().count() < text.as_ref().chars().count() {
                format!("{}…", shortened)
            } else {
                // We didn't actually shorten, so return as-is
                shortened
            }
        }
    }
}

/// A decorator that adds a left ellipsis (…) to shortened text when not perfect quality.
///
/// The ellipsis is only added when:
/// - The score is not perfect (< 1.0)  
/// - The resulting length would be > 1 character
///
/// When adding an ellipsis, the underlying algorithm is asked to shorten to
/// (target_length - 1) to make room for the ellipsis character.
pub struct LeftEllipsis<A: ShortenAlgorithm> {
    _algorithm: PhantomData<A>,
}

impl<A: ShortenAlgorithm> ShortenAlgorithm for LeftEllipsis<A> {
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        // If the underlying algorithm can't shorten, we can't either
        A::next_shorten_worse_than(text, score).map(|result| {
            // Just add +1 to the length for the ellipsis
            // (The score stays the same since information content is unchanged)
            ShortenResult::new(result.len() + 1, result.score())
        })
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        if to_length <= 1 {
            // No room for ellipsis, just use underlying algorithm
            A::do_shorten(text, to_length)
        } else if text.as_ref().len() == to_length {
            text.as_ref().to_string()
        } else {
            // Reserve 1 character for ellipsis, shorten the rest
            let shortened = A::do_shorten(text, to_length - 1);

            // Only add ellipsis if we actually shortened something
            if shortened.chars().count() < text.as_ref().chars().count() {
                format!("…{}", shortened)
            } else {
                // We didn't actually shorten, so return as-is
                shortened
            }
        }
    }
}
#[cfg(test)]
mod ellipsis_tests {
    use super::*;
    use crate::shortener::FreeText;

    // Type aliases for easier testing
    type RightEllipsisFree = RightEllipsis<FreeText>;
    type LeftEllipsisFree = LeftEllipsis<FreeText>;

    mod right_ellipsis_tests {
        use super::*;

        #[test]
        fn adds_ellipsis_when_shortened() {
            let text = "Hello world"; // 11 chars

            // Test shortening to 6 chars (should become "Hello…")
            let shortened = RightEllipsisFree::do_shorten(&text, 6);
            assert_eq!(shortened, "Hello…");
            assert_eq!(shortened.chars().count(), 6);
        }

        #[test]
        fn no_ellipsis_for_length_1() {
            let text = "Hello world";

            // Length 1 should not add ellipsis
            let shortened = RightEllipsisFree::do_shorten(&text, 1);
            assert_eq!(shortened, "H");
            assert!(!shortened.contains("…"));
        }

        #[test]
        fn can_shorten_down_to_one_char_of_underlying() {
            let text = "Hello"; // 5 chars

            // FreeText might be able to shorten to 1 char with some low score
            if let Some(underlying_result) =
                FreeText::next_shorten_worse_than(&text, Score::MINIMAL)
            {
                // Our ellipsis version should offer length + 1
                let ellipsis_result =
                    RightEllipsisFree::next_shorten_worse_than(&text, Score::MINIMAL);
                assert!(ellipsis_result.is_some());

                let ellipsis_result = ellipsis_result.unwrap();
                assert_eq!(ellipsis_result.len(), underlying_result.len() + 1);
                assert_eq!(ellipsis_result.score(), underlying_result.score());

                // Test the actual shortening
                let shortened = RightEllipsisFree::do_shorten(&text, ellipsis_result.len());
                assert_eq!(shortened.chars().count(), ellipsis_result.len());
            }
        }
    }

    mod left_ellipsis_tests {
        use super::*;

        #[test]
        fn perfect_score_no_ellipsis() {
            let text = "Hello world";

            // When do_shorten is called with full length, no ellipsis
            let shortened = LeftEllipsisFree::do_shorten(&text, text.chars().count());
            assert_eq!(shortened, "Hello world");
            assert!(!shortened.contains("…"));
        }

        #[test]
        fn adds_ellipsis_when_shortened() {
            let text = "Hello world"; // 11 chars

            // Test shortening to 6 chars
            // FreeText will take first 5 chars: "Hello"
            // LeftEllipsis adds "…" to the left: "…Hello"
            let shortened = LeftEllipsisFree::do_shorten(&text, 6);
            assert_eq!(shortened, "…Hello");
            assert_eq!(shortened.chars().count(), 6);
        }

        #[test]
        fn no_ellipsis_for_length_1() {
            let text = "Hello world";

            // Length 1 should not add ellipsis - just use underlying FreeText
            // FreeText takes first 1 char: "H"
            let shortened = LeftEllipsisFree::do_shorten(&text, 1);
            assert_eq!(shortened, "H");
            assert!(!shortened.contains("…"));
        }

        #[test]
        fn uses_underlying_algorithm_correctly() {
            let text = "Hello beautiful world"; // 22 chars

            // Shortening to 10 should:
            // 1. Ask FreeText to shorten to 9 chars: "Hello bea"
            // 2. Add ellipsis to left: "…Hello bea"
            let shortened = LeftEllipsisFree::do_shorten(&text, 10);
            assert_eq!(shortened, "…Hello bea");
            assert_eq!(shortened.chars().count(), 10);
            assert!(shortened.starts_with("…"));
        }
    }

    mod unicode_safety_tests {
        use super::*;

        #[test]
        fn handles_emoji_in_right_ellipsis() {
            let text = "Hello 👋 world 🌍";

            let shortened = RightEllipsisFree::do_shorten(&text, 8);
            assert!(shortened.ends_with("…"));
            assert_eq!(shortened.chars().count(), 8);
        }

        #[test]
        fn handles_emoji_in_left_ellipsis() {
            let text = "Hello 👋 world 🌍";

            let shortened = LeftEllipsisFree::do_shorten(&text, 8);
            assert!(shortened.starts_with("…"));
            assert_eq!(shortened.chars().count(), 8);
        }
    }
}
