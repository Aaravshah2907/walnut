//! A tiny fuzzy matcher for the command palette: "adtr" matches "Add transaction".
//! (The `nucleo` crate is the production-grade choice; writing one teaches the idea.)

// ANCHOR: fuzzy
/// Score `candidate` against `query`; `None` when the query is not a subsequence.
/// Higher is better: consecutive matches and matches at word starts score more.
pub fn score(query: &str, candidate: &str) -> Option<i32> {
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return Some(0);
    }
    let cand: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = candidate.to_lowercase().chars().collect();
    if lower.len() != cand.len() {
        return None; // case mapping changed the length (rare): give up rather than mis-score
    }
    let (mut qi, mut total, mut streak) = (0, 0, 0);
    for (i, &c) in lower.iter().enumerate() {
        if qi < q.len() && c == q[qi] {
            streak += 1;
            total += 1 + streak * 2;
            if i == 0 || !cand[i - 1].is_alphanumeric() {
                total += 6; // start of a word
            }
            qi += 1;
        } else {
            streak = 0;
        }
    }
    (qi == q.len()).then_some(total - (cand.len() as i32) / 4)
}

/// Items sorted best-first, dropping the ones that do not match.
pub fn rank<'a, T>(query: &str, items: &'a [T], text: impl Fn(&T) -> String) -> Vec<&'a T> {
    let mut scored: Vec<(i32, usize, &T)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| score(query, &text(item)).map(|s| (s, i, item)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, item)| item).collect()
}
// ANCHOR_END: fuzzy

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_matching() {
        assert!(score("adtr", "Add transaction").is_some());
        assert!(score("xyz", "Add transaction").is_none());
        assert_eq!(score("", "anything"), Some(0));
    }

    #[test]
    fn word_starts_and_runs_rank_higher() {
        let items = ["Go to budgets", "Add budget", "Toggle dark theme"];
        let ranked = rank("bud", &items, |s| s.to_string());
        assert_eq!(ranked, vec![&"Add budget", &"Go to budgets"]);
        let ranked = rank("tdt", &items, |s| s.to_string());
        assert_eq!(ranked[0], &"Toggle dark theme");
    }
}
