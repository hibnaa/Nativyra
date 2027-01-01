//! Markdown as native controls: text, lists, tables and code with colors.
//!
//! Text from strangers is safe to show. HTML appears as it was written,
//! pictures as links, and nothing is loaded or opened by itself. Formulas are
//! shown in their source form.
mod highlight;
mod model;
mod view;
pub use highlight::{Token, highlight};
pub use view::{Markdown, MarkdownEvent, Palette, Style};
