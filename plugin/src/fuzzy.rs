//! Fuzzy string matching (Levenshtein) and nearest-token ARGB color lookup.

use crate::symbols::{DARK_COLOR_TOKENS, LIGHT_COLOR_TOKENS};

/// Standard Levenshtein edit distance (ASCII-fast with UTF-8 correctness).
pub fn levenshtein(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    if ac.is_empty() {
        return bc.len();
    }
    if bc.is_empty() {
        return ac.len();
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0usize; bc.len() + 1];
    for (i, &ca) in ac.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in bc.iter().enumerate() {
            let cost = usize::from(!ca.eq_ignore_ascii_case(&cb));
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bc.len()]
}

/// Returns up to `max_results` closest candidates within `max_dist`, sorted by distance then name.
pub fn suggest_top<'a>(query: &str, candidates: &[&'a str], max_dist: usize, max_results: usize) -> Vec<&'a str> {
    if query.is_empty() || candidates.is_empty() || max_results == 0 {
        return Vec::new();
    }
    let q_lower = query.to_ascii_lowercase();
    let mut scored: Vec<(usize, &str)> = candidates
        .iter()
        .copied()
        .filter_map(|cand| {
            let c_lower = cand.to_ascii_lowercase();
            let d = levenshtein(&q_lower, &c_lower);
            // Boost prefix/substring matches by lowering effective distance slightly.
            let eff = if c_lower.contains(&q_lower) || q_lower.contains(&c_lower) {
                d.min(2)
            } else {
                d
            };
            (eff <= max_dist).then_some((eff, cand))
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(max_results).map(|(_, s)| s).collect()
}

pub fn suggest_closest<'a>(query: &str, candidates: &[&'a str]) -> Option<&'a str> {
    let max_d = (query.len() / 2).clamp(2, 5);
    suggest_top(query, candidates, max_d, 1).into_iter().next()
}

/// Suggests Material Symbols Rounded constants for an unknown `Symbol.*` name.
pub fn suggest_symbol(unknown: &str, known: &[&'static str], max_results: usize) -> Vec<&'static str> {
    let norm = unknown.trim().strip_prefix("Symbol.").unwrap_or(unknown.trim());
    if let Some(mapped) = crate::symbols::lookup_md2_replacement(norm) {
        let mut res = vec![mapped];
        if max_results > 1 {
            let extra = suggest_top(norm, known, 6, max_results);
            for e in extra {
                if e != mapped && res.len() < max_results {
                    res.push(e);
                }
            }
        }
        return res;
    }
    let max_d = (norm.len() / 2).clamp(3, 6);
    suggest_top(norm, known, max_d, max_results)
}

/// Returns `(role_name, colors_expr, hex)` of the closest baseline MD3e color token in weighted RGB.
pub fn nearest_color_token(argb: u32) -> (&'static str, &'static str, u32) {
    let r = ((argb >> 16) & 0xFF) as i32;
    let g = ((argb >> 8) & 0xFF) as i32;
    let b = (argb & 0xFF) as i32;

    let mut best = LIGHT_COLOR_TOKENS[0];
    let mut best_dist = i64::MAX;

    for tok in LIGHT_COLOR_TOKENS.iter().chain(DARK_COLOR_TOKENS.iter()) {
        let tr = ((tok.2 >> 16) & 0xFF) as i32;
        let tg = ((tok.2 >> 8) & 0xFF) as i32;
        let tb = (tok.2 & 0xFF) as i32;
        let dr = (r - tr) as i64;
        let dg = (g - tg) as i64;
        let db = (b - tb) as i64;
        // Perceptual redmean-inspired weights
        let rmean = (r + tr) as i64 / 2;
        let dist = ((512 + rmean) * dr * dr) / 256 + 4 * dg * dg + ((767 - rmean) * db * db) / 256;
        if dist < best_dist {
            best_dist = dist;
            best = *tok;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbols::KNOWN_SYMBOLS;

    #[test]
    fn suggests_close_symbol_and_md2_mappings() {
        assert_eq!(
            suggest_symbol("EXPAND_MORE", KNOWN_SYMBOLS, 1),
            vec!["KEYBOARD_ARROW_DOWN"]
        );
        assert_eq!(
            suggest_symbol("AUTO_AWESOME", KNOWN_SYMBOLS, 1),
            vec!["WAND_STARS"]
        );
        let typo = suggest_symbol("WAND_STARZ", KNOWN_SYMBOLS, 2);
        assert_eq!(typo[0], "WAND_STARS");
    }

    #[test]
    fn nearest_color_matches_baseline_primary() {
        let (name, expr, _) = nearest_color_token(0xFF6750A4);
        assert_eq!(name, "primary");
        assert_eq!(expr, "colors.primary");

        let (name_err, _, _) = nearest_color_token(0xFFB3261E);
        assert_eq!(name_err, "error");
    }

    #[test]
    fn suggests_closest_prop_or_role() {
        let props = &["padding", "spacing", "corner", "elevation"];
        assert_eq!(suggest_closest("pading", props), Some("padding"));
        assert_eq!(suggest_closest("cornet", props), Some("corner"));
    }
}
