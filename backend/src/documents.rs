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
    pub text: String,
}

fn extract(name: &str, data: Vec<u8>) -> Result<Vec<String>> {
    let text = match name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("txt") => {
            String::from_utf8(data).map_err(|_| AppError::Invalid("Text files must use UTF-8."))?
        }
        Some("pdf") if data.starts_with(b"%PDF-") => pdf_extract::extract_text_from_mem(&data)
            .map_err(|_| {
                AppError::Invalid("Could not read this PDF. Check for password protection.")
            })?,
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
    let chunks = chunking::split(text);
    if chunks.len() > chunking::MAX_CHUNKS {
        return Err(AppError::Invalid(
            "More than 256 chunks. Split this document first.",
        ));
    }
    Ok(chunks)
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
        let chunks = tokio::task::spawn_blocking(move || extract(&filename, data))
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
        self.store(&document, chunks, vectors).await?;
        Ok(document)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_uploads() {
        assert_eq!(
            extract("a.TXT", b" hello ".to_vec()).unwrap(),
            vec!["hello"]
        );
        assert!(extract("a.txt", vec![255]).is_err());
        assert!(extract("a.txt", vec![32]).is_err());
        assert!(extract("a.pdf", b"hello".to_vec()).is_err());
        assert!(extract("a.exe", vec![]).is_err());
        assert!(extract("big.txt", vec![65; 500_000]).is_err());
    }
}
