//! # Machine embroidery
//!
//! Turns shapes into stitches and writes the files embroidery machines sew from. Everything is in
//! millimetres, y down; nothing here knows about documents (`vansoncraft_cad::embroidery` walks
//! one and builds the [`Design`]).
//!
//! - [`geom`]: points, transforms, splines, polygons with boolean and offset operations.
//! - [`model`]: a [`Design`] made of [`EmbObject`]s (running lines, satin columns, fills).
//! - [`mod@digitize`]: painted art to a design, the stitch types and the order picked for it.
//! - [`engine`]: an object to its stitches, a design to its machine [`Pattern`].
//! - [`direction`]: which way the stitches of a shape run.
//! - [`satin_line`]: a stroke as a satin column; [`brush`]: the width profiles it uses.
//! - [`sequence`]: a sewing order with few thread changes.
//! - [`threads`], [`fabrics`], [`stats`]: thread colours, presets for materials, stitch counts and
//!   sewing time.
//! - [`mod@formats`]: DST, PES, JEF, EXP, VP3, XXX, PEC and U01 files, written and read.
//!
//! The engine and the file formats are adapted from StitchFoundry's `sf-core` and `sf-formats`
//! (<https://github.com/StitchFoundry/StitchFoundry>, commit 85e9c31, MIT OR Apache-2.0), cut down
//! to what exporting a drawing needs: see `NOTICE`.

#![forbid(unsafe_code)]

pub mod brush;
pub mod decor;
pub mod digitize;
pub mod direction;
pub mod engine;
pub mod fabrics;
pub mod formats;
pub mod geom;
pub mod hoops;
pub mod model;
pub mod pattern;
pub mod satin_line;
pub mod sequence;
pub mod stats;
pub mod threads;
pub mod travel;

pub use geom::{Affine, BBox, Point};
pub use model::*;
pub use pattern::{Cmd, ColorBlock, Pattern, Stitch};
pub use threads::{Rgb, Thread};
