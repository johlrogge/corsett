use crate::{Score, ShortenResult};

use super::ShortenAlgorithm;

pub struct FreeText();

impl ShortenAlgorithm for FreeText {
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        let text_length = text.as_ref().chars().count();
        // The length the threshold allows, rounded up; one fewer, scored
        // rounding down, is the longest length strictly below `score`. In
        // u128, so no text length overflows; the result is at most
        // `text_length`, so it fits back in a usize.
        let allowed = (text_length as u128 * u128::from(score.as_basis_points()))
            .div_ceil(u128::from(Score::PERFECT.as_basis_points())) as usize;
        let shortened_length = allowed.checked_sub(1)?;
        Some(ShortenResult::new(
            shortened_length,
            Score::from_fraction_floor(shortened_length, text_length),
        ))
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        text.as_ref().chars().take(to_length).collect()
    }
}

#[cfg(test)]
pub mod tests {
    use crate::ScoreLevel;

    use super::*;
    mod empty_string {
        use super::*;
        const STRING_TO_SHORTEN: &str = "";
        #[test]
        fn cannot_shorten_empty_string() {
            let not_shortened =
                FreeText::next_shorten_worse_than(&STRING_TO_SHORTEN, ScoreLevel::Perfect.into());
            assert_eq!(None, not_shortened);
        }
    }
    mod ten_chars {

        use crate::{Score, ShortenResult};

        use super::*;
        const STRING_TO_SHORTEN: &str = "0123456789";
        #[test]
        fn can_shorten_10_chars_below_minimal() {
            let shortened =
                FreeText::next_shorten_worse_than(&STRING_TO_SHORTEN, ScoreLevel::Minimal.into());
            assert_eq!(Some(ShortenResult::new(1, Score::from_f32(0.1))), shortened);
        }
        #[test]
        fn can_shorten_10_chars_below_basic() {
            let shortened =
                FreeText::next_shorten_worse_than(&STRING_TO_SHORTEN, ScoreLevel::Basic.into());
            assert_eq!(Some(ShortenResult::new(3, Score::from_f32(0.3))), shortened);
            assert_eq!(
                FreeText::do_shorten(&STRING_TO_SHORTEN, shortened.unwrap().len()),
                "012".to_string()
            );
        }
    }

    mod contract {
        use super::*;

        #[test]
        fn returned_result_scores_strictly_below_threshold_and_is_shorter() {
            let long_text = "x".repeat(30_000);
            let texts = [
                "a",
                "ab",
                "0123456789",
                "Hello 👋 World",
                "混合 text 测试",
                long_text.as_str(),
            ];
            for text in texts {
                let input_len = text.chars().count();
                let mut returned = 0;
                for basis_points in (0..=10_000).step_by(50) {
                    let score = Score::from_basis_points(basis_points);
                    if let Some(result) = FreeText::next_shorten_worse_than(&text, score) {
                        returned += 1;
                        assert!(
                            result.score() < score,
                            "score {} not below {} for {:?}",
                            result.score(),
                            score,
                            text
                        );
                        assert!(
                            result.len() < input_len,
                            "length {} not below {} for {:?} at {}",
                            result.len(),
                            input_len,
                            text,
                            score
                        );
                    }
                }
                assert!(returned > 0, "no shortening returned for {:?}", text);
            }
        }

        #[test]
        fn long_text_at_half_scores_below_half() {
            let text = "x".repeat(30_000);
            let threshold = Score::from_basis_points(5000);
            let result = FreeText::next_shorten_worse_than(&text, threshold).unwrap();
            assert_eq!(result.len(), 14_999);
            assert!(result.score() < threshold);
        }
    }

    mod utf8_safety {
        use super::*;

        #[test]
        fn handles_emoji_correctly() {
            let text = "Hello 👋 World";
            // Text has 13 characters (not 15 bytes)

            // Test shorten_more_than
            let result = FreeText::next_shorten_worse_than(&text, Score::from_f32(0.5)).unwrap();
            assert_eq!(result.len(), 6); // ceil(13 * 0.5) - 1 = 6

            // Test do_shorten - should not panic
            let shortened = FreeText::do_shorten(&text, 7);
            assert_eq!(shortened, "Hello 👋");
            assert_eq!(shortened.chars().count(), 7);
        }

        #[test]
        fn handles_accented_characters() {
            let text = "Café au lait";

            // Should handle the é correctly
            let shortened = FreeText::do_shorten(&text, 4);
            assert_eq!(shortened, "Café");
            assert_eq!(shortened.chars().count(), 4);
        }

        #[test]
        fn handles_chinese_characters() {
            let text = "你好世界 Hello";

            let result = FreeText::next_shorten_worse_than(&text, Score::from_f32(0.5)).unwrap();
            let shortened = FreeText::do_shorten(&text, result.len());
            assert_eq!(shortened.chars().count(), result.len());
        }

        #[test]
        fn handles_mixed_utf8() {
            let test_cases = vec![
                ("🎉🎊🎈", 2, "🎉🎊"),
                ("abc😀def", 4, "abc😀"),
                // Note: Flag emojis like 🇺🇸 are composed of 2 Unicode scalar values each
                ("🇺🇸🇬🇧🇯🇵", 2, "🇺🇸"), // Takes 2 chars = 1 flag
                ("é́é̀ê̂", 2, "é́"),     // Combining characters
            ];

            for (input, length, expected) in test_cases {
                let shortened = FreeText::do_shorten(&input, length);
                assert_eq!(
                    shortened, expected,
                    "Failed for input '{}' with length {}",
                    input, length
                );
                assert_eq!(shortened.chars().count(), length);
            }
        }

        #[test]
        fn no_panic_on_various_lengths() {
            let tricky_strings = vec![
                "Hello 👋 World! 🌍",
                "Café ☕ très bon",
                "🎉🎊🎈🎁🎀",
                "你好世界",
                "مرحبا بالعالم", // Arabic
                "🏳️‍🌈🏳️‍⚧️",          // Complex emoji
            ];

            for text in tricky_strings {
                let char_count = text.chars().count();

                // Test that do_shorten doesn't panic for any length
                for i in 0..char_count + 5 {
                    let shortened = FreeText::do_shorten(&text, i);
                    assert!(shortened.chars().count() <= i);
                    assert!(shortened.chars().count() <= char_count);
                }
            }
        }

        #[test]
        fn flag_emoji_char_count() {
            // This test documents that flag emojis are composed of multiple chars
            assert_eq!("🇺🇸".chars().count(), 2); // Each flag = 2 regional indicator symbols
            assert_eq!("🇺🇸🇬🇧".chars().count(), 4); // 2 flags = 4 chars
            assert_eq!("🇺🇸🇬🇧🇯🇵".chars().count(), 6); // 3 flags = 6 chars
        }

        #[test]
        fn shorten_more_than_calculates_correctly_for_utf8() {
            let text = "Hello 👋 World"; // 13 characters

            // Test various scores
            let test_cases = vec![
                (Score::from_f32(0.9), Some(11)), // ceil(13 * 0.9) - 1 = 11
                (Score::from_f32(0.5), Some(6)),  // ceil(13 * 0.5) - 1 = 6
                (Score::from_f32(0.3), Some(3)),  // ceil(13 * 0.3) - 1 = 3
                (Score::from_f32(0.1), Some(1)),  // ceil(13 * 0.1) - 1 = 1
                (Score::from_f32(0.07), Some(0)), // ceil(13 * 0.07) - 1 = 0
                (Score::USELESS, None),           // ceil(0) - 1 = -1 (returns None)
            ];

            for (score, expected_len) in test_cases {
                let result = FreeText::next_shorten_worse_than(&text, score);
                match expected_len {
                    None => assert_eq!(result, None, "Expected None for score {}", score),
                    Some(len) => {
                        assert!(result.is_some(), "Expected Some for score {}", score);
                        assert_eq!(
                            result.unwrap().len(),
                            len,
                            "Wrong length for score {}",
                            score
                        );
                    }
                }
            }
        }

        #[test]
        fn empty_string_edge_cases() {
            // Empty string tests
            assert_eq!(FreeText::do_shorten(&"", 0), "");
            assert_eq!(FreeText::do_shorten(&"", 10), "");
            assert_eq!(FreeText::next_shorten_worse_than(&"", Score::PERFECT), None);
        }

        #[test]
        fn consistency_between_methods() {
            let test_strings = vec![
                "Simple ASCII",
                "Café français",
                "Emoji 😀 test 🎉",
                "混合 text 测试",
            ];

            for text in test_strings {
                for score_value in [0.2, 0.4, 0.6, 0.8] {
                    let score = Score::from_f32(score_value);

                    if let Some(result) = FreeText::next_shorten_worse_than(&text, score) {
                        let shortened = FreeText::do_shorten(&text, result.len());

                        // Verify the shortened text has the expected character count
                        assert_eq!(shortened.chars().count(), result.len());

                        // Verify the shortened text is a prefix of the original
                        // (unless it's empty, which is also valid)
                        if !shortened.is_empty() {
                            assert!(text.starts_with(&shortened));
                        }
                    }
                }
            }
        }
    }
}
