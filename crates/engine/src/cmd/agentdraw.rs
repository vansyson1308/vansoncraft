//! Drawing helpers for agents (PLAN.md, batch C): commands that put a whole construction in place
//! in one call, where an agent would otherwise work out the numbers itself and make several calls.
//!
//! - `path.create {through}` (in `create.rs`): a smooth path through given points
//!   ([`through::through_path`]).
//! - `guide.layout`: ruler guides and guide circles for the rule of thirds, the golden section,
//!   concentric circles or a centred frame of a ratio, on one artboard ([`guides`]).
//! - `artboard.preset`, `artboard.presets`: artboards of common sizes, a business card with its
//!   bleed ([`artboards`]).
//! - `effect.preset`: tuned combinations of the live Stylize effects ([`effects`]).
//!
//! Each one that edits the document makes one undo step, and replies with what it made.

pub(crate) mod artboards;
pub(crate) mod effects;
pub(crate) mod guides;
pub(crate) mod through;

use super::CommandSpec;

pub fn specs() -> Vec<CommandSpec> {
    let mut v = guides::specs();
    v.extend(artboards::specs());
    v.extend(effects::specs());
    v
}
