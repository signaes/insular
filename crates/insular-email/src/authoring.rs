//! TypeScript declarations for editor support of TSX email authoring.

/// The `@insular/email` ambient authoring declaration file.
///
/// Write this text to `.insular/email.d.ts` (for example with
/// `insular email types --out .insular/email.d.ts`) and include it in your
/// `tsconfig.json`. It declares the `@insular/email` module, `.html` component
/// imports, JSX and the `defineEmail` contract for editors.
pub fn authoring_types() -> &'static str {
    include_str!("../authoring.d.ts")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn authoring_types_cover_email_contract() {
        let types = authoring_types();
        assert!(types.contains("declare module \"@insular/email\""));
        assert!(types.contains("export function defineEmail"));
        assert!(types.contains("export const EmailButton"));
        assert!(types.contains("declare module \"*.html\""));
        assert!(types.contains("declare namespace JSX"));
    }
}
