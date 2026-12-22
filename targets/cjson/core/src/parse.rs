//! The parse entry path of `cJSON.c`: `cJSON_Parse*`, the parse buffer and its accessors, `skip_utf8_bom`,
//! `buffer_skip_whitespace`, `parse_value` and the value parsers.
//!
//! Translated so far: the entry points, the buffer, the BOM/whitespace skipping, `parse_value` with the literals
//! `null`/`false`/`true`, and `parse_number`. `parse_string`, `parse_array` and `parse_object` are not translated yet:
//! an input that reaches one of them answers [`NotTranslated`] for the whole call, never a guessed result.

use crate::tree::{self, Item};
use crate::NotTranslated;

/// A successful parse.
#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    /// the root item
    pub item: Item,
    /// `*return_parse_end - value`
    pub end: usize,
}

/// A failed parse: the C returns `NULL` and records the position in `global_error` (`cJSON_GetErrorPtr`) and in
/// `*return_parse_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// `global_error.position`, also `*return_parse_end - value`
    pub position: usize,
}

/// What the parse entry points return. The outer `Err` means the input reached an untranslated value parser; it goes
/// away when the family is complete.
pub type ParseResult = Result<Result<Parsed, ParseError>, NotTranslated>;

/// `parse_buffer`. `length` is `content.len()`; the C `hooks` field has no counterpart.
struct ParseBuffer<'a> {
    content: &'a [u8],
    offset: usize,
    /// how deeply nested (in arrays/objects) the input is at `offset`; used by `parse_array`/`parse_object`
    #[allow(dead_code)]
    depth: usize,
}

impl ParseBuffer<'_> {
    fn length(&self) -> usize {
        self.content.len()
    }

    /// `can_read(buffer, size)`: `size` bytes are left, starting at `offset`.
    fn can_read(&self, size: usize) -> bool {
        self.offset + size <= self.length()
    }

    /// `can_access_at_index(buffer, index)`
    fn can_access_at_index(&self, index: usize) -> bool {
        self.offset + index < self.length()
    }

    /// `buffer_at_offset(buffer)[index]`; only called after a `can_access_at_index`/`can_read` check.
    fn at(&self, index: usize) -> u8 {
        self.content[self.offset + index]
    }

    /// `strncmp(buffer_at_offset(buffer), literal, n) == 0` after `can_read(buffer, n)`, for a literal without NUL in
    /// its first `n` bytes: plain byte equality.
    fn starts_with(&self, literal: &[u8]) -> bool {
        self.can_read(literal.len())
            && &self.content[self.offset..self.offset + literal.len()] == literal
    }
}

/// `buffer_skip_whitespace`: skips every byte `<= 32` (NUL included). If that reaches the end, the offset steps back
/// onto the last byte. The C's `NULL` buffer/content checks have no counterpart (a slice is never NULL).
fn buffer_skip_whitespace(buffer: &mut ParseBuffer) {
    if !buffer.can_access_at_index(0) {
        return;
    }
    while buffer.can_access_at_index(0) && buffer.at(0) <= 32 {
        buffer.offset += 1;
    }
    if buffer.offset == buffer.length() {
        buffer.offset -= 1;
    }
}

/// `skip_utf8_bom`: returns `false` where the C returns `NULL` (offset not 0). The C checks
/// `can_access_at_index(buffer, 4)`, so a BOM is only skipped when the buffer has at least 5 bytes.
fn skip_utf8_bom(buffer: &mut ParseBuffer) -> bool {
    if buffer.offset != 0 {
        return false;
    }
    if buffer.can_access_at_index(4) && buffer.starts_with(b"\xEF\xBB\xBF") {
        buffer.offset += 3;
    }
    true
}

/// The prefix `strtod` converts, for a string made only of `0-9 + - e E .` (what `parse_number` copies): an optional
/// sign, digits with an optional `.` (at least one digit overall), then an exponent only if it has a digit. Hex floats,
/// `inf` and `nan` need letters that cannot occur. Returns the value and the length converted, `None` if `strtod`
/// converts nothing. glibc's `strtod` rounds correctly to nearest, as does Rust's `f64` parsing, and both give
/// `±inf` on overflow and a correctly rounded subnormal or `±0` on underflow.
fn strtod_prefix(s: &[u8]) -> Option<(f64, usize)> {
    let digits = |from: usize| s[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut i = 0;
    if matches!(s.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let int_digits = digits(i);
    i += int_digits;
    let mut frac_digits = 0;
    if s.get(i) == Some(&b'.') {
        frac_digits = digits(i + 1);
        i += 1 + frac_digits;
    }
    if int_digits + frac_digits == 0 {
        return None;
    }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(s.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp_digits = digits(j);
        if exp_digits > 0 {
            i = j + exp_digits;
        }
    }
    let text = std::str::from_utf8(&s[..i]).ok()?;
    Some((text.parse::<f64>().ok()?, i))
}

/// `parse_number`. The default build has no `ENABLE_LOCALES`, so the decimal point is always `.` and the C's
/// locale substitution is the identity. The C's temporary copy only serves to NUL-terminate the input for `strtod`.
fn parse_number(item: &mut Item, input_buffer: &mut ParseBuffer) -> bool {
    let mut number_string_length = 0;
    while input_buffer.can_access_at_index(number_string_length)
        && matches!(
            input_buffer.at(number_string_length),
            b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.'
        )
    {
        number_string_length += 1;
    }
    let start = input_buffer.offset;
    let Some((number, consumed)) =
        strtod_prefix(&input_buffer.content[start..start + number_string_length])
    else {
        return false; // parse_error
    };

    item.valuedouble = number;
    // use saturation in case of overflow
    item.valueint = if number >= i32::MAX as f64 {
        i32::MAX
    } else if number <= i32::MIN as f64 {
        i32::MIN
    } else {
        number as i32
    };
    item.item_type = tree::NUMBER;
    input_buffer.offset += consumed;
    true
}

/// `parse_value`: dispatches on the next bytes. `Ok(false)` is the C's `false` (parse error).
fn parse_value(item: &mut Item, input_buffer: &mut ParseBuffer) -> Result<bool, NotTranslated> {
    if input_buffer.starts_with(b"null") {
        item.item_type = tree::NULL;
        input_buffer.offset += 4;
        return Ok(true);
    }
    if input_buffer.starts_with(b"false") {
        item.item_type = tree::FALSE;
        input_buffer.offset += 5;
        return Ok(true);
    }
    if input_buffer.starts_with(b"true") {
        item.item_type = tree::TRUE;
        item.valueint = 1;
        input_buffer.offset += 4;
        return Ok(true);
    }
    if !input_buffer.can_access_at_index(0) {
        return Ok(false);
    }
    match input_buffer.at(0) {
        b'"' => Err(NotTranslated), // parse_string
        b'-' | b'0'..=b'9' => Ok(parse_number(item, input_buffer)),
        b'[' => Err(NotTranslated), // parse_array
        b'{' => Err(NotTranslated), // parse_object
        _ => Ok(false),
    }
}

/// `cJSON_ParseWithLengthOpts(value, value.len(), &end, require_null_terminated)`. The C's `value == NULL` case is
/// the shim's to handle; `cJSON_New_Item` cannot fail here.
pub fn parse_with_length_opts(value: &[u8], require_null_terminated: bool) -> ParseResult {
    let mut buffer = ParseBuffer {
        content: value,
        offset: 0,
        depth: 0,
    };
    let fail = |buffer: &ParseBuffer| {
        let position = if buffer.offset < buffer.length() {
            buffer.offset
        } else {
            buffer.length().saturating_sub(1)
        };
        Ok(Err(ParseError { position }))
    };
    if value.is_empty() {
        return fail(&buffer);
    }

    let mut item = tree::new_item();
    // parse_value(item, buffer_skip_whitespace(skip_utf8_bom(&buffer))): a NULL buffer fails parse_value
    if !skip_utf8_bom(&mut buffer) {
        return fail(&buffer);
    }
    buffer_skip_whitespace(&mut buffer);
    if !parse_value(&mut item, &mut buffer)? {
        return fail(&buffer);
    }

    // if we require null-terminated JSON without appended garbage, skip and then check for a null terminator
    if require_null_terminated {
        buffer_skip_whitespace(&mut buffer);
        if buffer.offset >= buffer.length() || buffer.at(0) != 0 {
            return fail(&buffer);
        }
    }
    Ok(Ok(Parsed {
        item,
        end: buffer.offset,
    }))
}

/// `cJSON_ParseWithLength`: no `return_parse_end`, `require_null_terminated` off. The error position is what the C
/// leaves in `global_error`.
pub fn parse_with_length(value: &[u8]) -> ParseResult {
    parse_with_length_opts(value, false)
}

/// `cJSON_ParseWithOpts`: the C takes a NUL-terminated string and parses `strlen(value) + 1` bytes, terminator
/// included. `value` is read up to its first NUL, as `strlen` does; a slice without a NUL is treated as terminated
/// right after its end.
pub fn parse_with_opts(value: &[u8], require_null_terminated: bool) -> ParseResult {
    match value.iter().position(|&c| c == 0) {
        Some(nul) => parse_with_length_opts(&value[..=nul], require_null_terminated),
        None => {
            let mut terminated = Vec::with_capacity(value.len() + 1);
            terminated.extend_from_slice(value);
            terminated.push(0);
            parse_with_length_opts(&terminated, require_null_terminated)
        }
    }
}

/// `cJSON_Parse`: `cJSON_ParseWithOpts(value, 0, 0)`.
pub fn parse(value: &[u8]) -> ParseResult {
    parse_with_opts(value, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(r: ParseResult) -> Parsed {
        r.expect("translated").expect("parse succeeds")
    }
    fn err(r: ParseResult) -> usize {
        r.expect("translated").expect_err("parse fails").position
    }

    #[test]
    fn strtod_grammar() {
        let p = |s: &str| strtod_prefix(s.as_bytes());
        assert_eq!(p("1."), Some((1.0, 2)));
        assert_eq!(p(".5"), Some((0.5, 2)));
        assert_eq!(p("-.5e1"), Some((-5.0, 5)));
        assert_eq!(p("1.e2"), Some((100.0, 4)));
        assert_eq!(p("1e"), Some((1.0, 1)));
        assert_eq!(p("1e+"), Some((1.0, 1)));
        assert_eq!(p("1e+-2"), Some((1.0, 1)));
        assert_eq!(p("12-3"), Some((12.0, 2)));
        assert_eq!(p("-"), None);
        assert_eq!(p("-."), None);
        assert_eq!(p("-+1"), None);
        assert_eq!(p("1e999").map(|r| r.0), Some(f64::INFINITY));
        assert!(p("-0").unwrap().0.is_sign_negative());
    }

    #[test]
    fn literals_numbers_and_positions() {
        let r = ok(parse_with_length_opts(b" true x", false));
        assert_eq!(
            (r.item.item_type, r.item.valueint, r.end),
            (tree::TRUE, 1, 5)
        );
        let r = ok(parse_with_length_opts(b"3e9", false));
        assert_eq!((r.item.valueint, r.item.valuedouble), (i32::MAX, 3e9));
        assert_eq!(err(parse_with_length_opts(b"", false)), 0);
        assert_eq!(err(parse_with_length_opts(b"   ", false)), 2);
        assert_eq!(err(parse_with_length_opts(b"1 ", true)), 1);
        assert_eq!(ok(parse_with_length_opts(b"1 \0", true)).end, 2);
        assert_eq!(err(parse_with_length_opts(b"1", true)), 0);
        // the BOM is only skipped when the buffer has at least 5 bytes
        assert_eq!(ok(parse_with_length_opts(b"\xEF\xBB\xBF12", false)).end, 5);
        assert_eq!(err(parse_with_length_opts(b"\xEF\xBB\xBF1", false)), 0);
        assert_eq!(parse_with_length_opts(b"\"a\"", false), Err(NotTranslated));
    }

    #[test]
    fn wrappers_delegate() {
        assert_eq!(parse(b"1"), parse_with_length_opts(b"1\0", false));
        assert_eq!(parse(b"1\0garbage"), parse_with_length_opts(b"1\0", false));
        assert_eq!(
            parse_with_opts(b"1 x", true),
            parse_with_length_opts(b"1 x\0", true)
        );
        assert_eq!(
            parse_with_length(b"1 x"),
            parse_with_length_opts(b"1 x", false)
        );
    }
}
