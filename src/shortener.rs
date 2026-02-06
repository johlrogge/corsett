use std::marker::PhantomData;

use crate::{Score, ShortenAlgorithm, ShortenResult};

mod ellipsis;
mod free_text;
mod path;
mod with_icon;

pub use ellipsis::{LeftEllipsis, RightEllipsis};
pub use free_text::FreeText;
pub use path::{PathColumn, PathSegment, PathShortener};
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
