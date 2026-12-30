// Count Unicode scalar values, never byte offsets into a UTF-8 string.
const WINDOW: usize = 1_500;
const OVERLAP: usize = 180;
pub const MAX_CHUNKS: usize = 256;

pub fn split(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let mut end = (start + WINDOW).min(chars.len());
        // Prefer a word boundary near the end. Hard-split long unbroken strings.
        if end < chars.len() {
            let lower = start + WINDOW * 3 / 4;
            if let Some(i) = chars[lower..end].iter().rposition(|c| c.is_whitespace()) {
                end = lower + i + 1;
            }
        }
        let piece: String = chars[start..end].iter().collect();
        if !piece.trim().is_empty() {
            chunks.push(piece);
        }
        if end == chars.len() || chunks.len() > MAX_CHUNKS {
            break;
        }
        start = end - OVERLAP;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_empty_documents() {
        assert!(split("   \n").is_empty());
        assert_eq!(split("Rust 🦀"), vec!["Rust 🦀"]);
        assert_eq!(split(&"x".repeat(WINDOW)).len(), 1);
    }

    #[test]
    fn unicode_round_trip_with_overlap() {
        for text in ["🌳".repeat(4_000), "café 東京 hello ".repeat(600)] {
            let chunks = split(&text);
            assert!(chunks.iter().all(|s| s.chars().count() <= WINDOW));
            let mut rebuilt = chunks[0].clone();
            for chunk in &chunks[1..] {
                rebuilt.extend(chunk.chars().skip(OVERLAP));
            }
            assert_eq!(rebuilt, text);
        }
    }
}
