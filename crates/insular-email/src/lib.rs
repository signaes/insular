//! `insular-email` renders insular components to email-client-safe HTML.
//!
//! The crate provides [`EmailTemplate::load`] and [`EmailTemplate::render`]. It
//! strips JavaScript, islands, salt, bridge, and other runtime artifacts, then
//! wraps the body in a minimal email boilerplate unless the template is already
//! a full HTML document.
//!
//! Built-in components (`email-container`, `email-section`, `email-row`,
//! `email-column`, `email-text`, `email-button`, `email-image`, `email-link`,
//! `email-divider`) are available without explicit imports and use inline-only
//! styles for broad email-client compatibility.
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

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod error;
pub mod props;

mod boilerplate;
mod components;
mod functions;
mod sanitize;
mod template;

pub use crate::error::EmailError;
pub use crate::props::EmailProps;
pub use crate::template::EmailTemplate;
