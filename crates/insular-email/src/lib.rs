//! `insular-email` renders insular components to email-client-safe HTML.
//!
//! The crate provides [`EmailTemplate::load`] and [`EmailTemplate::render`] for
//! `.html` and static TSX (`.tsx`) email templates. It strips JavaScript,
//! islands, salt, bridge, and other runtime artifacts, then wraps the body in a
//! minimal email boilerplate unless the template is already a full HTML
//! document.
//!
//! Built-in components (`email-container`, `email-section`, `email-row`,
//! `email-column`, `email-text`, `email-button`, `email-image`, `email-link`,
//! `email-divider`) are available without explicit imports and use inline-only
//! styles rendered from a named color/spacing/type token table for broad
//! email-client compatibility. In TSX they are available as direct `email-*`
//! tags or as `Email*` named imports from `@insular/email`.
//!
//! # Example
//!
//! ```rust
//! use insular_email::{EmailTemplate, EmailProps};
//!
//! # fn example() -> Result<(), Box<dyn std::error::Error>> {
//! let template = EmailTemplate::load(std::path::Path::new("welcome.html"))?;
//! let props = EmailProps::from_json(r#"{"name":"Ada"}"#)?;
//! let html = template.render(&props)?;
//! # Ok(())
//! # }
//! ```
//!
//! # TSX authoring
//!
//! TSX email modules use the static `defineEmail` contract from
//! `@insular/email` and the email-safe subset: props, slots, conditionals and
//! `.map()` lists are supported; scripts, controls, islands, salt/bridge
//! bindings and other browser-only constructs are rejected with located
//! diagnostics. Use [`authoring_types`] for editor declarations.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod error;
pub mod props;

mod authoring;
mod boilerplate;
mod components;
mod functions;
mod sanitize;
mod template;
mod tokens;

pub use crate::authoring::authoring_types;
pub use crate::error::EmailError;
pub use crate::props::EmailProps;
pub use crate::template::EmailTemplate;
