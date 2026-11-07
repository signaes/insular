//! Abstract syntax tree for `insular` template expressions.

/// A parsed expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A literal value.
    Literal(crate::Value),

    /// A path such as `user.name` or `items.0.name`.
    Path(Vec<PathSegment>),

    /// Logical NOT.
    Not(Box<Expr>),

    /// Logical OR.
    Or(Box<Expr>, Box<Expr>),

    /// Logical AND.
    And(Box<Expr>, Box<Expr>),

    /// Equality.
    Eq(Box<Expr>, Box<Expr>),

    /// Inequality.
    Ne(Box<Expr>, Box<Expr>),

    /// Less than.
    Lt(Box<Expr>, Box<Expr>),

    /// Less than or equal.
    Le(Box<Expr>, Box<Expr>),

    /// Greater than.
    Gt(Box<Expr>, Box<Expr>),

    /// Greater than or equal.
    Ge(Box<Expr>, Box<Expr>),

    /// Null-coalescing operator.
    Coalesce(Box<Expr>, Box<Expr>),

    /// A function call such as `static('img/logo.png')`.
    Call {
        /// Function name.
        name: String,

        /// Arguments, evaluated left-to-right.
        args: Vec<Expr>,
    },
}

/// One segment of a path expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSegment {
    /// A property name.
    Ident(String),

    /// A list index.
    Index(usize),
}

impl Expr {
    /// Collect the root identifiers used by this expression.
    ///
    /// A root identifier is the first segment of every [`Expr::Path`].
    /// Identifiers introduced by `:each` bindings are filtered out by the
    /// caller; this method simply returns every root name.
    pub fn root_identifiers(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.collect_roots(&mut names);
        names
    }

    fn collect_roots(&self, names: &mut Vec<String>) {
        match self {
            Expr::Literal(_) => {}
            Expr::Path(segments) => {
                if let Some(PathSegment::Ident(name)) = segments.first() {
                    names.push(name.clone());
                }
            }
            Expr::Not(inner) => inner.collect_roots(names),
            Expr::Or(left, right)
            | Expr::And(left, right)
            | Expr::Eq(left, right)
            | Expr::Ne(left, right)
            | Expr::Lt(left, right)
            | Expr::Le(left, right)
            | Expr::Gt(left, right)
            | Expr::Ge(left, right)
            | Expr::Coalesce(left, right) => {
                left.collect_roots(names);
                right.collect_roots(names);
            }
            Expr::Call { args, .. } => {
                for arg in args {
                    arg.collect_roots(names);
                }
            }
        }
    }
}
