// Add this after the MinLength implementation in shortener.rs

use std::marker::PhantomData;

use crate::{Score, ShortenAlgorithm, ShortenResult};

/// A decorator that adds an icon fallback to any shortening algorithm.
/// When the text would be shortened to or below the threshold score,
/// it returns just the icon instead.
pub struct WithIcon<A: ShortenAlgorithm, const ICON: char, const THRESHOLD: u16> {
    _algorithm: PhantomData<A>,
}

impl<A: ShortenAlgorithm, const ICON: char, const THRESHOLD: u16> WithIcon<A, ICON, THRESHOLD> {
    const ICON_RESULT: ShortenResult = ShortenResult {
        length: 1,
        score: Score::USELESS,
    };

    fn threshold() -> Score {
        Score::from_basis_points(THRESHOLD)
    }

    /// The underlying result for `score`, if it scores above `THRESHOLD`.
    fn above_threshold<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        A::next_shorten_worse_than(text, score)
            .filter(|result| result.score().is_better_than(&Self::threshold()))
    }

    /// Whether the icon is shorter than `text`, so worth offering.
    fn icon_shortens<T: AsRef<str>>(text: &T) -> bool {
        text.as_ref().chars().nth(Self::ICON_RESULT.len()).is_some()
    }

    /// The shortest underlying result above `THRESHOLD`: a binary search for
    /// the lowest score that still gets one, which the contract makes valid.
    fn shortest_above_threshold<T: AsRef<str>>(text: &T) -> Option<ShortenResult> {
        let (mut low, mut high) = (
            THRESHOLD.saturating_add(1),
            Score::PERFECT.as_basis_points(),
        );
        let mut found = None;
        while low <= high {
            let mid = low + (high - low) / 2;
            match Self::above_threshold(text, Score::from_basis_points(mid)) {
                Some(result) => {
                    found = Some(result);
                    high = mid - 1;
                }
                None => low = mid + 1,
            }
        }
        found
    }
}

impl<A: ShortenAlgorithm, const ICON: char, const THRESHOLD: u16> ShortenAlgorithm
    for WithIcon<A, ICON, THRESHOLD>
{
    /// The underlying result while it scores above `THRESHOLD`, else the
    /// icon. The icon scores USELESS, so it is offered only above that, and
    /// only for text longer than the icon.
    fn next_shorten_worse_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult> {
        let icon = Self::ICON_RESULT;
        Self::above_threshold(text, score)
            .or_else(|| (Self::icon_shortens(text) && icon.score() < score).then_some(icon))
    }

    /// The icon for the icon's own offer; otherwise the text, shortened by
    /// the underlying algorithm when it doesn't fit.
    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        let is_icon_offer = to_length == Self::ICON_RESULT.len()
            && Self::icon_shortens(text)
            && Self::shortest_above_threshold(text).is_none_or(|r| r.len() != to_length);
        if is_icon_offer {
            ICON.to_string()
        } else if text.as_ref().chars().nth(to_length).is_none() {
            text.as_ref().to_string()
        } else {
            A::do_shorten(text, to_length)
        }
    }
}

#[cfg(test)]
mod with_icon_tests {
    use super::*;
    use crate::{Score, shortener::FreeText};

    // Type aliases for common configurations
    type GitIcon = WithIcon<FreeText, '!', 4000>; // BASIC threshold
    type FolderIcon = WithIcon<FreeText, '📁', 6000>; // INFORMATIVE threshold

    #[test]
    fn returns_full_text_above_threshold() {
        let text = "has uncommitted changes";

        // Currently at SUBSTANTIAL (0.8), well above our BASIC (0.4) threshold
        // Should return normal shortening from FreeText
        let result = GitIcon::next_shorten_worse_than(&text, Score::SUBSTANTIAL);
        assert!(result.is_some());
        let result = result.unwrap();
        assert!(result.len() > 1);
        // The result should have a score lower than SUBSTANTIAL but still above BASIC
        assert!(result.score().is_better_than(&Score::BASIC));
    }

    #[test]
    fn returns_icon_at_threshold() {
        let text = "has uncommitted changes";

        // Currently at BASIC threshold (0.4)
        // The next shortening would have score < 0.4, which triggers icon
        let result = GitIcon::next_shorten_worse_than(&text, Score::BASIC);
        assert!(result.is_some());
        let result = result.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result.score(), Score::USELESS);

        // Verify it's actually the icon
        let shortened = GitIcon::do_shorten(&text, result.len());
        assert_eq!(shortened, "!");
    }

    #[test]
    fn returns_icon_below_threshold() {
        let text = "has uncommitted changes";

        // Currently at MINIMAL (0.2), already below BASIC threshold
        // Should return icon
        let result = GitIcon::next_shorten_worse_than(&text, Score::MINIMAL);
        assert!(result.is_some());
        let result = result.unwrap();
        assert_eq!(result.len(), 1);

        let shortened = GitIcon::do_shorten(&text, result.len());
        assert_eq!(shortened, "!");
    }

    #[test]
    fn do_shorten_returns_icon_for_length_1() {
        let text = "hello world";
        assert_eq!(GitIcon::do_shorten(&text, 1), "!");
        assert_eq!(FolderIcon::do_shorten(&text, 1), "📁");
    }

    #[test]
    fn do_shorten_keeps_text_that_fits() {
        assert_eq!(GitIcon::do_shorten(&"a", 1), "a");
        assert_eq!(GitIcon::do_shorten(&"hello", 5), "hello");
        assert_eq!(GitIcon::do_shorten(&"hello", 10), "hello");
    }

    #[test]
    fn do_shorten_renders_an_underlying_offer_of_one_character_as_text() {
        let text = "ab";
        // FreeText offers 1 of 2 characters at 0.5, above the 0.4 threshold
        let offer = GitIcon::next_shorten_worse_than(&text, Score::PERFECT).unwrap();
        assert_eq!(offer, ShortenResult::new(1, Score::from_basis_points(5000)));
        assert_eq!(GitIcon::do_shorten(&text, offer.len()), "a");
    }

    #[test]
    fn do_shorten_renders_the_icon_offer_as_the_icon() {
        let text = "has uncommitted changes";
        let offer = GitIcon::next_shorten_worse_than(&text, Score::BASIC).unwrap();
        assert_eq!(offer, ShortenResult::new(1, Score::USELESS));
        assert_eq!(GitIcon::do_shorten(&text, offer.len()), "!");
    }

    #[test]
    fn do_shorten_uses_underlying_algorithm_for_longer_lengths() {
        let text = "hello world";

        // Should use FreeText algorithm for lengths > 1
        let shortened = GitIcon::do_shorten(&text, 5);
        assert_eq!(shortened, "hello");
        assert_eq!(shortened.len(), 5);
    }

    #[test]
    fn works_with_unicode_icons() {
        let text = "Important Documents";

        // Test with emoji icon
        let result = FolderIcon::next_shorten_worse_than(&text, Score::MINIMAL);
        assert!(result.is_some());

        let shortened = FolderIcon::do_shorten(&text, 1);
        assert_eq!(shortened, "📁");
    }

    #[test]
    fn git_example_scenario() {
        let text = "has uncommitted changes"; // 23 chars

        // Score parameter = current quality, we want something worse (shorter)

        // Currently at PERFECT (full text), get first shortening
        let result1 = GitIcon::next_shorten_worse_than(&text, Score::PERFECT);
        assert!(result1.is_some());
        // FreeText will return something like 22 chars with score ~0.95
        let shortened1 = GitIcon::do_shorten(&text, result1.unwrap().len());
        assert!(shortened1.len() > 15);
        assert!(shortened1.starts_with("has"));

        // Currently at SUBSTANTIAL (0.8), get something shorter
        let result2 = GitIcon::next_shorten_worse_than(&text, Score::SUBSTANTIAL);
        assert!(result2.is_some());
        // FreeText will return something like 17 chars with score ~0.7
        let shortened2 = GitIcon::do_shorten(&text, result2.unwrap().len());
        assert!(shortened2.len() > 10);

        // Currently at BASIC (0.4) - this is our threshold
        // The next shortening would be below BASIC, so we get the icon
        let result3 = GitIcon::next_shorten_worse_than(&text, Score::BASIC);
        assert!(result3.is_some());
        assert_eq!(result3.unwrap().len(), 1);
        let shortened3 = GitIcon::do_shorten(&text, 1);
        assert_eq!(shortened3, "!");

        // Currently at MINIMAL (0.2), already below threshold
        let result4 = GitIcon::next_shorten_worse_than(&text, Score::MINIMAL);
        assert!(result4.is_some());
        assert_eq!(result4.unwrap().len(), 1);
        let shortened4 = GitIcon::do_shorten(&text, 1);
        assert_eq!(shortened4, "!");

        // Currently at USELESS (0.0), the icon is no worse, so nothing is
        let result5 = GitIcon::next_shorten_worse_than(&text, Score::USELESS);
        assert_eq!(result5, None);
    }

    #[test]
    fn offers_the_icon_above_the_threshold_when_the_inner_has_nothing() {
        type IconAboveMin = WithIcon<crate::shortener::MinLength<FreeText, 30>, '!', 4000>;
        let text = "has uncommitted changes";
        let result = IconAboveMin::next_shorten_worse_than(&text, Score::PERFECT);
        assert_eq!(result, Some(ShortenResult::new(1, Score::USELESS)));
    }

    #[test]
    fn offers_no_icon_for_text_no_longer_than_the_icon() {
        for text in ["", "a"] {
            assert_eq!(GitIcon::next_shorten_worse_than(&text, Score::BASIC), None);
        }
    }
}
