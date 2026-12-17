use regex::Regex;
use std::{cmp::Reverse, collections::HashMap, ops::Range};

/// Literal phrase groups, ordered by priority. Commas (including ，) and
/// newlines separate phrases. Matches ignore ASCII case and preserve UTF-8 offsets.
#[derive(Clone, Default)]
pub struct Keywords {
    pattern: Option<Regex>,
    groups: HashMap<String, usize>,
}

impl Keywords {
    pub fn new(groups: &[String]) -> Self {
        let mut words = HashMap::new();
        for (i, group) in groups.iter().enumerate() {
            for word in group
                .split([',', '，', '\n'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                words.entry(word.to_ascii_lowercase()).or_insert(i);
            }
        }
        if words.is_empty() {
            return Self::default();
        }
        // Leftmost, then longest, then the first group for duplicates.
        // Escape *after* sorting so metacharacters don't affect the order.
        let mut terms: Vec<_> = words.keys().collect();
        terms.sort_unstable_by_key(|s| Reverse(s.len()));
        let pattern = terms
            .into_iter()
            .map(|s| regex::escape(s))
            .collect::<Vec<_>>()
            .join("|");
        let pattern = regex::RegexBuilder::new(&pattern)
            .unicode(false)
            .case_insensitive(true)
            .build()
            .ok();
        Self {
            pattern,
            groups: words,
        }
    }

    pub fn find<'a>(&'a self, line: &'a str) -> impl Iterator<Item = (Range<usize>, usize)> + 'a {
        self.pattern
            .iter()
            .flat_map(move |re| re.find_iter(line))
            .filter_map(|m| {
                let word = m.as_str();
                let style = self
                    .groups
                    .get(word)
                    .or_else(|| self.groups.get(&word.to_ascii_lowercase()))?;
                Some((m.range(), *style))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_terms_are_literal_case_insensitive_and_longest_first() {
        let keywords = Keywords::new(&[
            " 设备，HTTP, a.*，  ".into(),
            "设备名\nconnection reset".into(),
            "HTTP 503,设备".into(),
            r"C:\bin, (bad)".into(),
        ]);
        let line = r"设备名 设备 a.* HTTP 503 http Connection RESET (bad) c:\BIN";
        let found: Vec<_> = keywords.find(line).map(|(r, i)| (&line[r], i)).collect();
        assert_eq!(
            found,
            [
                ("设备名", 1),
                ("设备", 0),
                ("a.*", 0),
                ("HTTP 503", 2),
                ("http", 0),
                ("Connection RESET", 1),
                ("(bad)", 3),
                (r"c:\BIN", 3)
            ]
        );
        assert!(keywords.find("bad aXYZ").next().is_none());
    }
}
