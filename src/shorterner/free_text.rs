use crate::{Score, ScoreLevel, ShortenResult};

use super::ShortenAlgorithm;

struct FreeText();

impl ShortenAlgorithm for FreeText {
    fn shorten_more_than<T: AsRef<str>>(
        text: &T,
        score: crate::Score,
    ) -> Option<crate::ShortenResult> {
        let text_length = text.as_ref().len();
        let scored_length = text_length as f32 * f32::from(score);
        let scored_length = (scored_length as isize) - 1;

        let new_score: Score = (scored_length as f32 / text_length as f32).into();

        if scored_length >= 0 {
            Some(ShortenResult::new(scored_length as usize, new_score))
        } else {
            None
        }
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        text.as_ref()[0..to_length].to_string()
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
                FreeText::shorten_more_than(&STRING_TO_SHORTEN, ScoreLevel::Perfect.into());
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
                FreeText::shorten_more_than(&STRING_TO_SHORTEN, ScoreLevel::Minimal.into());
            assert_eq!(Some(ShortenResult::new(1, Score::new(0.1))), shortened);
        }
        #[test]
        fn can_shorten_10_chars_below_basic() {
            let shortened =
                FreeText::shorten_more_than(&STRING_TO_SHORTEN, ScoreLevel::Basic.into());
            assert_eq!(Some(ShortenResult::new(3, Score::new(0.3))), shortened);
            assert_eq!(
                FreeText::do_shorten(&STRING_TO_SHORTEN, shortened.unwrap().len()),
                "012".to_string()
            );
        }
    }
}
