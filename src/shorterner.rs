use crate::{Score, ShortenResult};

mod free_text;

pub trait ShortenAlgorithm {
    fn shorten_more_than<T: AsRef<str>>(text: &T, score: Score) -> Option<ShortenResult>;
    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String;
}
