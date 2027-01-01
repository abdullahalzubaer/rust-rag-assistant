use crate::{App, AppError, Result, chunking};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub id: Uuid,
    pub name: String,
    pub chunks: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Passage {
    #[serde(flatten)]
    pub document: Document,
    pub chunk: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<[usize; 2]>,
    pub text: String,
}

impl Passage {
    pub fn location(&self) -> String {
        match self.pages {
            Some([a, b]) if a == b => format!("page {a}"),
            Some([a, b]) => format!("pages {a}–{b}"),
            None => format!("chunk {}", self.chunk),
        }
    }
}

#[derive(Default)]
struct PdfText {
    text: String,
    // Exclusive Unicode character offsets and one-based physical page numbers.
    ends: Vec<(usize, usize)>,
}
impl PdfText {
    fn append(&mut self, number: usize, page: &str) {
        let page = page.trim().trim_start_matches('\u{feff}').trim();
        if page.is_empty() {
            return;
        }
        let mut end = self.ends.last().map_or(0, |p| p.0);
        if !self.text.is_empty() {
            self.text.push_str("\n\n");
            end += 2;
        }
        self.text.push_str(page);
        self.ends.push((end + page.chars().count(), number));
    }
    fn split(&self) -> (Vec<String>, Vec<[usize; 2]>) {
        let mut pages = Vec::new();
        let page_at = |offset| self.ends[self.ends.partition_point(|&(end, _)| end <= offset)].1;
        let chunks = chunking::split_with_offsets(&self.text, |first, last| {
            pages.push([page_at(first), page_at(last)])
        });
        (chunks, pages)
    }
}

fn extract(name: &str, data: Vec<u8>) -> Result<(Vec<String>, Vec<[usize; 2]>)> {
    let mut pdf = PdfText::default();
    let txt;
    let text = match name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("txt") => {
            txt = String::from_utf8(data).map_err(|_| AppError::Invalid("Text files must use UTF-8."))?;
            &txt
        }
        Some("pdf") if data.starts_with(b"%PDF-") => {
            let invalid =
                || AppError::Invalid("Could not read this PDF. Check for password protection.");
            let mut doc = pdf_extract::Document::load_mem(&data).map_err(|_| invalid())?;
            if doc.is_encrypted() {
                doc.decrypt("").map_err(|_| invalid())?;
            }
            for number in doc.get_pages().into_keys() {
                let mut page = String::new();
                pdf_extract::output_doc_page(
                    &doc,
                    &mut pdf_extract::PlainTextOutput::new(&mut page),
                    number,
                )
                .map_err(|_| invalid())?;
                pdf.append(number as usize, &page);
                if pdf.text.len() > 2_000_000 {
                    break;
                }
            }
            &pdf.text
        }
        Some("pdf") => return Err(AppError::Invalid("Invalid PDF header.")),
        _ => return Err(AppError::Invalid("Please select a PDF or TXT file.")),
    };
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() || text.contains('\0') {
        return Err(AppError::Invalid(
            "No usable text found. Scanned PDFs need OCR first.",
        ));
    }
    if text.len() > 2_000_000 {
        return Err(AppError::Invalid(
            "Too much extracted text. Split this document first.",
        ));
    }
    let (chunks, pages) = if pdf.ends.is_empty() {
        (chunking::split(text), Vec::new())
    } else {
        pdf.split()
    };
    if chunks.len() > chunking::MAX_CHUNKS {
        return Err(AppError::Invalid(
            "More than 256 chunks. Split this document first.",
        ));
    }
    Ok((chunks, pages))
}

impl App {
    pub async fn ingest(&self, name: String, data: Vec<u8>) -> Result<Document> {
        if data.len() > MAX_BYTES {
            return Err(AppError::Invalid("Each file must be 10 MiB or smaller."));
        }
        let name = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        if name.len() > 255 || name.chars().any(char::is_control) {
            return Err(AppError::Invalid("Invalid filename."));
        }

        // PDF parsing is synchronous. Move the owned bytes off Tokio's async workers.
        let filename = name.clone();
        let (chunks, pages) = tokio::task::spawn_blocking(move || extract(&filename, data))
            .await
            .map_err(|_| AppError::Invalid("Unable to parse this document."))??;
        let document = Document {
            id: Uuid::new_v4(),
            name,
            chunks: chunks.len(),
        };
        let mut vectors = Vec::with_capacity(chunks.len());
        for batch in chunks.chunks(32) {
            vectors.extend(self.embed(batch).await?);
        }
        // Only write after all batches succeed so a failed embedding leaves no fragments.
        self.store(&document, chunks, vectors, &pages).await?;
        Ok(document)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_pages_survive_overlap_and_blank_pages() {
        let mut pdf = PdfText::default();
        pdf.append(1, &"🌳".repeat(1300));
        pdf.append(2, "  ");
        pdf.append(3, &"é".repeat(1800));
        assert_eq!(pdf.split().1, vec![[1, 1], [1, 3], [3, 3]]);
    }
    #[test]
    fn validates_uploads() {
        assert_eq!(
            extract("a.TXT", b" hello ".to_vec()).unwrap().0,
            vec!["hello"]
        );
        assert!(extract("a.txt", vec![255]).is_err());
        assert!(extract("a.txt", vec![32]).is_err());
        assert!(extract("a.pdf", b"hello".to_vec()).is_err());
        assert!(extract("a.exe", vec![]).is_err());
        assert!(extract("big.txt", vec![65; 500_000]).is_err());
    }
}
