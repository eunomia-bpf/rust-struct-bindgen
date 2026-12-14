//!  SPDX-License-Identifier: MIT
//!
//! Copyright (c) 2023, eunomia-bpf
//! All rights reserved.
//!
//! # C cJSON backend
//!
//! Generates the packed structs of the C backend plus, for every struct, the
//! cJSON functions of `c-struct-bindgen -j`:
//!
//! ```c
//! char *marshal_struct_X__to_json_str(const struct X *src);
//! struct X *unmarshal_struct_X__from_json_str(struct X *dst, const char *src);
//! ```
//!
//! The marshal result is freed with `cJSON_free`; unmarshal returns `dst`, or
//! `NULL` when the JSON does not match the struct. Integers up to 32 bits,
//! enums, `bool` and floats become JSON numbers; 64-bit integers and pointers
//! become decimal strings (a JSON number cannot hold every 64-bit value);
//! `char` arrays become strings (up to the first NUL); other arrays become
//! JSON arrays and nested structs JSON objects. `marshal_struct_X__to_json`
//! and `unmarshal_struct_X__from_json` work on a `cJSON` tree instead of a
//! string.

use crate::{
    c::{packed_structs, C_PROLOGUE},
    helper::lookup_types,
};
use anyhow::{anyhow, bail, Result};
use btf::types::{Btf, BtfIntEncoding, BtfType};
use std::fmt::Write;

const HELPERS: &str = r#"
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cJSON.h"

#ifndef RUST_STRUCT_BINDGEN_CJSON_HELPERS
#define RUST_STRUCT_BINDGEN_CJSON_HELPERS
static inline cJSON *rsb_u64_to_json(uint64_t v)
{
    char buf[24];
    snprintf(buf, sizeof(buf), "%" PRIu64, v);
    return cJSON_CreateString(buf);
}
static inline cJSON *rsb_i64_to_json(int64_t v)
{
    char buf[24];
    snprintf(buf, sizeof(buf), "%" PRId64, v);
    return cJSON_CreateString(buf);
}
static inline bool rsb_u64_from_json(const cJSON *j, uint64_t *v)
{
    char *end;
    if (!cJSON_IsString(j) || !j->valuestring[0])
        return false;
    *v = strtoull(j->valuestring, &end, 10);
    return *end == '\0';
}
static inline bool rsb_i64_from_json(const cJSON *j, int64_t *v)
{
    char *end;
    if (!cJSON_IsString(j) || !j->valuestring[0])
        return false;
    *v = strtoll(j->valuestring, &end, 10);
    return *end == '\0';
}
static inline cJSON *rsb_chars_to_json(const char *s, size_t n)
{
    cJSON *j;
    char *buf = malloc(n + 1);
    if (!buf)
        return NULL;
    memcpy(buf, s, n);
    buf[n] = '\0';
    j = cJSON_CreateString(buf);
    free(buf);
    return j;
}
static inline bool rsb_chars_from_json(const cJSON *j, char *s, size_t n)
{
    size_t len;
    if (!cJSON_IsString(j))
        return false;
    len = strlen(j->valuestring);
    if (len > n)
        return false;
    memset(s, 0, n);
    memcpy(s, j->valuestring, len);
    return true;
}
#endif
"#;

/// Generate a C header with the packed structs and their cJSON
/// marshal/unmarshal functions for the specified Btf
pub fn generate_c_json_bindings(btf: &Btf) -> Result<String> {
    let (structs, order) = packed_structs(btf)?;
    let mut out = format!("{}{}{}", C_PROLOGUE, structs, HELPERS);
    for id in order {
        let comp = match btf.type_by_id(id) {
            BtfType::Struct(c) => c,
            _ => bail!("Type {} is not a struct", id),
        };
        let name = comp.name;
        let mut marshal = String::new();
        let mut unmarshal = String::new();
        for m in &comp.members {
            let kind = kind(btf, m.type_id)
                .map_err(|e| anyhow!("struct {} field {}: {}", name, m.name, e))?;
            let expr = format!("src->{}", m.name);
            marshal_value(&mut marshal, "object", Some(m.name), &expr, &kind, 0)?;
            let get = format!("cJSON_GetObjectItemCaseSensitive(object, \"{}\")", m.name);
            let expr = format!("dst->{}", m.name);
            writeln!(unmarshal, "    {{\n        const cJSON *j0 = {};", get)?;
            unmarshal_value(&mut unmarshal, &expr, &kind, 0)?;
            writeln!(unmarshal, "    }}")?;
        }
        let fail = if marshal.is_empty() {
            ""
        } else {
            "fail:\n    cJSON_Delete(object);\n    return NULL;\n"
        };
        write!(
            out,
            r#"
static inline cJSON *marshal_struct_{n}__to_json(const struct {n} *src)
{{
    cJSON *object = cJSON_CreateObject();
    if (!object)
        return NULL;
{marshal}    return object;
{fail}}}
static inline char *marshal_struct_{n}__to_json_str(const struct {n} *src)
{{
    cJSON *object = marshal_struct_{n}__to_json(src);
    char *str = object ? cJSON_PrintUnformatted(object) : NULL;
    cJSON_Delete(object);
    return str;
}}
static inline bool unmarshal_struct_{n}__from_json(struct {n} *dst, const cJSON *object)
{{
    if (!cJSON_IsObject(object))
        return false;
{unmarshal}    return true;
}}
static inline struct {n} *unmarshal_struct_{n}__from_json_str(struct {n} *dst, const char *src)
{{
    cJSON *object = cJSON_Parse(src);
    bool ok = unmarshal_struct_{n}__from_json(dst, object);
    cJSON_Delete(object);
    return ok ? dst : NULL;
}}
"#,
            n = name,
        )?;
    }
    Ok(out)
}

/// How a field is represented in JSON
enum Kind {
    Number,
    U64,
    I64,
    /// `char[N]`, a JSON string
    Chars(u32),
    Array(u32, Box<Kind>),
    Struct(String),
}

fn kind(btf: &Btf, ty_id: u32) -> Result<Kind> {
    let id = lookup_types(btf, ty_id)?;
    Ok(match btf.type_by_id(id) {
        BtfType::Int(i) => match (i.bits, i.encoding) {
            (b, _) if b <= 32 => Kind::Number,
            (64, BtfIntEncoding::Signed) => Kind::I64,
            (64, _) => Kind::U64,
            (b, _) => bail!("Unsupported integer bits {}", b),
        },
        BtfType::Float(_) => Kind::Number,
        BtfType::Enum(e) if e.sz <= 4 => Kind::Number,
        BtfType::Enum(_) => Kind::I64,
        BtfType::Ptr(_) => Kind::U64,
        BtfType::Array(a) => {
            let elem = lookup_types(btf, a.val_type_id)?;
            match btf.type_by_id(elem) {
                BtfType::Int(i) if i.bits == 8 && i.name == "char" => Kind::Chars(a.nelems),
                _ => Kind::Array(a.nelems, Box::new(kind(btf, elem)?)),
            }
        }
        BtfType::Struct(c) if !c.name.is_empty() => Kind::Struct(c.name.to_string()),
        other => bail!("Unsupported field type: {}", other),
    })
}

/// Emit code that adds `expr` to the JSON object or array `parent`, under
/// `key` for an object. Every cJSON item is attached to its parent as soon as
/// it is created, so `goto fail` frees everything with the root object.
fn marshal_value(
    out: &mut String,
    parent: &str,
    key: Option<&str>,
    expr: &str,
    kind: &Kind,
    depth: usize,
) -> Result<()> {
    let indent = "    ".repeat(depth + 1);
    let add = |item: &str| match key {
        Some(k) => format!("cJSON_AddItemToObject({}, \"{}\", {})", parent, k, item),
        None => format!("cJSON_AddItemToArray({}, {})", parent, item),
    };
    let item = match kind {
        Kind::Number => format!("cJSON_CreateNumber({})", expr),
        Kind::U64 => format!("rsb_u64_to_json({})", expr),
        Kind::I64 => format!("rsb_i64_to_json({})", expr),
        Kind::Chars(n) => format!("rsb_chars_to_json({}, {})", expr, n),
        Kind::Struct(s) => format!("marshal_struct_{}__to_json(&{})", s, expr),
        Kind::Array(n, elem) => {
            let (a, i) = (format!("a{}", depth), format!("i{}", depth));
            writeln!(out, "{}{{", indent)?;
            writeln!(out, "{}    cJSON *{} = cJSON_CreateArray();", indent, a)?;
            writeln!(
                out,
                "{}    if (!{})\n{}        goto fail;",
                indent,
                add(&a),
                indent
            )?;
            writeln!(
                out,
                "{}    for (int {i} = 0; {i} < {}; {i}++) {{",
                indent,
                n,
                i = i
            )?;
            let elem_expr = format!("{}[{}]", expr, i);
            marshal_value(out, &a, None, &elem_expr, elem, depth + 2)?;
            writeln!(out, "{}    }}\n{}}}", indent, indent)?;
            return Ok(());
        }
    };
    writeln!(
        out,
        "{}if (!{})\n{}    goto fail;",
        indent,
        add(&item),
        indent
    )?;
    Ok(())
}

/// Emit code that reads the JSON value `j<depth>` into `expr`.
fn unmarshal_value(out: &mut String, expr: &str, kind: &Kind, depth: usize) -> Result<()> {
    let indent = "    ".repeat(depth + 2);
    let j = format!("j{}", depth);
    match kind {
        Kind::Number => {
            writeln!(out, "{}if (!cJSON_IsNumber({}))", indent, j)?;
            writeln!(out, "{}    return false;", indent)?;
            writeln!(out, "{}{} = {}->valuedouble;", indent, expr, j)?;
        }
        Kind::U64 | Kind::I64 => {
            let (ty, f) = match kind {
                Kind::U64 => ("uint64_t", "rsb_u64_from_json"),
                _ => ("int64_t", "rsb_i64_from_json"),
            };
            writeln!(out, "{}{} v;", indent, ty)?;
            writeln!(out, "{}if (!{}({}, &v))", indent, f, j)?;
            writeln!(out, "{}    return false;", indent)?;
            writeln!(out, "{}{} = v;", indent, expr)?;
        }
        Kind::Chars(n) => {
            writeln!(
                out,
                "{}if (!rsb_chars_from_json({}, {}, {}))",
                indent, j, expr, n
            )?;
            writeln!(out, "{}    return false;", indent)?;
        }
        Kind::Struct(s) => {
            writeln!(
                out,
                "{}if (!unmarshal_struct_{}__from_json(&{}, {}))",
                indent, s, expr, j
            )?;
            writeln!(out, "{}    return false;", indent)?;
        }
        Kind::Array(n, elem) => {
            let i = format!("i{}", depth);
            writeln!(
                out,
                "{}if (!cJSON_IsArray({j}) || cJSON_GetArraySize({j}) != {})",
                indent,
                n,
                j = j
            )?;
            writeln!(out, "{}    return false;", indent)?;
            writeln!(
                out,
                "{}for (int {i} = 0; {i} < {}; {i}++) {{",
                indent,
                n,
                i = i
            )?;
            writeln!(
                out,
                "{}    const cJSON *j{} = cJSON_GetArrayItem({}, {});",
                indent,
                depth + 1,
                j,
                i
            )?;
            unmarshal_value(out, &format!("{}[{}]", expr, i), elem, depth + 1)?;
            writeln!(out, "{}}}", indent)?;
        }
    }
    Ok(())
}
