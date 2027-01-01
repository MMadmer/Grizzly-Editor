//! The object library: the `.object` models by their reference name, and what can be worked out of one.
//!
//! - [`library`] - [`library::Library`]: models read on demand from its folders, parsed once and
//!   shared, with their boxes and picking trees; models that are no file answered by whoever makes
//!   them ([`library::Provider`]), the scene's own terrains and ground among them.
//! - [`facts`] - a model measured: its box, its pivot, what of it stops a body, where one can
//!   stand, the pieces it is made of.

#![forbid(unsafe_code)]

pub mod facts;
pub mod library;
