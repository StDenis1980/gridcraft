//! OpenDocument Spreadsheet import backed by `craft-ods`: values, formulas (their syntax translated
//! by `ods_formula`, with the saved result as the value) and merged cells.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::sync::Arc;

use gridcraft_core::{CellError, CellRef, RangeRef, Value};
use gridcraft_model::{Cell, Comment, DefinedName, Formula, Hyperlink, LineInfo, NumFmt, Sheet, StyleId, Workbook};

use crate::package::MAX_ENTRIES;
use crate::read::SheetNames;
use crate::{IoError, ReadReport};

const MIME: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";
const MAX_SHEETS: usize = 1024;

/// Reads only the small, exact mimetype entry, including when the ZIP uses compression.
/// Looking at a filename or at arbitrary bytes inside the archive is not sufficient.
pub(crate) fn has_mimetype(bytes: &[u8]) -> bool {
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else { return false };
    if zip.len() > MAX_ENTRIES {
        return false;
    }
    let Ok(mut file) = zip.by_name("mimetype") else { return false };
    if file.size() != MIME.len() as u64 {
        return false;
    }
    let mut value = Vec::new();
    (&mut file).take(MIME.len() as u64 + 1).read_to_end(&mut value).is_ok() && value == MIME
}

/// Imports ODS sheets, typed values, formulas and merges. A formula keeps its saved result until
/// the workbook is calculated; one that cannot be translated is kept as that result.
/// Always inspect the returned warnings. Saving to ODS is not supported.
pub fn read_ods(bytes: &[u8]) -> Result<(Workbook, ReadReport), IoError> {
    // The exact mimetype, as `sniff` requires: craft-ods alone accepts some near misses.
    if !has_mimetype(bytes) {
        return Err(IoError::Format("missing or invalid ODS mimetype".into()));
    }
    let book = craft_ods::read(bytes, &craft_ods::Options::default()).map_err(map_error)?;
    if book.sheets.is_empty() {
        return Err(IoError::Format("ODS contains no worksheets".into()));
    }
    if book.sheets.len() > MAX_SHEETS {
        return Err(IoError::TooLarge("ODS contains more than 1024 sheets".into()));
    }

    // `Workbook::new` starts with an empty Sheet1; the ODS tables are the only sheets.
    let mut wb = Workbook::new();
    wb.sheets.clear();
    let mut names = SheetNames::default();
    let mut report = ReadReport::default();
    report.warn("ODS import: values, formulas and merged cells are imported, and so are number formats, fonts, fills, borders, alignment, row and column sizes, comments, hyperlinks and named ranges; conditional formats, data validation, charts, images and other features are not. Save a new .xlsx file; ODS saving is not supported.");

    let ods_styles = crate::ods_style::OdsStyles::load(bytes);
    let mut style_cache: HashMap<(Option<String>, Option<&'static str>), StyleId> = HashMap::new();
    let mut warned_rename = false;
    let mut warned_unavailable = false;
    let mut formulas_kept_as_values = 0u32;

    for (table, src_sheet) in book.sheets.into_iter().enumerate() {
        let mut name = names.unique(src_sheet.name.trim_matches('\''), wb.sheets.len());
        if wb.check_sheet_name(&name, None).is_err() {
            name = wb.next_sheet_name();
            names.insert(&name);
        }
        let mut sheet = Sheet::new(name);
        if !warned_rename && sheet.name != src_sheet.name {
            warned_rename = true;
            report.warn("Some ODS sheet names were shortened or renamed to valid, unique XLSX sheet names.");
        }

        let mut used_cols = 0u32;
        for (coord, src_cell) in src_sheet.cells {
            used_cols = used_cols.max(coord.col + 1);
            let target_coord = CellRef::new(coord.row, coord.col);
            // A formula that translates and parses is kept as a formula, with the saved result as its value.
            let formula = src_cell
                .formula
                .as_deref()
                .and_then(crate::ods_formula::to_formula)
                .map(|text| Arc::new(Formula::new(&text)))
                .filter(|f| f.expr.is_some());
            if src_cell.formula.is_some() && formula.is_none() {
                formulas_kept_as_values += 1;
            }
            let type_format = match src_cell.value_type {
                Some(craft_ods::ValueType::Date) => {
                    let with_time = src_cell.raw.as_deref().and_then(craft_ods::date_serial).is_some_and(|(_, time)| time);
                    Some(if with_time { "yyyy-mm-dd hh:mm:ss.000" } else { "yyyy-mm-dd" })
                }
                Some(craft_ods::ValueType::Time) => Some("[h]:mm:ss.000"),
                Some(craft_ods::ValueType::Percentage) => Some("0.00%"),
                Some(craft_ods::ValueType::Currency) => Some("#,##0.00"),
                _ => None,
            };
            // The cell style's formatting; a number format it lacks comes from the value's type.
            let style_name = src_cell.style.as_deref().or_else(|| ods_styles.as_ref().and_then(|st| st.column_style(table, coord.col)));
            let style_id = {
                let key = (style_name.map(str::to_string), type_format);
                *style_cache.entry(key).or_insert_with(|| {
                    wb.styles.derive(StyleId::DEFAULT, |s| {
                        let mut has_fmt = false;
                        if let (Some(st), Some(name)) = (&ods_styles, style_name) {
                            has_fmt = st.format_code(name).is_some();
                            st.apply(name, s);
                        }
                        if let (false, Some(code)) = (has_fmt, type_format) {
                            s.num_fmt = NumFmt::new(code);
                        }
                    })
                })
            };
            // A typed value that cannot be read (an unparsable number or date, an error cache,
            // a formula without a result) keeps what the cell showed, else its raw value.
            let Some(value) = src_cell.value().map(map_value) else {
                if let Some(f) = formula {
                    // No saved result: the formula is calculated when the workbook is.
                    sheet.set_cell(target_coord, Cell { value: Value::Empty, formula: Some(f), style: style_id, py: None });
                    continue;
                }
                if !warned_unavailable {
                    warned_unavailable = true;
                    report.warn("Some ODS values or formula caches were unsupported or missing; their displayed text (or raw value) was kept as text. A formula without either is marked [Unavailable ODS formula result].");
                }
                let text = if !src_cell.text.is_empty() {
                    src_cell.text.as_str()
                } else if let Some(raw) = src_cell.raw.as_deref() {
                    raw
                } else if src_cell.formula.is_some() {
                    "[Unavailable ODS formula result]"
                } else {
                    "[Unsupported ODS value]"
                };
                sheet.set_cell(target_coord, Cell::styled(Value::Text(Arc::from(text)), style_id));
                continue;
            };

            sheet.set_cell(target_coord, Cell { value, formula, style: style_id, py: None });
        }

        if let Some(st) = &ods_styles {
            // Column widths, in pixels at 96 dpi, for the columns the data reaches.
            let reach = used_cols.max(src_sheet.merges.iter().map(|m| m.last.col + 1).max().unwrap_or(0));
            for span in st.columns(table) {
                for col in span.first..(span.first + span.count).min(reach) {
                    let size = span.width_pt.filter(|w| *w > 0.0 && *w < 5000.0).map(|w| (w * 96.0 / 72.0) as f32);
                    if size.is_some() || span.hidden {
                        sheet.cols.insert(col, LineInfo { size, custom: size.is_some(), hidden: span.hidden, ..LineInfo::default() });
                    }
                }
            }
        }
        if let Some(x) = ods_styles.as_ref().and_then(|st| st.extra.tables.get(table)) {
            apply_extra(&mut sheet, x);
        }
        for m in src_sheet.merges {
            let range = RangeRef::new(CellRef::new(m.first.row, m.first.col), CellRef::new(m.last.row, m.last.col));
            sheet.merges.push(range);
        }
        wb.sheets.push(Arc::new(sheet));
    }

    if let Some(st) = &ods_styles {
        for n in &st.extra.names {
            let scope = n.table.filter(|t| *t < wb.sheets.len());
            if n.table.is_some() && scope.is_none() {
                continue;
            }
            wb.names_mut().extend([DefinedName { name: n.name.clone(), scope, formula: n.formula.clone(), comment: String::new(), hidden: false }]);
        }
    }
    if formulas_kept_as_values > 0 {
        report.warn(format!("{formulas_kept_as_values} ODS formula(s) could not be translated and were kept as their saved results."));
    }
    Ok((wb, report))
}

/// Row heights, hidden rows, comments and hyperlinks of one table.
fn apply_extra(sheet: &mut Sheet, x: &crate::ods_extra::TableExtra) {
    let reach = sheet.used_range().map_or(0, |r| r.end.row + 1);
    for span in &x.rows {
        for r in span.first..(span.first + span.count).min(reach) {
            let size = span.height_pt.filter(|h| *h > 0.0 && *h < 2000.0).map(|h| (h * 96.0 / 72.0) as f32);
            sheet.rows.insert(r, LineInfo { size, custom: size.is_some(), hidden: span.hidden, ..LineInfo::default() });
        }
    }
    for n in &x.notes {
        sheet.comments.insert(
            CellRef::new(n.row, n.col),
            Comment {
                author: n.author.clone(),
                text: n.text.clone(),
                replies: Vec::new(),
                threaded: false,
                resolved: false,
                visible: false,
                dates: Vec::new(),
                note_box: None,
                preserved_note_text: None,
                uid: Default::default(),
                other_threads: Vec::new(),
            },
        );
    }
    for l in &x.links {
        let (target, external) = match l.href.strip_prefix('#') {
            Some(place) => (place.rsplit_once('.').map_or_else(|| place.to_string(), |(s, c)| format!("{}!{c}", s.trim_start_matches('$'))), false),
            None => (l.href.clone(), true),
        };
        sheet.hyperlinks.insert(CellRef::new(l.row, l.col), Hyperlink { target, tooltip: None, external, auto_pasted: false });
    }
}

fn map_error(e: craft_ods::Error) -> IoError {
    match e {
        craft_ods::Error::Encrypted => IoError::Format("encrypted ODS files are not supported".into()),
        craft_ods::Error::Xml(msg) => IoError::Xml(format!("ODS: {msg}")),
        craft_ods::Error::TooLarge(msg) => IoError::TooLarge(msg),
        craft_ods::Error::Invalid(msg) => IoError::Format(msg),
        other => IoError::Format(other.to_string()),
    }
}

fn map_value(v: craft_ods::Value) -> Value {
    match v {
        craft_ods::Value::Empty => Value::Empty,
        craft_ods::Value::Number(n) => Value::Number(n),
        craft_ods::Value::Text(s) => Value::Text(s),
        craft_ods::Value::Bool(b) => Value::Bool(b),
        craft_ods::Value::Error(e) => Value::Error(map_cell_error(e)),
    }
}

fn map_cell_error(e: craft_ods::CellError) -> CellError {
    match e {
        craft_ods::CellError::Null => CellError::Null,
        craft_ods::CellError::Div0 => CellError::Div0,
        craft_ods::CellError::Value => CellError::Value,
        craft_ods::CellError::Ref => CellError::Ref,
        craft_ods::CellError::Name => CellError::Name,
        craft_ods::CellError::Num => CellError::Num,
        craft_ods::CellError::NA => CellError::NA,
        craft_ods::CellError::GettingData => CellError::GettingData,
        craft_ods::CellError::Spill => CellError::Spill,
        craft_ods::CellError::Calc => CellError::Calc,
        craft_ods::CellError::Blocked => CellError::Blocked,
        _ => CellError::Value,
    }
}
