//! Kernlogik von Halterwerk, unabhängig von der Oberfläche.

pub mod customizer;
pub mod export;
pub mod fehler;
pub mod filter;
pub mod geraete;
pub mod konstruktion;
#[cfg(feature = "http")]
pub mod llm;
pub mod material;
pub mod mesh;
pub mod module;
pub mod openscad;
#[cfg(feature = "http")]
pub mod pipeline;
pub mod projekte;
pub mod protokoll;
pub mod pruefung;
pub mod schrauben;
pub mod slicer;
pub mod speicher;

pub use fehler::{Ergebnis, Fehler};
