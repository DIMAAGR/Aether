//! Typo suggestions via deterministic Damerau-Levenshtein distance.
//! Suggestions are printed for the user and never executed automatically.

/// Restricted adjacent transpositions use the previous two rows. Store them
/// alongside the current row and each Unicode scalar of the shorter byte
/// string. Swapping operands is safe because every edit has the same inverse cost.
pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    if b.is_empty() {
        return a.chars().count();
    }
    let mut columns = Vec::with_capacity(b.chars().count() + 1);
    columns.push(('\0', [0usize; 3]));
    for (j, c) in b.chars().enumerate() {
        columns.push((c, [j + 1, 0, 0]));
    }
    let mut last = '\0';
    let mut row = 0;
    for (i, current) in a.chars().enumerate() {
        let previous = row;
        row = (row + 1) % 3;
        let earlier = (row + 1) % 3;
        columns[0].1[row] = i + 1;
        for j in 1..columns.len() {
            let (other, costs) = columns[j];
            let left = columns[j - 1].1;
            let mut best = (costs[previous] + 1)
                .min(left[row] + 1)
                .min(left[previous] + usize::from(current != other));
            if i > 0 && j > 1 && current == columns[j - 1].0 && last == other {
                best = best.min(columns[j - 2].1[earlier] + 1);
            }
            columns[j].1[row] = best;
        }
        last = current;
    }
    columns[columns.len() - 1].1[row]
}

/// Returns up to `limit` close candidates (lower-cased comparison).
pub(crate) fn closest<'a>(input: &str, candidates: &'a [&'a str], limit: usize) -> Vec<&'a str> {
    if limit == 0 || candidates.is_empty() {
        return Vec::new();
    }
    // Keep the existing byte-based typo budget. The lower bound on edits,
    // however, is the difference in scalar counts, even for non-ASCII input.
    let length = input.chars().count();
    let max_dist = match input.len() {
        0..=2 => 1,
        3..=5 => 2,
        _ => 3,
    };
    let needle = std::cell::OnceCell::new();
    let mut scored: Vec<(usize, &'a str)> = candidates
        .iter()
        .copied()
        .filter_map(|cand| {
            if length.abs_diff(cand.chars().count()) > max_dist {
                return None;
            }
            let needle = needle.get_or_init(|| super::vocabulary::lower(input));
            let dist = edit_distance(needle, &super::vocabulary::lower(cand));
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
    let prefix = if context_prefix.is_empty() { "aether" } else { context_prefix };
    for hit in hits {
        msg.push_str("  ");
        msg.push_str(prefix);
        msg.push(' ');
        msg.push_str(hit);
        msg.push('\n');
    }
    msg.truncate(msg.trim_end().len());
    msg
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
