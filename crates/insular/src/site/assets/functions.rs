use super::*;

/// Function registry supplied to template expressions during rendering.
#[derive(Debug, Clone)]
pub struct AssetFunctions {
    manifest: AssetManifest,
    url_style: UrlStyle,
    missing: RefCell<Vec<String>>,
    json_root: Option<std::path::PathBuf>,
    json_cache: RefCell<BTreeMap<String, Value>>,
}

impl AssetFunctions {
    /// Create a new registry backed by a manifest.
    pub fn new(manifest: AssetManifest, url_style: UrlStyle) -> Self {
        Self {
            manifest,
            url_style,
            missing: RefCell::new(Vec::new()),
            json_root: None,
            json_cache: RefCell::new(BTreeMap::new()),
        }
    }

    /// Configure the site root used to resolve `json('path', 'key')` calls.
    pub fn with_json_root(mut self, root: impl Into<std::path::PathBuf>) -> Self {
        self.json_root = Some(root.into());
        self
    }

    /// Clear the list of missing asset references.
    pub fn clear_missing(&self) {
        self.missing.borrow_mut().clear();
    }

    /// Take the list of missing asset references.
    pub fn take_missing(&self) -> Vec<String> {
        self.missing.borrow_mut().drain(..).collect()
    }

    /// Rewrite a URL found inside a markdown link or image.
    ///
    /// Absolute URLs, anchors, and mail/tel links are left unchanged. Insular
    /// helper calls such as `static('img/hero.jpg')` are evaluated. Plain
    /// relative paths are resolved against `static/` and rewritten to their
    /// hashed URLs when the file exists; otherwise the reference is recorded
    /// as missing.
    pub fn rewrite_markdown_url(
        &self,
        url: &str,
        props: &std::collections::BTreeMap<String, Value>,
    ) -> String {
        if Self::is_absolute_url(url) {
            return url.to_string();
        }

        if Self::looks_like_helper(url) {
            return match self.eval_url_expression(url, props) {
                Some(value) => value,
                None => {
                    self.missing.borrow_mut().push(url.to_string());
                    url.to_string()
                }
            };
        }

        let logical = self.static_logical_for_relative_url(url);

        if let Some(hashed) = self.manifest.urls.get(&logical) {
            return hashed.clone();
        }

        self.missing.borrow_mut().push(logical);
        url.to_string()
    }

    fn is_absolute_url(url: &str) -> bool {
        url.starts_with("http://")
            || url.starts_with("https://")
            || url.starts_with("//")
            || url.starts_with('#')
            || url.starts_with("mailto:")
            || url.starts_with("tel:")
    }

    fn looks_like_helper(url: &str) -> bool {
        url.starts_with("static(") || url.starts_with("components(") || url.starts_with("root(")
    }

    fn eval_url_expression(&self, url: &str, props: &BTreeMap<String, Value>) -> Option<String> {
        let expr = insular_core::expr::parse(url).ok()?;
        let value = insular_core::expr::eval_with_functions(&expr, props, &BTreeMap::new(), self);

        match value {
            Value::Str(s) => Some(s.into_owned()),
            _ => None,
        }
    }

    fn static_logical_for_relative_url(&self, url: &str) -> String {
        let trimmed = url.trim_start_matches("./").replace('\\', "/");
        let rest = if let Some(stripped) = trimmed.strip_prefix("/static/") {
            stripped
        } else if let Some(stripped) = trimmed.strip_prefix("static/") {
            stripped
        } else {
            &trimmed
        };
        format!("/static/{}", normalize_path_arg(rest))
    }
}

impl AssetFunctions {
    fn json_call(&self, args: &[Value]) -> Option<Value> {
        let path = single_string_arg(args)?.to_string();
        let Some(root) = &self.json_root else {
            self.missing.borrow_mut().push(format!("json:{path}"));
            return Some(Value::Null);
        };
        let Some(resolved) = resolve_json_path(root, &path) else {
            self.missing.borrow_mut().push(format!("json:{path}"));
            return Some(Value::Null);
        };
        let cached = self.json_cache.borrow().get(&path).cloned();
        let value = match cached {
            Some(value) => value,
            None => {
                let loaded = std::fs::read_to_string(&resolved)
                    .ok()
                    .and_then(|raw| insular_core::json::decode(&raw).ok());
                let Some(value) = loaded else {
                    self.missing.borrow_mut().push(format!("json:{path}"));
                    return Some(Value::Null);
                };
                self.json_cache
                    .borrow_mut()
                    .insert(path.clone(), value.clone());
                value
            }
        };
        let Some(key) = args.get(1) else {
            return Some(value);
        };
        let Value::Str(key) = key else {
            return None;
        };
        match lookup_json_path(&value, key.as_ref()) {
            Some(found) => Some(found.clone()),
            None => {
                self.missing.borrow_mut().push(format!("json:{path}.{key}"));
                Some(Value::Null)
            }
        }
    }
}

fn resolve_json_path(root: &std::path::Path, path: &str) -> Option<std::path::PathBuf> {
    let candidate = std::path::Path::new(path);
    if candidate.is_absolute() {
        return None;
    }
    let mut resolved = root.to_path_buf();
    for component in candidate.components() {
        match component {
            std::path::Component::Normal(part) => resolved.push(part),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(resolved)
}

fn lookup_json_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for segment in path.split('.') {
        current = match current {
            Value::Map(map) => map.get(segment)?,
            Value::List(items) => items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

impl ExprFunctions for AssetFunctions {
    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        match name {
            "static" => {
                let path = single_string_arg(args)?;
                self.manifest
                    .static_url(path)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            "components" => {
                let path = single_string_arg(args)?;
                self.manifest
                    .component_url(path)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            "root" => {
                let path = single_string_arg(args)?;
                Some(Value::from(self.manifest.root_url(path, self.url_style)))
            }
            "asset" => {
                let path = single_string_arg(args)?;
                let width = args.get(1).and_then(|value| match value {
                    Value::Int(n) if *n > 0 => Some(*n as u32),
                    Value::Float(f) if *f > 0.0 => Some(*f as u32),
                    _ => None,
                });
                let format = args.get(2).and_then(|value| match value {
                    Value::Str(s) => Some(s.as_ref()),
                    _ => None,
                });
                self.manifest
                    .asset_url(path, width, format)
                    .map(|url| Value::from(url.to_string()))
                    .or_else(|| {
                        self.missing.borrow_mut().push(path.to_string());
                        Some(Value::Null)
                    })
            }
            "json" => self.json_call(args),
            _ => None,
        }
    }
}

fn single_string_arg(args: &[Value]) -> Option<&str> {
    args.first().and_then(|value| match value {
        Value::Str(s) => Some(s.as_ref()),
        _ => None,
    })
}

pub(super) fn normalize_path_arg(path: &str) -> String {
    path.trim_start_matches('/').replace('\\', "/")
}
