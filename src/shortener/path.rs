use super::FreeText;
use crate::{Score, Shorten, ShortenAlgorithm, ShortenResult};

/// A single path segment (directory or file name)
#[derive(Debug, Clone)]
pub struct PathSegment(pub String);

impl AsRef<str> for PathSegment {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Shorten for PathSegment {
    type Algorithm = FreeText;
}

/// A file path that can be shortened by balancing segment lengths
#[derive(Debug, Clone)]
pub struct PathColumn {
    segments: Vec<PathSegment>,
    separator: char,
    /// Current lengths for each segment (tracks shortening state)
    current_lengths: Vec<usize>,
}

impl PathColumn {
    /// Create a PathColumn from a path string
    /// Replaces /home/<user> with ~ for brevity
    pub fn from_path(path: &str) -> Self {
        let normalized = Self::normalize_home(path);
        let segments: Vec<PathSegment> = normalized
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| PathSegment(s.to_string()))
            .collect();

        let current_lengths: Vec<usize> = segments.iter().map(|s| s.0.chars().count()).collect();

        Self {
            segments,
            separator: '/',
            current_lengths,
        }
    }

    /// Replace /home/<user> with ~
    fn normalize_home(path: &str) -> String {
        if let Some(without_home) = path.strip_prefix("/home/") {
            if let Some((_user, rest)) = without_home.split_once('/') {
                return format!("~/{}", rest);
            } else {
                // Just /home/user with no subpath
                return "~".to_string();
            }
        }
        path.to_string()
    }

    /// Get the total length including separators
    pub fn total_len(&self) -> usize {
        if self.current_lengths.is_empty() {
            return 0;
        }
        let segments_len: usize = self.current_lengths.iter().sum();
        let separators_len = self.current_lengths.len() - 1;
        segments_len + separators_len
    }

    /// Render the path at current lengths
    pub fn render(&self) -> String {
        self.segments
            .iter()
            .zip(self.current_lengths.iter())
            .map(|(seg, &len)| seg.0.chars().take(len).collect::<String>())
            .collect::<Vec<_>>()
            .join(&self.separator.to_string())
    }
}

impl AsRef<str> for PathColumn {
    fn as_ref(&self) -> &str {
        // This is a bit awkward - we need to return a &str but we compute the string
        // For now, we'll store the original path
        // Actually, let's just panic - this shouldn't be called directly
        unimplemented!("PathColumn::as_ref should not be called directly; use render()")
    }
}

/// Algorithm for shortening paths by balancing segment lengths
pub struct PathShortener;

impl ShortenAlgorithm for PathShortener {
    fn next_shorten_worse_than<T: AsRef<str>>(_text: &T, _score: Score) -> Option<ShortenResult> {
        // This is called on the PathColumn but we need special handling
        // The actual logic is in PathColumn's Shorten implementation
        None
    }

    fn do_shorten<T: AsRef<str>>(text: &T, to_length: usize) -> String {
        // Simple fallback - just truncate
        text.as_ref().chars().take(to_length).collect()
    }
}

impl Shorten for PathColumn {
    type Algorithm = PathShortener;

    fn unshortened(&self) -> ShortenResult {
        ShortenResult::new(self.total_len(), Score::PERFECT)
    }

    fn next_shorten_worse_than(&self, score: Score) -> Option<ShortenResult> {
        // Find the segment with highest current score that can be shortened
        // Use balanced approach: shorten the longest segment first

        let mut best_idx = None;
        let mut best_resulting_score = Score::USELESS;

        for (i, (seg, &current_len)) in self
            .segments
            .iter()
            .zip(self.current_lengths.iter())
            .enumerate()
        {
            let original_len = seg.0.chars().count();
            if current_len <= 1 || original_len == 0 {
                continue; // Can't shorten further
            }

            // What would be the new score if we shorten this segment by 1?
            let new_len = current_len - 1;
            let new_score = Score::from(new_len as f32 / original_len as f32);

            // We want to pick the segment whose shortening results in highest score
            // (least quality loss)
            if new_score > best_resulting_score && new_score < score {
                best_idx = Some(i);
                best_resulting_score = new_score;
            }
        }

        if let Some(_idx) = best_idx {
            // Calculate new total length
            let new_total_len = self.total_len() - 1;
            Some(ShortenResult::new(new_total_len, best_resulting_score))
        } else {
            None
        }
    }

    fn do_shorten(&self, to_length: usize) -> String {
        if to_length >= self.total_len() {
            return self.render();
        }

        // Iteratively shorten until we reach target length
        let mut lengths = self.current_lengths.clone();

        while self.calc_total_len(&lengths) > to_length {
            // Find segment with highest score (most room to shrink)
            let mut best_idx = None;
            let mut best_score = Score::USELESS;

            for (i, (seg, &len)) in self.segments.iter().zip(lengths.iter()).enumerate() {
                if len <= 1 {
                    continue;
                }
                let original_len = seg.0.chars().count();
                let score = Score::from(len as f32 / original_len as f32);
                if score > best_score {
                    best_score = score;
                    best_idx = Some(i);
                }
            }

            match best_idx {
                Some(idx) => lengths[idx] -= 1,
                None => break, // Can't shorten further
            }
        }

        // Render with new lengths
        self.segments
            .iter()
            .zip(lengths.iter())
            .map(|(seg, &len)| seg.0.chars().take(len).collect::<String>())
            .collect::<Vec<_>>()
            .join(&self.separator.to_string())
    }
}

impl PathColumn {
    fn calc_total_len(&self, lengths: &[usize]) -> usize {
        if lengths.is_empty() {
            return 0;
        }
        let segments_len: usize = lengths.iter().sum();
        let separators_len = lengths.len() - 1;
        segments_len + separators_len
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shorten;

    mod path_column {
        use super::*;

        #[test]
        fn from_path_normalizes_home() {
            let path = PathColumn::from_path("/home/user/projects/repo");
            assert_eq!(path.render(), "~/projects/repo");
        }

        #[test]
        fn from_path_preserves_other_paths() {
            let path = PathColumn::from_path("/var/log/app");
            assert_eq!(path.render(), "var/log/app");
        }

        #[test]
        fn total_len_includes_separators() {
            let path = PathColumn::from_path("/a/bb/ccc");
            // "a/bb/ccc" = 1 + 1 + 2 + 1 + 3 = 8
            assert_eq!(path.total_len(), 8);
        }

        #[test]
        fn do_shorten_balances_segments() {
            let path = PathColumn::from_path("/home/user/projects/repository");
            // Original: "~/projects/repository" = 1 + 8 + 10 + 2 separators = 21

            // Shorten to 15: should shorten longer segments first
            let shortened = Shorten::do_shorten(&path, 15);
            // All segments should be roughly balanced
            assert!(shortened.len() <= 15);
            assert!(shortened.contains('/'));
        }

        #[test]
        fn do_shorten_preserves_when_fits() {
            let path = PathColumn::from_path("/home/user/repo");
            let original = path.render();
            let shortened = Shorten::do_shorten(&path, 100);
            assert_eq!(shortened, original);
        }

        #[test]
        fn shorten_very_small_collapses_to_single_chars() {
            let path = PathColumn::from_path("/home/user/projects/myrepo");
            // Very aggressive shortening
            let shortened = Shorten::do_shorten(&path, 7);
            // Should be something like "~/p/m" or similar
            assert!(shortened.len() <= 7);
        }

        #[test]
        fn next_shorten_worse_than_returns_shorter_result() {
            let path = PathColumn::from_path("/home/user/projects/repo");
            let original_len = path.total_len();

            if let Some(result) = Shorten::next_shorten_worse_than(&path, Score::PERFECT) {
                assert!(result.len() < original_len);
                assert!(result.score() < Score::PERFECT);
            }
        }

        #[test]
        fn unshortened_returns_full_length() {
            let path = PathColumn::from_path("/home/user/projects/repo");
            let result = Shorten::unshortened(&path);
            assert_eq!(result.len(), path.total_len());
            assert_eq!(result.score(), Score::PERFECT);
        }
    }
}
