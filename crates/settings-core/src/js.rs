//! JavaScript's semantics, where the page's logic leans on them.
//!
//! `hypr.js` says it is "ported line-for-line from the shell's Settings.qml +
//! HyprMon.qml so both writers emit byte-identical files", and the Rust port
//! keeps that promise: a number in a Lua line prints the way JavaScript's
//! template literal printed it (`0.5`, `1`, `71.2633`, never `1.0`),
//! `toFixed` rounds the way JavaScript rounds (half up on the exact binary
//! value, where Rust's `{:.2}` rounds half to even), `Math.round` goes to
//! +∞ on a tie, and an object written with `JSON.stringify(v, null, 2)` keeps
//! its keys in the order JavaScript kept them. `tests/hypr_parity.rs` runs the
//! old JS beside these and compares the bytes.
//!
//! [`Val`] is a JSON value the way JavaScript holds one: objects keep their
//! keys' insertion order (serde_json's `Map` sorts them unless a feature is
//! turned on for the whole build — and the Tauri build must keep its sorted
//! `user-theme.json`).

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Numbers
// ---------------------------------------------------------------------------

/// `String(x)` / a template literal's `${x}` for a number
/// (ECMAScript Number::toString, radix 10).
pub fn num(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into(); // -0 too
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    let neg = x < 0.0;
    // the shortest digits that read back as x: Rust's `{:e}` gives them
    // (d.ddddde±n), the same digits ECMAScript asks for
    let e = format!("{:e}", x.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp.parse::<i32>().unwrap_or(0) + 1; // the decimal point sits after n digits
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    if k <= n && n <= 21 {
        s.push_str(&digits);
        s.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        s.push_str(&digits[..n as usize]);
        s.push('.');
        s.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        s.push_str("0.");
        s.extend(std::iter::repeat_n('0', (-n) as usize));
        s.push_str(&digits);
    } else {
        let e = n - 1;
        let sign = if e < 0 { '-' } else { '+' };
        s.push_str(&digits[..1]);
        if k > 1 {
            s.push('.');
            s.push_str(&digits[1..]);
        }
        s.push('e');
        s.push(sign);
        s.push_str(&e.abs().to_string());
    }
    s
}

/// `x.toFixed(digits)`: rounds the exact binary value half up ("if there are
/// two such n, pick the larger n"); Rust's `{:.2}` would round a tie to even.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.abs() >= 1e21 || x.is_infinite() {
        return num(x);
    }
    let neg = x < 0.0;
    // the exact decimal expansion of the double (at most 1074 fractional
    // digits), then the rounding by hand
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut ds: Vec<u8> = int
        .bytes()
        .chain(frac.bytes().take(digits))
        .map(|b| b - b'0')
        .collect();
    let rest = &frac.as_bytes()[digits.min(frac.len())..];
    let up = rest.first().is_some_and(|d| *d >= b'5');
    if up {
        let mut i = ds.len();
        loop {
            if i == 0 {
                ds.insert(0, 1);
                break;
            }
            i -= 1;
            if ds[i] == 9 {
                ds[i] = 0;
            } else {
                ds[i] += 1;
                break;
            }
        }
    }
    let int_len = ds.len() - digits;
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    for d in &ds[..int_len] {
        s.push((b'0' + d) as char);
    }
    if digits > 0 {
        s.push('.');
        for d in &ds[int_len..] {
            s.push((b'0' + d) as char);
        }
    }
    s
}

/// `Math.round(x)`: the nearest integer, a tie towards +∞ (`-2.5` → `-2`).
pub fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

/// A number as JSON the way `JSON.stringify` writes it: an integral value
/// without a fraction (`6`, not serde_json's `6.0` for an f64), NaN and the
/// infinities as `null`.
pub fn num_json(x: f64) -> Value {
    if !x.is_finite() {
        return Value::Null;
    }
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        return Value::from(x as i64);
    }
    serde_json::Number::from_f64(x)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

/// JavaScript's `\s` (WhiteSpace and LineTerminator) — not Rust's
/// `char::is_whitespace`, which takes U+0085 and leaves U+FEFF out.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `s.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

/// `parseFloat(s)`: the longest decimal literal at the start (after white
/// space), `Infinity` included; NaN when there is none.
pub fn parse_float(s: &str) -> f64 {
    let s = s.trim_start_matches(is_space);
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if s[i..].starts_with("Infinity") {
        return if b.first() == Some(&b'-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        let j = i + 1;
        let mut k = j;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if digits > 0 || k > j {
            digits += k - j;
            i = k;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    // an exponent only counts with at least one digit after it
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut k = i + 1;
        if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
            k += 1;
        }
        let ds = k;
        while k < b.len() && b[k].is_ascii_digit() {
            k += 1;
        }
        if k > ds {
            i = k;
        }
    }
    s[..i].parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt(s)` with no radix: decimal, or hexadecimal after `0x`.
pub fn parse_int(s: &str) -> f64 {
    let s = s.trim_start_matches(is_space);
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let (radix, rest) = if rest.starts_with("0x") || rest.starts_with("0X") {
        (16, &rest[2..])
    } else {
        (10, rest)
    };
    let mut v = 0f64;
    let mut any = false;
    for c in rest.chars() {
        match c.to_digit(radix) {
            Some(d) => {
                v = v * f64::from(radix) + f64::from(d);
                any = true;
            }
            None => break,
        }
    }
    if !any {
        return f64::NAN;
    }
    if neg {
        -v
    } else {
        v
    }
}

/// `str.toLowerCase()` for what the page lower-cased (hex colours, words).
pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// JavaScript's default `Array.prototype.sort()` order for strings: by UTF-16
/// code units (Rust's `str` order is by UTF-8 bytes, which differs above the
/// Basic Multilingual Plane).
pub fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

/// A JSON value as JavaScript holds it: an object's keys in insertion order.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Val {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Val>),
    Obj(Vec<(String, Val)>),
}

impl Val {
    /// `{}`.
    pub fn obj() -> Val {
        Val::Obj(Vec::new())
    }

    /// Build an object from pairs, in order.
    pub fn from_pairs<K: Into<String>>(pairs: impl IntoIterator<Item = (K, Val)>) -> Val {
        let mut o = Val::obj();
        for (k, v) in pairs {
            o.set(k, v);
        }
        o
    }

    /// `JSON.parse(text)`, keys kept in order (a repeated key keeps its first
    /// place and takes the last value, as JavaScript does).
    pub fn parse(text: &str) -> Result<Val, String> {
        serde_json::from_str::<Val>(text).map_err(|e| e.to_string())
    }

    /// `v[key]` (`undefined` = `None`); only an object has keys here.
    pub fn get(&self, key: &str) -> Option<&Val> {
        match self {
            Val::Obj(kv) => kv.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Val> {
        match self {
            Val::Obj(kv) => kv.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// `v[key] = value`: a key it has keeps its place.
    pub fn set(&mut self, key: impl Into<String>, value: Val) {
        let key = key.into();
        if let Val::Obj(kv) = self {
            match kv.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => kv.push((key, value)),
            }
        }
    }

    /// The own enumerable entries a spread (`{ ...v }`) copies: an object's
    /// pairs, an array's or a string's by index, nothing for the rest.
    pub fn entries(&self) -> Vec<(String, Val)> {
        match self {
            Val::Obj(kv) => kv.clone(),
            Val::Arr(a) => a
                .iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v.clone()))
                .collect(),
            Val::Str(s) => s
                .chars()
                .enumerate()
                .map(|(i, c)| (i.to_string(), Val::Str(c.to_string())))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `{ ...a, ...b }`.
    pub fn spread(parts: &[&Val]) -> Val {
        let mut o = Val::obj();
        for p in parts {
            for (k, v) in p.entries() {
                o.set(k, v);
            }
        }
        o
    }

    /// `Object.values(v)`.
    pub fn values(&self) -> Vec<Val> {
        self.entries().into_iter().map(|(_, v)| v).collect()
    }

    /// `!!v`.
    pub fn truthy(&self) -> bool {
        match self {
            Val::Null => false,
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0 && !n.is_nan(),
            Val::Str(s) => !s.is_empty(),
            Val::Arr(_) | Val::Obj(_) => true,
        }
    }

    /// `Number(v)`.
    pub fn to_number(&self) -> f64 {
        match self {
            Val::Null => 0.0,
            Val::Bool(b) => f64::from(u8::from(*b)),
            Val::Num(n) => *n,
            Val::Str(s) => string_to_number(s),
            Val::Arr(a) => match a.as_slice() {
                [] => 0.0,
                // `String([x])`: null and undefined are "" (`Number([null])` is 0)
                [_] => string_to_number(&self.to_js_string()),
                _ => f64::NAN,
            },
            Val::Obj(_) => f64::NAN,
        }
    }

    /// `String(v)`.
    pub fn to_js_string(&self) -> String {
        match self {
            Val::Null => "null".into(),
            Val::Bool(b) => b.to_string(),
            Val::Num(n) => num(*n),
            Val::Str(s) => s.clone(),
            Val::Arr(a) => a
                .iter()
                .map(|v| {
                    if matches!(v, Val::Null) {
                        String::new()
                    } else {
                        v.to_js_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(","),
            Val::Obj(_) => "[object Object]".into(),
        }
    }

    /// `a === b` (objects and arrays are equal only to themselves, which a
    /// copy never is).
    pub fn strict_eq(&self, other: &Val) -> bool {
        match (self, other) {
            (Val::Null, Val::Null) => true,
            (Val::Bool(a), Val::Bool(b)) => a == b,
            (Val::Num(a), Val::Num(b)) => a == b,
            (Val::Str(a), Val::Str(b)) => a == b,
            _ => false,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s),
            _ => None,
        }
    }

    /// `JSON.stringify(v, null, indent)` (`indent` 0: compact).
    pub fn stringify(&self, indent: usize) -> String {
        let mut out = String::new();
        write_json(self, indent, 0, &mut out);
        out
    }

    /// As serde_json holds it (numbers the way `JSON.stringify` writes them;
    /// the order of keys is serde_json's from here on).
    pub fn to_value(&self) -> Value {
        match self {
            Val::Null => Value::Null,
            Val::Bool(b) => Value::Bool(*b),
            Val::Num(n) => num_json(*n),
            Val::Str(s) => Value::String(s.clone()),
            Val::Arr(a) => Value::Array(a.iter().map(Val::to_value).collect()),
            Val::Obj(kv) => {
                Value::Object(kv.iter().map(|(k, v)| (k.clone(), v.to_value())).collect())
            }
        }
    }

    /// From serde_json (an object's keys in serde_json's order).
    pub fn from_value(v: &Value) -> Val {
        match v {
            Value::Null => Val::Null,
            Value::Bool(b) => Val::Bool(*b),
            Value::Number(n) => Val::Num(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => Val::Str(s.clone()),
            Value::Array(a) => Val::Arr(a.iter().map(Val::from_value).collect()),
            Value::Object(o) => Val::Obj(
                o.iter()
                    .map(|(k, v)| (k.clone(), Val::from_value(v)))
                    .collect(),
            ),
        }
    }
}

impl From<&str> for Val {
    fn from(s: &str) -> Val {
        Val::Str(s.to_string())
    }
}
impl From<String> for Val {
    fn from(s: String) -> Val {
        Val::Str(s)
    }
}
impl From<f64> for Val {
    fn from(n: f64) -> Val {
        Val::Num(n)
    }
}
impl From<bool> for Val {
    fn from(b: bool) -> Val {
        Val::Bool(b)
    }
}

/// `String(undefined)` beside `String(v)`: a missing value prints "undefined".
pub fn string_of(v: Option<&Val>) -> String {
    v.map_or_else(|| "undefined".into(), Val::to_js_string)
}

/// `Number(undefined)` is NaN.
pub fn number_of(v: Option<&Val>) -> f64 {
    v.map_or(f64::NAN, Val::to_number)
}

/// `!!v` with `undefined` false.
pub fn truthy_of(v: Option<&Val>) -> bool {
    v.is_some_and(Val::truthy)
}

/// `v ?? fallback`.
pub fn or_nullish(v: Option<&Val>, fallback: Val) -> Val {
    match v {
        None | Some(Val::Null) => fallback,
        Some(x) => x.clone(),
    }
}

/// `a === b` where either may be `undefined`.
pub fn strict_eq_of(a: Option<&Val>, b: Option<&Val>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.strict_eq(b),
        _ => false,
    }
}

/// ECMAScript StringToNumber.
fn string_to_number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(h, 16).map_or(f64::NAN, |v| v as f64);
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    // a decimal literal only: Rust takes "inf" and "nan", JavaScript does not
    if t.bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        t.parse::<f64>().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

/// ECMAScript's own-property order: integer-like keys ascending, then the
/// rest in insertion order.
fn key_order(kv: &[(String, Val)]) -> Vec<usize> {
    let index = |k: &str| -> Option<u32> {
        if k == "0"
            || (!k.starts_with('0') && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
        {
            k.parse::<u32>().ok().filter(|v| *v < u32::MAX)
        } else {
            None
        }
    };
    let mut ints: Vec<(u32, usize)> = kv
        .iter()
        .enumerate()
        .filter_map(|(i, (k, _))| index(k).map(|n| (n, i)))
        .collect();
    ints.sort();
    let mut order: Vec<usize> = ints.into_iter().map(|(_, i)| i).collect();
    order.extend(
        kv.iter()
            .enumerate()
            .filter(|(_, (k, _))| index(k).is_none())
            .map(|(i, _)| i),
    );
    order
}

fn write_json(v: &Val, indent: usize, depth: usize, out: &mut String) {
    let nl = |out: &mut String, d: usize| {
        if indent > 0 {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', indent * d));
        }
    };
    match v {
        Val::Null => out.push_str("null"),
        Val::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Val::Num(n) => {
            if n.is_finite() {
                out.push_str(&num(*n));
            } else {
                out.push_str("null");
            }
        }
        Val::Str(s) => out.push_str(&Value::String(s.clone()).to_string()),
        Val::Arr(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                write_json(x, indent, depth + 1, out);
            }
            nl(out, depth);
            out.push(']');
        }
        Val::Obj(kv) => {
            if kv.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (n, i) in key_order(kv).into_iter().enumerate() {
                let (k, x) = &kv[i];
                if n > 0 {
                    out.push(',');
                }
                nl(out, depth + 1);
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                if indent > 0 {
                    out.push(' ');
                }
                write_json(x, indent, depth + 1, out);
            }
            nl(out, depth);
            out.push('}');
        }
    }
}

impl<'de> Deserialize<'de> for Val {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Val, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Val;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON value")
            }
            fn visit_unit<E: de::Error>(self) -> Result<Val, E> {
                Ok(Val::Null)
            }
            fn visit_none<E: de::Error>(self) -> Result<Val, E> {
                Ok(Val::Null)
            }
            fn visit_bool<E: de::Error>(self, b: bool) -> Result<Val, E> {
                Ok(Val::Bool(b))
            }
            fn visit_i64<E: de::Error>(self, n: i64) -> Result<Val, E> {
                Ok(Val::Num(n as f64))
            }
            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Val, E> {
                Ok(Val::Num(n as f64))
            }
            fn visit_f64<E: de::Error>(self, n: f64) -> Result<Val, E> {
                Ok(Val::Num(n))
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Val, E> {
                Ok(Val::Str(s.to_string()))
            }
            fn visit_string<E: de::Error>(self, s: String) -> Result<Val, E> {
                Ok(Val::Str(s))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Val, A::Error> {
                let mut a = Vec::new();
                while let Some(v) = seq.next_element::<Val>()? {
                    a.push(v);
                }
                Ok(Val::Arr(a))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Val, A::Error> {
                let mut o = Val::obj();
                while let Some((k, v)) = map.next_entry::<String, Val>()? {
                    o.set(k, v);
                }
                Ok(o)
            }
        }
        d.deserialize_any(V)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_javascript_prints_them() {
        for (x, s) in [
            (1.0, "1"),
            (0.5, "0.5"),
            (71.2633, "71.2633"),
            (16.8835186, "16.8835186"),
            (-0.0, "0"),
            (1.25, "1.25"),
            (100.0, "100"),
            (1e21, "1e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (-2.5, "-2.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
        ] {
            assert_eq!(num(x), s, "{x}");
        }
    }

    #[test]
    fn to_fixed_rounds_a_tie_up_and_the_rest_by_the_exact_value() {
        assert_eq!(to_fixed(0.125, 2), "0.13"); // exactly half: up (Rust's {:.2} gives 0.12)
        assert_eq!(to_fixed(2.8, 2), "2.80");
        assert_eq!(to_fixed(1.005, 2), "1.00"); // 1.00499999… in binary
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(9.999, 2), "10.00");
        assert_eq!(to_fixed(0.1, 2), "0.10");
        assert_eq!(to_fixed(3.5, 0), "4");
        assert_eq!(to_fixed(-1.255, 2), "-1.25");
        assert_eq!(to_fixed(60.0, 2), "60.00");
        assert_eq!(to_fixed(f64::NAN, 2), "NaN");
    }

    #[test]
    fn math_round_and_the_parsers() {
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(0.49999999999999994), 0.0);
        assert_eq!(parse_int("  -42px"), -42.0);
        assert_eq!(parse_int("0x1f"), 31.0);
        assert!(parse_int("px").is_nan());
        assert_eq!(parse_float("0.500000\n"), 0.5);
        assert_eq!(parse_float("1.2.3"), 1.2);
        assert_eq!(parse_float(".5e1x"), 5.0);
        assert_eq!(parse_float("3e"), 3.0);
        assert!(parse_float("e5").is_nan());
    }

    #[test]
    fn objects_keep_their_order_and_stringify_as_javascript_does() {
        let v =
            Val::parse(r#"{"b": 1, "a": [1, 2.5, "x"], "2": null, "1": true, "b": 3}"#).unwrap();
        assert_eq!(
            v.stringify(0),
            r#"{"1":true,"2":null,"b":3,"a":[1,2.5,"x"]}"#
        );
        assert_eq!(
            Val::parse(r#"{"x": {}, "y": []}"#).unwrap().stringify(2),
            "{\n  \"x\": {},\n  \"y\": []\n}"
        );
        let s = Val::spread(&[
            &Val::parse(r#"{"a":1,"b":2}"#).unwrap(),
            &Val::parse(r#"{"b":9,"c":3}"#).unwrap(),
        ]);
        assert_eq!(s.stringify(0), r#"{"a":1,"b":9,"c":3}"#);
    }

    #[test]
    fn coercions() {
        assert_eq!(Val::from("280").to_number(), 280.0);
        assert_eq!(Val::from("").to_number(), 0.0);
        assert!(Val::from("inf").to_number().is_nan());
        assert_eq!(Val::Null.to_number(), 0.0);
        assert!(number_of(None).is_nan());
        assert_eq!(string_of(None), "undefined");
        assert_eq!(
            Val::Arr(vec![Val::Num(1.0), Val::Null]).to_js_string(),
            "1,"
        );
        assert_eq!(num_json(6.0).to_string(), "6");
        assert_eq!(num_json(0.5).to_string(), "0.5");
    }
}
