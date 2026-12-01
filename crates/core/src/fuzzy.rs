//! A small subsequence fuzzy matcher (in the spirit of fzf / VS Code's
//! quick open): every query character must appear in order; consecutive
//! runs, word starts and early matches score higher.

/// Score `candidate` against `query` (case-insensitive). `None` if the query
/// is not a subsequence of the candidate. Higher is better.
pub fn score(query: &str, candidate: &str) -> Option<i64> {
    let q: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if q.is_empty() {
        return Some(0);
    }
    let orig: Vec<char> = candidate.chars().collect();
    let c: Vec<char> = orig
        .iter()
        .map(|ch| ch.to_lowercase().next().unwrap_or(*ch))
        .collect();
    if c.len() < q.len() {
        return None;
    }
    let mut best: Option<i64> = None;
    // Try each occurrence of the first query char as the start of a greedy
    // match and keep the best; cheap and good enough for names and paths.
    for start in 0..c.len() {
        if c[start] != q[0] {
            continue;
        }
        if let Some(s) = greedy(&q, &c, &orig, start) {
            best = Some(best.map_or(s, |b| b.max(s)));
        }
    }
    best
}

fn is_word_start(orig: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = orig[i - 1];
    let cur = orig[i];
    !prev.is_alphanumeric() || (prev.is_lowercase() && cur.is_uppercase())
}

fn greedy(q: &[char], c: &[char], orig: &[char], start: usize) -> Option<i64> {
    let mut score = 0i64;
    let mut qi = 0;
    let mut prev_match: Option<usize> = None;
    let mut i = start;
    while i < c.len() && qi < q.len() {
        if c[i] == q[qi] {
            score += 10;
            if is_word_start(orig, i) {
                score += 12;
            }
            match prev_match {
                Some(p) if p + 1 == i => score += 16,
                Some(p) => score -= ((i - p - 1) as i64).min(12),
                None => score -= (i as i64).min(15),
            }
            prev_match = Some(i);
            qi += 1;
        }
        i += 1;
    }
    if qi < q.len() {
        return None;
    }
    // Prefer shorter candidates for equal matches.
    score -= (c.len() as i64 / 8).min(10);
    Some(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subsequence_required() {
        assert!(score("abc", "a_b_c").is_some());
        assert!(score("abc", "acb").is_none());
        assert_eq!(score("", "anything"), Some(0));
    }

    #[test]
    fn case_insensitive() {
        assert!(score("ARCH", "architecture").is_some());
    }

    #[test]
    fn contiguous_beats_scattered() {
        let a = score("arch", "architecture").unwrap();
        let b = score("arch", "a random chart").unwrap();
        assert!(a > b, "{a} > {b}");
    }

    #[test]
    fn word_start_beats_middle() {
        let a = score("db", "data base").unwrap();
        let b = score("db", "oddball").unwrap();
        assert!(a > b, "{a} > {b}");
    }
}
