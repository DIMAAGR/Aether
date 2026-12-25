//! Typo suggestions via deterministic Damerau-Levenshtein distance.
//! Suggestions are printed for the user and never executed automatically.

pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let (m, n) = (a.len(), b.len());
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate().take(m + 1) {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = best;
        }
    }
    dp[m][n]
}

/// Returns up to `limit` close candidates (lower-cased comparison).
pub(crate) fn closest<'a>(input: &str, candidates: &'a [&'a str], limit: usize) -> Vec<&'a str> {
    let needle = input.to_ascii_lowercase();
    let max_dist = match needle.len() {
        0..=2 => 1,
        3..=5 => 2,
        _ => 3,
    };
    let mut scored: Vec<(usize, &'a str)> = candidates
        .iter()
        .copied()
        .filter_map(|cand| {
            let dist = edit_distance(&needle, &cand.to_ascii_lowercase());
            (dist > 0 && dist <= max_dist).then_some((dist, cand))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, c)| c).collect()
}

pub(crate) fn format_suggestion(unknown: &str, candidates: &[&str], context_prefix: &str) -> String {
    let hits = closest(unknown, candidates, 3);
    if hits.is_empty() {
        return format!("Unknown option \"{unknown}\".");
    }
    let mut msg = format!("Unknown option \"{unknown}\".\n\nDid you mean?\n");
    for hit in hits {
        if context_prefix.is_empty() {
            msg.push_str(&format!("  aether {hit}\n"));
        } else {
            msg.push_str(&format!("  {context_prefix} {hit}\n"));
        }
    }
    msg.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_transpositions_and_typos() {
        assert_eq!(edit_distance("memry", "memory"), 1);
        assert_eq!(edit_distance("qickcore", "quickcore"), 1);
        assert_eq!(edit_distance("porfile", "profile"), 1);
        let hits = closest("memry", &["memory", "cpu", "binder", "qgk"], 2);
        assert_eq!(hits, vec!["memory"]);
    }
}
