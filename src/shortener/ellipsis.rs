use std::marker::PhantomData;

use crate::{Score, ShortenAlgorithm, ShortenResult};

/// a formatter that writes an ellipsis character
pub trait EllipsisFormatter {
    fn format(shortened_string: &str) -> String;
}

/// A decorator that adds an ellipsis (…) to shortened text when not perfect quality.
///
/// The ellipsis is only added when:
/// - The score is not perfect (< 1.0)
/// - The resulting length would be > 1 character
///
/// When adding an ellipsis, the underlying algorithm is asked to shorten to
/// (target_length - 1) to make room for the ellipsis character.
/// The EllipsisFormatter modifies the text of to insert or append the ellipsis.
pub struct Ellipsis<A: ShortenAlgorithm, W: EllipsisFormatter>(PhantomData<A>, PhantomData<W>);

/// A formatter that inserts the char E to the left of the text
pub struct Left<const E: char>();

/// A formatter that inserts the char E to the right of the text
pub struct Right<const E: char>();

impl<const E: char> EllipsisFormatter for Left<E> {
    fn format(shortened_string: &str) -> String {
        format!("{}{}", E, shortened_string)
    }
}

impl<const E: char> EllipsisFormatter for Right<E> {
    fn format(shortened_string: &str) -> String {
        format!("{}{}", shortened_string, E)
    }
}

/// An Ellipsis configured with ellipsis to the right
///
/// ```
/// use corsett::shortener::{FreeText, RightEllipsis};
/// use corsett::ShortenAlgorithm;
///
/// type RightEllipsisFree = RightEllipsis<'…', FreeText>;
/// assert_eq!("to_the_ri…".to_string(), RightEllipsisFree::do_shorten(&"to_the_right", 10));
/// ```
pub type RightEllipsis<const E: char, A> = Ellipsis<A, Right<E>>;

/// An Ellipsis configured with ellipsis to the left
///
/// ```
/// use corsett::shortener::{FreeText, LeftEllipsis};
/// use corsett::ShortenAlgorithm;
///
/// type LeftEllipsisFree = LeftEllipsis<'…', FreeText>;
/// assert_eq!("…to_the_le".to_string(), LeftEllipsisFree::do_shorten(&"to_the_left", 10));
/// ```
pub type LeftEllipsis<const E: char, A> = Ellipsis<A, Left<E>>;

impl<A: ShortenAlgorithm, W: EllipsisFormatter> ShortenAlgorithm for Ellipsis<A, W> {
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        let original_len = text.as_ref().chars().count();
        let mut current_score = score;
        loop {
            match A::next_shorten_worse_than(text, current_score) {
                None => return None,
                Some(result) => {
                    let ellipsis_len = result.len() + 1;
                    if ellipsis_len < original_len {
                        return Some(ShortenResult::new(ellipsis_len, result.score()));
                    }
                    // The +1 for ellipsis negated the shortening — ask for deeper cut
                    current_score = result.score();
                }
            }
        }
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        let original_len = text.as_ref().chars().count();

        // If target length >= original, no shortening needed
        if to_length >= original_len {
            return text.as_ref().to_string();
        }

        if to_length <= 1 {
            // No room for ellipsis, just use underlying algorithm
            A::do_shorten(text, to_length)
        } else {
            // Reserve 1 character for ellipsis, shorten the rest
            let shortened = A::do_shorten(text, to_length - 1);
            W::format(&shortened)
        }
    }
}

#[cfg(test)]
mod formatter_tests {
    use crate::shortener::ellipsis::{EllipsisFormatter, Left, Right};

    #[test]
    fn left_ellipsis() {
        assert_eq!("…left".to_string(), Left::<'…'>::format("left"));
    }
    #[test]
    fn right_ellipsis() {
        assert_eq!("right…".to_string(), Right::<'…'>::format("right"));
    }
}

#[cfg(test)]
mod ellipsis_tests {
    use super::*;
    use crate::shortener::FreeText;

    // Type aliases for easier testing
    type RightEllipsisFree = RightEllipsis<'…', FreeText>;
    type LeftEllipsisFree = LeftEllipsis<'…', FreeText>;

    mod right_ellipsis_tests {
        use super::*;

        #[test]
        fn next_shorten_worse_than_returns_shorter_length() {
            // For an 11-char string, the first proposal from RightEllipsis should
            // actually be shorter than 11 chars. Previously, FreeText proposed 10,
            // Ellipsis added +1 = 11 (same as original), causing beam search to stall.
            let text = "hello world"; // 11 chars
            let result = RightEllipsisFree::next_shorten_worse_than(&text, Score::PERFECT);
            assert!(result.is_some(), "Should be able to shorten 11-char text");
            let result = result.unwrap();
            assert!(
                result.len() < text.chars().count(),
                "Ellipsis result length {} should be less than original length {}",
                result.len(),
                text.chars().count()
            );
        }

        #[test]
        fn next_shorten_worse_than_never_returns_same_or_greater_length() {
            // For various text lengths, the proposed shortening must always be
            // strictly shorter than the original text.
            let texts = vec![
                "hi",                                 // 2 chars
                "hello",                              // 5 chars
                "hello world",                        // 11 chars
                "a longer piece of text for testing", // 34 chars
            ];
            for text in texts {
                let original_len = text.chars().count();
                if let Some(result) =
                    RightEllipsisFree::next_shorten_worse_than(&text, Score::PERFECT)
                {
                    assert!(
                        result.len() < original_len,
                        "For '{}' (len {}): proposed len {} is not shorter",
                        text,
                        original_len,
                        result.len()
                    );
                }
            }
        }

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
