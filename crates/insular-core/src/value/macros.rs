//! The `value!` literal macro.

/// Construct [`crate::Value`] map and list literals.
///
/// ```
/// use insular_core::{value, Value};
///
/// let v = value![{
///     "users" => [
///         { "id" => 1, "name" => "Ada" },
///         { "id" => 2, "name" => "Grace" }
///     ]
/// }];
///
/// match v {
///     Value::Map(map) => assert_eq!(map.len(), 1),
///     _ => panic!("expected map"),
/// }
/// ```
#[macro_export]
macro_rules! value {
    // Map literal: { "key" => value, ... }
    ({ $($key:expr => $value:tt),* $(,)? }) => {{
        let mut map = ::std::collections::BTreeMap::new();
        $(
            map.insert(
                ::std::string::String::from($key),
                $crate::value!($value)
            );
        )*
        $crate::Value::Map(map)
    }};

    // List literal: [ value, ... ]
    ([ $($value:tt),* $(,)? ]) => {{
        $crate::Value::List(::std::vec![$($crate::value!($value)),*])
    }};

    // Leaf value passed through Into<Value>.
    ($value:expr) => {
        $crate::Value::from($value)
    };
}
