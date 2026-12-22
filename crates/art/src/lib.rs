//! VansonCraft's drawing knowledge.
//!
//! A [`scene::Scene`] says in a few words what is in a picture and how it relates: a vase on a
//! table, a robot waiting on a bench. This crate knows how such things are built, stand, bend and
//! take light, and compiles the scene into ordinary editable vector art ([`compile`]). It keeps
//! the scene with the document ([`sync`]), so one thing can be changed later while everything else,
//! including what a person has drawn or adjusted since, stays as it is.
//!
//! Nothing here calls a model or a service: the knowledge is construction (surfaces of revolution,
//! bending stems, linked limbs), one light, and rules of drawing, all repeatable from the seed.
#![forbid(unsafe_code)]

pub mod chance;
pub mod compile;
pub mod critic;
pub mod curve;
pub mod lessons;
pub mod node;
pub mod paint;
pub mod scene;
pub mod select;
pub mod solid;
pub mod space;
pub mod spec;
pub mod stage;
pub mod sync;
pub mod things;
pub mod tone;

/// The version of the scene format this crate reads and writes.
pub const VERSION: u64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Something in the scene can't be used as said.
    #[error("{0}")]
    Scene(String),
    /// A kind of thing the engine can't draw.
    #[error("{message}")]
    Unknown { word: String, message: String },
}
