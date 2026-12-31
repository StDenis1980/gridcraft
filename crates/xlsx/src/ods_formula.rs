//! ODF formulas (`of:=SUM([.A1:.B2];[$Sheet2.C3])`) as spreadsheet formulas (`SUM(A1:B2,Sheet2!C3)`).
//!
//! Only the syntax is translated: references in brackets, the argument and array separators.
//! A formula this cannot read with confidence (a reference to another file, the union or
//! intersection operators, an unclosed string or bracket) gives `None`, and the caller keeps the
//! cell's saved result instead.

/// The formula text, without a leading `=`, or `None` when it is not translated.
pub(crate) fn to_formula(odf: &str) -> Option<String> {
    let t = odf.trim();
    let body = if let Some(b) = t.strip_prefix("of:=").or_else(|| t.strip_prefix("oooc:=")) {
        b
    } else if let Some(b) = t.strip_prefix("msoxl:=") {
        // Excel's own syntax, as Excel writes it.
        return Some(b.to_string());
    } else if let Some((ns, _)) = t.split_once(":=") {
        // Another formula language (`PY:=` and the like).
        let _ = ns;
        return None;
    } else {
        t.strip_prefix('=')?
    };
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    let mut brace = 0u32;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push('"');
                loop {
                    let n = chars.next()?;
                    out.push(n);
                    if n == '"' {
                        if chars.peek() == Some(&'"') {
                            out.push(chars.next()?);
                        } else {
                            break;
                        }
                    }
                }
            }
            '[' => {
                let mut inner = String::new();
                let mut quoted = false;
                loop {
                    let n = chars.next()?;
                    if n == '\'' {
                        quoted = !quoted;
                    }
                    if n == ']' && !quoted {
                        break;
                    }
                    inner.push(n);
                }
                out.push_str(&reference(&inner)?);
            }
            '{' => {
                brace += 1;
                out.push('{');
            }
            '}' => {
                brace = brace.checked_sub(1)?;
                out.push('}');
            }
            // Inside an inline array `;` separates columns and `|` rows.
            ';' if brace > 0 => out.push(','),
            '|' if brace > 0 => out.push(';'),
            ';' => out.push(','),
            // An error literal (`#DIV/0!`, `#N/A`, `#REF!`) is copied whole.
            '#' => {
                out.push('#');
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_alphanumeric() || n == '/' || n == '?' {
                        out.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if chars.peek() == Some(&'!') {
                    out.push('!');
                    chars.next();
                }
            }
            // The union and intersection operators have no counterpart here.
            '~' | '!' => return None,
            _ => out.push(c),
        }
    }
    if brace != 0 {
        return None;
    }
    Some(strip_vendor_prefixes(&out))
}

/// `COM.MICROSOFT.TEXTJOIN(` is how newer functions are named in ODF; the spreadsheet name is the rest.
fn strip_vendor_prefixes(s: &str) -> String {
    s.replace("COM.MICROSOFT.", "")
}

/// A reference inside `[ ]`: `.A1`, `$Sheet.A1:.B2`, `'My sheet'.$A$1`, `.A:.A`, `.1:.3`.
fn reference(inner: &str) -> Option<String> {
    if inner.starts_with('\'') && inner.contains("'#") || inner.contains("file:") {
        return None;
    }
    let (first, second) = match split_range(inner) {
        Some((a, b)) => (a, Some(b)),
        None => (inner, None),
    };
    let (sheet_a, cell_a) = part(first)?;
    let Some(second) = second else {
        return Some(join(sheet_a.as_deref(), &cell_a));
    };
    let (sheet_b, cell_b) = part(second)?;
    if sheet_b.is_some() && sheet_b != sheet_a {
        // A 3-D span: not translated.
        return None;
    }
    Some(join(sheet_a.as_deref(), &format!("{cell_a}:{cell_b}")))
}

/// Splits at the `:` that separates two reference parts, outside a quoted sheet name.
fn split_range(s: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    for (i, c) in s.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ':' if !quoted => return Some((s.get(..i)?, s.get(i + 1..)?)),
            _ => {}
        }
    }
    None
}

/// One end of a reference: an optional sheet (`$Sheet.`, `'a b'.`, `$'a b'.`) and the cell text after the dot.
fn part(p: &str) -> Option<(Option<String>, String)> {
    let p = p.trim();
    if let Some(cell) = p.strip_prefix('.') {
        return cell_text(cell).map(|c| (None, c));
    }
    let rest = p.strip_prefix('$').unwrap_or(p);
    let (name, cell) = if let Some(r) = rest.strip_prefix('\'') {
        let mut name = String::new();
        let mut chars = r.char_indices();
        let end = loop {
            let (i, c) = chars.next()?;
            if c == '\'' {
                if r.get(i + 1..)?.starts_with('\'') {
                    name.push('\'');
                    chars.next();
                } else {
                    break i + 1;
                }
            } else {
                name.push(c);
            }
        };
        (name, r.get(end..)?.strip_prefix('.')?)
    } else {
        let (n, c) = rest.split_once('.')?;
        (n.to_string(), c)
    };
    cell_text(cell).map(|c| (Some(name), c))
}

fn cell_text(c: &str) -> Option<String> {
    let ok = !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '$' || ch == '!' || ch == '#');
    ok.then(|| c.to_string())
}

fn join(sheet: Option<&str>, cell: &str) -> String {
    match sheet {
        None => cell.to_string(),
        Some(s) if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit()) => format!("{s}!{cell}"),
        Some(s) => format!("'{}'!{cell}", s.replace('\'', "''")),
    }
}

#[cfg(test)]
mod tests {
    use super::to_formula;

    #[test]
    fn references_separators_and_arrays_are_translated() {
        assert_eq!(to_formula("of:=SUM([.B1:.D1];5)").as_deref(), Some("SUM(B1:D1,5)"));
        assert_eq!(to_formula("of:=[$Sheet2.A1]+[$'My Sheet'.$B$2:.C3]").as_deref(), Some("Sheet2!A1+'My Sheet'!$B$2:C3"));
        assert_eq!(to_formula("of:=SUM({1;2|3;4})").as_deref(), Some("SUM({1,2;3,4})"));
        assert_eq!(to_formula("of:=IF([.A1]<>\"a;b\";\"x\";\"y\")").as_deref(), Some("IF(A1<>\"a;b\",\"x\",\"y\")"));
        assert_eq!(to_formula("of:=COM.MICROSOFT.TEXTJOIN(\",\";1;[.A1:.A3])").as_deref(), Some("TEXTJOIN(\",\",1,A1:A3)"));
        assert_eq!(to_formula("msoxl:=SUM(A1:B2)").as_deref(), Some("SUM(A1:B2)"));
        assert_eq!(to_formula("of:=SUM([.A:.A])").as_deref(), Some("SUM(A:A)"));
        assert_eq!(to_formula("of:=IFERROR(1/0;#DIV/0!)").as_deref(), Some("IFERROR(1/0,#DIV/0!)"));
    }

    #[test]
    fn what_cannot_be_read_with_confidence_is_not_translated() {
        assert_eq!(to_formula("of:=['file:///x.ods'#$Sheet1.A1]"), None);
        assert_eq!(to_formula("of:=[.A1]~[.B1]"), None);
        assert_eq!(to_formula("of:=[.A1:.B2]![.B1:.C3]"), None);
        assert_eq!(to_formula("of:=SUM([.A1"), None);
        assert_eq!(to_formula("of:=\"open"), None);
        assert_eq!(to_formula("PY:=1"), None);
    }
}
