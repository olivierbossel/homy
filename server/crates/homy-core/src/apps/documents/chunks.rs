//! Cutting a document's text into passages: small enough that a search finds the part that
//! matters and the assistant can quote it, large enough to keep a thought together.

/// Characters a passage aims for.
pub const TARGET: usize = 1000;
/// Characters a passage repeats from the one before, so a sentence cut in two is still found.
pub const OVERLAP: usize = 150;

#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// 1-based page, when the text came page by page.
    pub page: Option<i32>,
    pub text: String,
}

/// Where to cut `chars[..end]`, preferring a paragraph, then a sentence, then a space, in the
/// last third of the window.
fn cut(chars: &[char], end: usize, start: usize) -> usize {
    let floor = start + (end - start) * 2 / 3;
    let find = |pred: &dyn Fn(usize) -> bool| (floor..end).rev().find(|&i| pred(i));
    find(&|i| chars[i] == '\n' && i > 0 && chars[i - 1] == '\n')
        .or_else(|| {
            find(&|i| {
                chars[i].is_whitespace() && i > 0 && matches!(chars[i - 1], '.' | '!' | '?' | ':')
            })
        })
        .or_else(|| find(&|i| chars[i].is_whitespace()))
        .map(|i| i + 1)
        .unwrap_or(end)
}

/// Split one text into passages of about `TARGET` characters overlapping by `OVERLAP`.
pub fn split_text(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.trim().chars().collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = if chars.len() - start <= TARGET {
            chars.len()
        } else {
            cut(&chars, start + TARGET, start)
        };
        let piece: String = chars[start..end].iter().collect();
        let piece = piece.trim();
        if !piece.is_empty() {
            out.push(piece.to_string());
        }
        if end >= chars.len() {
            break;
        }
        // Step back for the overlap, to the start of a word.
        let mut next = end.saturating_sub(OVERLAP).max(start + 1);
        while next < end && !chars[next - 1].is_whitespace() {
            next += 1;
        }
        start = next;
    }
    out
}

/// Passages of a document, page by page when `paged`.
pub fn split(pages: &[String], paged: bool) -> Vec<Chunk> {
    if !paged {
        let text = pages
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        return split_text(&text)
            .into_iter()
            .map(|text| Chunk { page: None, text })
            .collect();
    }
    pages
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            split_text(p).into_iter().map(move |text| Chunk {
                page: Some(i as i32 + 1),
                text,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_is_one_passage() {
        assert_eq!(split_text("  Bail à loyer.  "), vec!["Bail à loyer."]);
        assert!(split_text("   ").is_empty());
    }

    #[test]
    fn long_text_is_cut_at_sentences_with_overlap() {
        let sentence = "Le locataire paie le loyer le premier de chaque mois. ";
        let text = sentence.repeat(60); // about 3200 characters
        let parts = split_text(&text);
        assert!(parts.len() >= 3, "{}", parts.len());
        for p in &parts {
            assert!(p.chars().count() <= TARGET, "{}", p.chars().count());
            assert!(p.ends_with('.'), "cut mid-sentence: {p:?}");
        }
        // Each passage starts with words the previous one ended with.
        let first_words: String = parts[1]
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        assert!(parts[0].contains(&first_words));
    }

    #[test]
    fn a_text_without_spaces_is_still_cut() {
        let parts = split_text(&"x".repeat(2500));
        assert!(parts.iter().map(|p| p.len()).sum::<usize>() >= 2500);
        assert!(parts.iter().all(|p| p.len() <= TARGET));
    }

    #[test]
    fn pages_are_kept() {
        let chunks = split(
            &["Page one".into(), String::new(), "Page three".into()],
            true,
        );
        assert_eq!(
            chunks,
            vec![
                Chunk {
                    page: Some(1),
                    text: "Page one".into()
                },
                Chunk {
                    page: Some(3),
                    text: "Page three".into()
                }
            ]
        );
        assert_eq!(split(&["a".into(), "b".into()], false)[0].page, None);
    }
}
