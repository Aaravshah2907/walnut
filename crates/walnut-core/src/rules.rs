//! Auto-categorisation: remember which category a title was filed under and suggest it next time.

use std::collections::HashMap;

use crate::model::CategoryId;

/// Lowercase, trim and collapse whitespace so "Blue  Bottle " and "blue bottle" match.
pub fn normalize(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

// ANCHOR: rules
#[derive(Debug, Default, Clone)]
pub struct TitleRules {
    /// normalized title -> (category -> how many times it was used)
    seen: HashMap<String, HashMap<CategoryId, u32>>,
}

impl TitleRules {
    pub fn learn(&mut self, title: &str, category: CategoryId) {
        let key = normalize(title);
        if key.is_empty() {
            return;
        }
        *self.seen.entry(key).or_default().entry(category).or_insert(0) += 1;
    }

    /// The category most often used with exactly this title.
    pub fn suggest(&self, title: &str) -> Option<CategoryId> {
        let counts = self.seen.get(&normalize(title))?;
        counts.iter().max_by_key(|(id, n)| (**n, std::cmp::Reverse(id.0))).map(|(id, _)| *id)
    }

    /// Known titles starting with `prefix`, most used first (for autocomplete).
    pub fn titles_starting_with(&self, prefix: &str, limit: usize) -> Vec<String> {
        let p = normalize(prefix);
        let mut hits: Vec<(&String, u32)> = self
            .seen
            .iter()
            .filter(|(k, _)| k.starts_with(&p))
            .map(|(k, v)| (k, v.values().sum()))
            .collect();
        hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        hits.into_iter().take(limit).map(|(k, _)| k.clone()).collect()
    }
}
// ANCHOR_END: rules

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_the_most_common_category() {
        let mut r = TitleRules::default();
        r.learn("Blue Bottle", CategoryId(3));
        r.learn("blue   bottle ", CategoryId(3));
        r.learn("Blue Bottle", CategoryId(9));
        assert_eq!(r.suggest("BLUE BOTTLE"), Some(CategoryId(3)));
        assert_eq!(r.suggest("unknown"), None);
    }

    #[test]
    fn autocompletes_by_frequency() {
        let mut r = TitleRules::default();
        for _ in 0..3 { r.learn("Coffee shop", CategoryId(1)); }
        r.learn("Coffee beans", CategoryId(2));
        r.learn("Rent", CategoryId(4));
        assert_eq!(r.titles_starting_with("cof", 5), vec!["coffee shop", "coffee beans"]);
    }
}
