//! Excel "XML Spreadsheet 2003" (SpreadsheetML, `.xml`) import: worksheets, typed values, merged
//! cells, column widths, and the number formats, bold and fills the file's styles name. Formulas
//! are written in R1C1 there, so the saved result is kept as the value. Writing is not supported.

use std::collections::HashMap;
use std::sync::Arc;

use gridcraft_core::{CellError, CellRef, DateSystem, RangeRef, Value, date::serial_from_ymd};
use gridcraft_model::{Cell, NumFmt, Sheet, Style, StyleId, Workbook};

use crate::read::SheetNames;
use crate::xml::{El, parse};
use crate::{IoError, ReadReport};

const NS: &[u8] = b"urn:schemas-microsoft-com:office:spreadsheet";
const MAX_SHEETS: usize = 256;
const MAX_ROWS: u32 = 1_048_576;
const MAX_COLS: u32 = 16_384;

/// Whether the text looks like a SpreadsheetML workbook (checked on its first kilobytes).
pub fn is_spreadsheetml(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    head.windows(NS.len()).any(|w| w == NS) && head.windows(8).any(|w| w == b"Workbook")
}

fn all_text(el: &El, out: &mut String) {
    out.push_str(&el.text);
    for c in &el.children {
        all_text(c, out);
    }
}

fn named_format(code: &str) -> Option<&'static str> {
    Some(match code {
        "General" | "General Number" => "General",
        "Standard" => "#,##0.00",
        "Fixed" => "0.00",
        "Percent" => "0%",
        "Short Date" => "m/d/yyyy",
        "Long Date" => "dddd, mmmm d, yyyy",
        "Short Time" => "h:mm",
        "Long Time" => "h:mm:ss",
        "Scientific" => "0.00E+00",
        "Yes/No" => "\"Yes\";\"Yes\";\"No\"",
        "True/False" => "\"TRUE\";\"TRUE\";\"FALSE\"",
        _ => return None,
    })
}

/// `(serial, has a time part)` of `2020-01-31T13:30:00.000`; a time alone (year before 1900)
/// is the fraction of a day.
fn date_time(text: &str) -> Option<(f64, bool, bool)> {
    let t = text.trim();
    let (date, time) = match t.split_once('T') {
        Some((d, tm)) => (d, Some(tm)),
        None => (t, None),
    };
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    let mut frac = 0.0;
    if let Some(tm) = time {
        let tm = tm.trim_end_matches('Z');
        let mut it = tm.split(':');
        let h: f64 = it.next()?.parse().ok()?;
        let mi: f64 = it.next().unwrap_or("0").parse().ok()?;
        let s: f64 = it.next().unwrap_or("0").parse().ok()?;
        frac = (h * 3600.0 + mi * 60.0 + s) / 86_400.0;
    }
    if y < 1900 {
        return Some((frac, frac != 0.0, true));
    }
    Some((serial_from_ymd(DateSystem::D1900, y, m, d)? + frac, frac != 0.0, false))
}

struct Fmt {
    num: Option<String>,
    bold: bool,
    fill: Option<String>,
}

fn read_styles(root: &El) -> HashMap<String, Fmt> {
    let mut out = HashMap::new();
    let Some(styles) = root.child("Styles") else { return out };
    for st in styles.children.iter().filter(|c| c.name == "Style") {
        let Some(id) = st.attr("ID") else { continue };
        let num = st
            .child("NumberFormat")
            .and_then(|n| n.attr("Format"))
            .map(|f| named_format(f).map_or_else(|| f.to_string(), str::to_string))
            .filter(|f| f != "General");
        let bold = st.child("Font").and_then(|f| f.attr("Bold")) == Some("1");
        let fill = st.child("Interior").filter(|i| i.attr("Pattern") == Some("Solid")).and_then(|i| i.attr("Color")).map(str::to_string);
        out.insert(id.to_string(), Fmt { num, bold, fill });
    }
    out
}

fn style_for(wb: &mut Workbook, cache: &mut HashMap<(Option<String>, bool, Option<String>), StyleId>, f: &Fmt) -> Option<StyleId> {
    if f.num.is_none() && !f.bold && f.fill.is_none() {
        return None;
    }
    let key = (f.num.clone(), f.bold, f.fill.clone());
    if let Some(id) = cache.get(&key) {
        return Some(*id);
    }
    let mut st = Style::default();
    if let Some(n) = &f.num {
        st.num_fmt = NumFmt::new(n);
    }
    st.font.bold = f.bold;
    if let Some(color) = f.fill.as_deref().and_then(|c| gridcraft_model::Color::from_hex(c.trim_start_matches('#'))) {
        st.fill = gridcraft_model::Fill::solid(color);
    }
    let id = wb.styles.intern(st);
    cache.insert(key, id);
    Some(id)
}

fn index(el: &El, key: &str) -> Option<u32> {
    el.attr(key).and_then(|v| v.trim().parse::<u32>().ok()).filter(|n| *n >= 1)
}

/// Imports a SpreadsheetML workbook.
pub fn read_spreadsheetml(bytes: &[u8]) -> Result<(Workbook, ReadReport), IoError> {
    if !is_spreadsheetml(bytes) {
        return Err(IoError::Format("not an XML Spreadsheet 2003 workbook".into()));
    }
    let root = parse(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes))?;
    if root.name != "Workbook" {
        return Err(IoError::Format("not an XML Spreadsheet 2003 workbook".into()));
    }
    let styles = read_styles(&root);
    let mut wb = Workbook::new();
    wb.sheets.clear();
    let mut names = SheetNames::default();
    let mut report = ReadReport::default();
    report.warn("XML Spreadsheet 2003 import: values, merged cells, column widths, number formats, bold and fills are imported; formulas are kept as their saved results. Save a new .xlsx file; this format is not written.");
    let mut cache = HashMap::new();
    let mut warned_big = false;
    for ws in root.children.iter().filter(|c| c.name == "Worksheet") {
        if wb.sheets.len() >= MAX_SHEETS {
            report.warn("Sheets past the first 256 were left out.");
            break;
        }
        let mut name = names.unique(ws.attr("Name").unwrap_or("").trim_matches('\''), wb.sheets.len());
        if wb.check_sheet_name(&name, None).is_err() {
            name = wb.next_sheet_name();
            names.insert(&name);
        }
        let mut sheet = Sheet::new(name);
        let Some(table) = ws.child("Table") else {
            wb.sheets.push(Arc::new(sheet));
            continue;
        };
        let mut col_at = 0u32;
        for c in table.children.iter().filter(|c| c.name == "Column") {
            if let Some(i) = index(c, "Index") {
                col_at = i - 1;
            }
            let span = c.attr("Span").and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0).min(MAX_COLS);
            if let Some(w) = c.attr("Width").and_then(|w| w.trim().parse::<f32>().ok()).filter(|w| w.is_finite() && *w > 0.0) {
                for k in col_at..=(col_at + span).min(MAX_COLS - 1) {
                    sheet.cols.entry(k).or_default().size = Some(w * 96.0 / 72.0);
                }
            }
            if c.attr("Hidden") == Some("1") {
                for k in col_at..=(col_at + span).min(MAX_COLS - 1) {
                    sheet.cols.entry(k).or_default().hidden = true;
                }
            }
            col_at = col_at.saturating_add(span + 1);
        }
        let mut row_at = 0u32;
        for r in table.children.iter().filter(|c| c.name == "Row") {
            if let Some(i) = index(r, "Index") {
                row_at = i - 1;
            }
            if row_at >= MAX_ROWS {
                if !warned_big {
                    warned_big = true;
                    report.warn("Rows past the sheet's last row were left out.");
                }
                break;
            }
            let mut at = 0u32;
            for c in r.children.iter().filter(|c| c.name == "Cell") {
                if let Some(i) = index(c, "Index") {
                    at = i - 1;
                }
                if at >= MAX_COLS {
                    break;
                }
                let mut fmt = c.attr("StyleID").and_then(|s| styles.get(s));
                let across = c.attr("MergeAcross").and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
                let down = c.attr("MergeDown").and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
                let mut date_fmt: Option<&str> = None;
                let mut value = Value::Empty;
                if let Some(d) = c.child("Data") {
                    let mut text = String::new();
                    all_text(d, &mut text);
                    value = match d.attr("Type").unwrap_or("String") {
                        "Number" => {
                            text.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map_or(Value::Text(text.as_str().into()), Value::Number)
                        }
                        "Boolean" => Value::Bool(matches!(text.trim(), "1" | "true" | "TRUE")),
                        "Error" => CellError::parse(text.trim()).map_or_else(|| Value::Text(text.as_str().into()), Value::Error),
                        "DateTime" => match date_time(&text) {
                            Some((n, has_time, time_only)) => {
                                date_fmt = Some(if time_only {
                                    "h:mm:ss"
                                } else if has_time {
                                    "yyyy-mm-dd hh:mm:ss"
                                } else {
                                    "yyyy-mm-dd"
                                });
                                Value::Number(n)
                            }
                            None => Value::Text(text.as_str().into()),
                        },
                        _ => Value::Text(text.as_str().into()),
                    };
                }
                let mut cell = Cell::value(value);
                let own = fmt.take();
                if let Some(f) = own {
                    cell.style = style_for(&mut wb, &mut cache, f).unwrap_or_default();
                }
                if let Some(code) = date_fmt
                    && own.is_none_or(|f| f.num.is_none())
                {
                    let f = Fmt { num: Some(code.into()), bold: own.is_some_and(|f| f.bold), fill: own.and_then(|f| f.fill.clone()) };
                    cell.style = style_for(&mut wb, &mut cache, &f).unwrap_or_default();
                }
                let keep = !matches!(cell.value, Value::Empty) || cell.style != StyleId::default();
                if keep {
                    sheet.set_cell(CellRef::new(row_at, at), cell);
                }
                if across > 0 || down > 0 {
                    let end = CellRef::new((row_at + down).min(MAX_ROWS - 1), (at + across).min(MAX_COLS - 1));
                    sheet.merges.push(RangeRef { start: CellRef::new(row_at, at), end });
                }
                at = at.saturating_add(across + 1);
            }
            row_at += 1;
        }
        wb.sheets.push(Arc::new(sheet));
    }
    if wb.sheets.is_empty() {
        return Err(IoError::Format("the workbook contains no worksheets".into()));
    }
    Ok((wb, report))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<Workbook xmlns="urn:schemas-microsoft-com:office:spreadsheet" xmlns:ss="urn:schemas-microsoft-com:office:spreadsheet">
<Styles><Style ss:ID="b"><Font ss:Bold="1"/></Style><Style ss:ID="p"><NumberFormat ss:Format="Percent"/></Style></Styles>
<Worksheet ss:Name="Sales"><Table>
<Column ss:Width="90"/>
<Row><Cell ss:StyleID="b"><Data ss:Type="String">Item</Data></Cell><Cell ss:MergeAcross="1"><Data ss:Type="String">Totals</Data></Cell></Row>
<Row ss:Index="3"><Cell><Data ss:Type="String">Pen &amp; ink</Data></Cell><Cell ss:Index="3" ss:StyleID="p"><Data ss:Type="Number">0.25</Data></Cell><Cell><Data ss:Type="DateTime">2020-02-29T00:00:00.000</Data></Cell></Row>
</Table></Worksheet><Worksheet ss:Name="Sales"><Table/></Worksheet></Workbook>"#;

    fn value(wb: &Workbook, sheet: usize, row: u32, col: u32) -> Value {
        wb.sheets[sheet].value(CellRef::new(row, col))
    }

    #[test]
    fn reads_values_merges_formats_and_keeps_sheet_names_unique() {
        let (wb, _) = read_spreadsheetml(SAMPLE.as_bytes()).unwrap();
        assert_eq!(wb.sheets.len(), 2);
        assert_ne!(wb.sheets[0].name, wb.sheets[1].name);
        assert_eq!(value(&wb, 0, 0, 0), Value::Text("Item".into()));
        assert_eq!(value(&wb, 0, 2, 0), Value::Text("Pen & ink".into()));
        assert_eq!(value(&wb, 0, 2, 2), Value::Number(0.25), "ss:Index skips to column C");
        assert!(matches!(value(&wb, 0, 2, 3), Value::Number(n) if n > 43000.0), "a date is a serial");
        assert_eq!(wb.sheets[0].merges.len(), 1);
        assert!(wb.sheets[0].cols.get(&0).and_then(|c| c.size).is_some_and(|s| s > 90.0), "a width in points is wider in pixels");
    }

    #[test]
    fn other_xml_and_damaged_xml_are_refused_without_panicking() {
        assert!(read_spreadsheetml(b"<a><b/></a>").is_err());
        // A cut-off file reads what is there, or is refused; it never panics.
        for cut in [10, SAMPLE.len() / 3, SAMPLE.len() / 2, SAMPLE.len() - 9] {
            let _ = read_spreadsheetml(&SAMPLE.as_bytes()[..cut]);
        }
        assert!(read_spreadsheetml(b"").is_err());
    }
}
