#![forbid(unsafe_code)]

pub mod adapter;
pub mod engine;
pub mod framework;
pub mod languages;
pub mod line_index;
pub mod rules;
pub mod types;

/// Whether a JSON value received from JS was `undefined` (`{"$undefined": true}`).
pub fn is_undefined(value: &serde_json::Value) -> bool {
    value.as_object().is_some_and(|o| {
        o.len() == 1 && o.get("$undefined") == Some(&serde_json::Value::Bool(true))
    })
}

/// JS `Math.round`: nearest integer, halves toward +infinity, preserving -0.0.
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x == x.trunc() {
        return x;
    }
    let floor = x.floor();
    let r = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

/// Format an `f64` as a JSON value matching JS `JSON.stringify` (integer-valued floats as ints).
pub fn js_number(n: f64) -> serde_json::Value {
    if !n.is_finite() {
        serde_json::Value::Null
    } else if n == 0.0 {
        serde_json::Value::from(0)
    } else if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Value::from(n)
    }
}

/// Format an `f64` as a string matching JS `${n}` (no trailing `.0` on whole numbers).
pub fn js_number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        return (n as i64).to_string();
    }
    n.to_string()
}
