//! Reading a request's fields: the ones more than one feature's requests have. Must not: know a request.

use serde_json::Value;

use crate::scripting::ApiError;

/// `p[key]` as text; absent or null is `None`, anything else is a bad request.
pub fn opt_str<'a>(p: &'a Value, key: &str) -> Result<Option<&'a str>, ApiError> {
    match p.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(ApiError::bad_request(format!("{key} must be text"))),
    }
}

/// `opt_str`, where absent or null is a bad request.
pub fn required_str<'a>(p: &'a Value, key: &str) -> Result<&'a str, ApiError> {
    opt_str(p, key)?.ok_or_else(|| ApiError::bad_request(format!("{key} is missing")))
}

#[cfg(test)]
#[path = "params_tests.rs"]
mod tests;
