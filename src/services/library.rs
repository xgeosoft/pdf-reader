//! Library service: owns the open PDF document and recent-files list.
//!
//! The `Pdfium` engine handle is leaked once at startup (process-lifetime) so
//! that [`pdfium_render::PdfDocument`] instances loaded from it can be stored
//! as `'static` inside the app state without self-referential borrows.

use std::path::{Path, PathBuf};

use pdfium_render::prelude::*;
use thiserror::Error;
use tracing::{info, warn};

use crate::infrastructure::persistence;

/// Errors that can occur while opening or managing documents.
#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("PDFium engine not initialized")]
    EngineNotInitialized,
    #[error("failed to open PDF: {0}")]
    Open(#[from] PdfiumError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Owns the currently-open document and the recent-files list.
pub struct LibraryService {
    pdfium: Option<&'static Pdfium>,
    document: Option<PdfDocument<'static>>,
    path: Option<PathBuf>,
    recent_files: Vec<PathBuf>,
    max_recent: usize,
}

impl LibraryService {
    /// Create a service with the given PDFium engine reference (leaked at startup).
    pub fn new(pdfium: &'static Pdfium) -> Self {
        Self {
            pdfium: Some(pdfium),
            document: None,
            path: None,
            recent_files: Vec::new(),
            max_recent: 10,
        }
    }

    /// Open a PDF file and return the page count.
    pub fn open(&mut self, path: &Path) -> Result<usize, LibraryError> {
        let pdfium = self.pdfium.ok_or(LibraryError::EngineNotInitialized)?;

        // Close any previously-open document before loading the new one.
        self.document = None;
        self.path = None;

        let doc = pdfium.load_pdf_from_file(path, None::<&str>)?;
        let page_count = doc.pages().len() as usize;

        info!(path = %path.display(), pages = page_count, "opened document");

        self.document = Some(doc);
        self.path = Some(path.to_path_buf());
        self.push_recent(path);

        Ok(page_count)
    }

    /// Close the currently-open document.
    pub fn close(&mut self) {
        if let Some(ref path) = self.path {
            info!(path = %path.display(), "closed document");
        }
        self.document = None;
        self.path = None;
    }

    /// Return a reference to the open document, if any.
    pub fn document(&self) -> Option<&PdfDocument<'static>> {
        self.document.as_ref()
    }

    /// Return the path of the currently-open document, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Return the recent-files list (most-recent first).
    pub fn recent_files(&self) -> &[PathBuf] {
        &self.recent_files
    }

    /// Load the recent-files list from persistent storage.
    pub fn load_recent_files(&mut self) {
        match persistence::load_recent_files() {
            Ok(paths) => {
                self.recent_files = paths;
                info!(count = self.recent_files.len(), "loaded recent files");
            }
            Err(e) => {
                warn!(error = %e, "failed to load recent files");
            }
        }
    }

    /// Persist the recent-files list.
    pub fn save_recent_files(&self) {
        if let Err(e) = persistence::save_recent_files(&self.recent_files) {
            warn!(error = %e, "failed to save recent files");
        }
    }

    fn push_recent(&mut self, path: &Path) {
        // Remove duplicates.
        self.recent_files.retain(|p| p != path);
        // Insert at front.
        self.recent_files.insert(0, path.to_path_buf());
        // Trim to max.
        self.recent_files.truncate(self.max_recent);
        self.save_recent_files();
    }
}