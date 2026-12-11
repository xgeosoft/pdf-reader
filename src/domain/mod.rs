//! Domain layer: pure logic, no I/O, fully unit-testable.
//!
//! Dependency rule: this layer never imports egui, pdfium-render or std::fs.

pub mod document;
pub mod navigation;
pub mod search;