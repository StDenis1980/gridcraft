//! Legacy Excel 97-2003 `.xls` (BIFF8) import. `craft-xls` reads the file (the compound file,
//! the Workbook stream, cells, formulas as text, formats, layout and names); this module maps
//! its workbook onto GridCraft's model: formulas parsed, Excel's implicit `@` for legacy
//! formulas, widths and heights in pixels, formats interned as styles, sheet-name rules, the
//! sheet the workbook opens on, print areas and titles, and the warnings worded for GridCraft.
//!
//! Every formula in the file is a legacy (pre-dynamic-array) one, so it is read with Excel's
//! implicit `@` (see `array_formula.rs`), like an `.xlsx` formula saved without `cm`.

use std::sync::Arc;

use craft_xls as x;
use gridcraft_core::{CellError, CellRef, DateSystem, RangeRef, Value};
use gridcraft_model::style::Protection;
use gridcraft_model::{
    Alignment, Anchor, AnchorMode, AutoFilter, BorderLine, BorderStyle, Borders, CalcMode, CalcSettings, Cell, CfOperator, CfRule, Chart, ChartKind,
    Color, Comment, CondFormat, DefinedName, ErrorStyle, Fill, Font, Formula, HAlign, Hyperlink, Image, LegendPos, LineInfo, NoteBox, NoteCorner,
    NumFmt, PatternType, Series, Shape, ShapeFormat, ShapeKind, Sheet, Style, StyleId, StyleTable, Underline, VAlign, Validation, ValidationKind,
    VertAlign, Visibility, Workbook,
};

use crate::tables::{col_width_to_px, pt_to_px};
use crate::{FunctionInfo, IoError, ReadReport};

pub(crate) fn invalid(msg: impl Into<String>) -> IoError {
    IoError::Format(format!("XLS: {}", msg.into()))
}

/// EMF and WMF pictures are kept and drawn, but their text is not drawn yet.
const METAFILE_NOTICE: &str = "Some EMF or WMF pictures in .xls files were kept; their text is drawn in the nearest installed font without complex-script shaping, and pattern fills as a flat colour.";

/// The message for an encrypted workbook (a FilePass record).
const ENCRYPTED: &str =
    "this .xls workbook is password-protected (encrypted). GridCraft can't open encrypted .xls files; remove the password in Excel and try again.";

/// Whether the bytes are a compound file holding an Excel workbook stream (BIFF8 `Workbook`
/// or BIFF5 `Book`).
pub(crate) fn is_xls(bytes: &[u8]) -> bool {
    x::is_xls(bytes)
}

/// Reads an Excel 97-2003 workbook, with the default [`FunctionInfo`]. Inspect the report's
/// warnings for what was skipped.
pub fn read_xls(bytes: &[u8]) -> Result<(Workbook, ReadReport), IoError> {
    read_xls_budgeted(bytes, x::Limits::default(), FunctionInfo::default())
}

/// [`read_xls`] with the function library's facts, which decide where the legacy formulas get
/// Excel's implicit `@`.
pub fn read_xls_with(bytes: &[u8], functions: FunctionInfo) -> Result<(Workbook, ReadReport), IoError> {
    read_xls_budgeted(bytes, x::Limits::default(), functions)
}

/// Why an .xls workbook could not be opened with the password given (or none).
#[derive(Debug)]
pub enum XlsOpenError {
    /// The workbook is password-protected and no password was given.
    PasswordRequired,
    /// The password is wrong, or the workbook uses a scheme that is not read.
    Decrypt(crate::DecryptError),
    /// Anything else.
    Io(IoError),
}

/// [`read_xls_with`] for a workbook that may be password-protected. A workbook without a password
/// reads whatever `password` is. The flag says whether the password was needed. The password is
/// used for this read only; nothing keeps it.
pub fn read_xls_with_password(bytes: &[u8], functions: FunctionInfo, password: Option<&str>) -> Result<(Workbook, ReadReport, bool), XlsOpenError> {
    let limits = x::Limits::default();
    let (read, encrypted) = match x::read_with(bytes, limits) {
        Ok(r) => (r, false),
        Err(x::Error::Encrypted) => {
            let Some(password) = password else { return Err(XlsOpenError::PasswordRequired) };
            match x::read_with_password(bytes, x::Limits::default(), password) {
                Ok(r) => (r, true),
                Err(x::Error::WrongPassword) => return Err(XlsOpenError::Decrypt(crate::DecryptError::WrongPassword)),
                Err(x::Error::UnsupportedEncryption(scheme)) => return Err(XlsOpenError::Decrypt(crate::DecryptError::Unsupported(scheme))),
                Err(e) => return Err(XlsOpenError::Io(error(e))),
            }
        }
        Err(x::Error::UnsupportedEncryption(scheme)) => return Err(XlsOpenError::Decrypt(crate::DecryptError::Unsupported(scheme))),
        Err(e) => return Err(XlsOpenError::Io(error(e))),
    };
    let (wb, report) = map_book(read.workbook, &read.warnings, functions).map_err(XlsOpenError::Io)?;
    Ok((wb, report, encrypted))
}

fn error(e: x::Error) -> IoError {
    match e {
        x::Error::Encrypted => invalid(ENCRYPTED),
        x::Error::Biff5 => invalid("Excel 5.0/95 workbooks (BIFF5) are not supported; save the file as .xlsx in Excel and try again."),
        x::Error::TooLarge(why) => IoError::TooLarge(format!("XLS: {why}")),
        x::Error::Invalid(why) => invalid(why),
        e => invalid(e.to_string()),
    }
}

/// GridCraft's wording of what the read skipped.
fn warning(w: &x::Warning) -> String {
    use x::Warning as W;
    match w {
        W::ShortFormatting => "Some cell formatting records were shorter than expected; the formatting present was kept.".into(),
        W::ShortNumberFormat => "Some number formats were shorter than their declared length; the characters present were kept.".into(),
        W::ChartSheet => "Chart sheets in .xls files are not imported yet and were skipped.".into(),
        W::MacroSheet => "Excel 4.0 macro sheets were skipped.".into(),
        W::OtherSheet => "VBA modules and other non-worksheet sheets were skipped.".into(),
        W::DialogSheet => "Dialog sheets and unreadable sheets were skipped.".into(),
        W::MissingSharedString => "Some cells refer to missing shared strings and were left empty.".into(),
        W::DataTable => "What-if data tables are not supported; their values were kept.".into(),
        W::DamagedObjects => "Some comments or drawing objects in .xls files could not be read and were skipped.".into(),
        W::Charts => "Some charts in .xls files could not be read and were skipped.".into(),
        W::PicturesSkipped => "Some pictures in .xls files were skipped.".into(),
        W::ConditionalFormattingSkipped | W::ConditionalFormatting12 => "Some conditional formatting in .xls files was not imported.".into(),
        W::DataValidationSkipped => "Some data validation rules in .xls files could not be read and were skipped.".into(),
        W::DataValidationIgnored => "Some data validation records in .xls files were ignored, as Excel ignores them: they have no DVal record before them, or come after the number of rules it gives.".into(),
        W::Hyperlinks => "Some hyperlinks in .xls files could not be read and were skipped.".into(),
        W::PivotTables => "PivotTables in .xls files are not imported yet; their values were kept.".into(),
        W::CellsOutsideGrid(n) => format!("{n} cells outside the grid were skipped."),
        W::FormulaKept(why) => format!("Some formulas use {why}; their saved results were kept as values."),
        W::NameSkipped(why) => format!("Some defined names use {why} and were skipped."),
        W::MacroNames => "Macro names were skipped.".into(),
        w => format!("{w}."),
    }
}

/// [`read_xls_with`] with explicit limits.
pub(crate) fn read_xls_budgeted(bytes: &[u8], limits: x::Limits, functions: FunctionInfo) -> Result<(Workbook, ReadReport), IoError> {
    let read = x::read_with(bytes, limits).map_err(error)?;
    map_book(read.workbook, &read.warnings, functions)
}

/// The model workbook for what `craft-xls` read.
pub(crate) fn map_book(book: x::Workbook, warnings: &[x::Warning], functions: FunctionInfo) -> Result<(Workbook, ReadReport), IoError> {
    let mut report = ReadReport::default();
    for w in warnings {
        report.warn(warning(w));
    }

    let mut wb = Workbook::new();
    wb.sheets.clear();
    wb.date_system = if book.date_1904 { DateSystem::D1904 } else { DateSystem::D1900 };
    // One model style per XF, in file order, as the cells refer to them.
    if let Some(font) = &book.normal_font {
        wb.styles = StyleTable::with_default(Style { font: font_of(font), ..Style::default() });
    }
    let styles: Vec<StyleId> = book.formats.iter().map(|f| wb.styles.intern(style_of(f))).collect();
    wb.cell_styles = book.cell_styles.iter().map(|(name, f)| (name.clone(), style_of(f))).collect();

    let mut names: Vec<&str> = Vec::new();
    for s in &book.sheets {
        wb.check_sheet_name(&s.name, None).map_err(invalid)?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&s.name)) {
            return Err(invalid("That name is already taken. Try a different one."));
        }
        names.push(&s.name);
    }
    let mut unparsed = false;
    let mut next_object_id = 1u32;
    for s in &book.sheets {
        // Report rules craft-xls kept that the adapter cannot represent. craft-xls already warns
        // about records it could not decode.
        for (dropped, skipped) in [
            (s.conditional_formats.iter().any(|c| conditional_of(c).is_none()), x::Warning::ConditionalFormattingSkipped),
            (s.validations.iter().any(|v| validation_of(v).is_none()), x::Warning::DataValidationSkipped),
        ] {
            if dropped {
                report.warn(warning(&skipped));
            }
        }
        if s.pictures.iter().any(|p| matches!(p.mime, "image/x-emf" | "image/x-wmf")) {
            report.warn(METAFILE_NOTICE);
        }
        let mut sheet = sheet_of(s, &styles, &mut unparsed);
        place_hyperlinks(&mut sheet, s, &mut report);
        place_objects(&mut sheet, s, &mut next_object_id);
        place_shapes(&mut sheet, s, &mut next_object_id);
        place_charts(&mut sheet, s, &mut next_object_id);
        wb.sheets.push(Arc::new(sheet));
    }
    if unparsed {
        report.warn("Some formulas use syntax GridCraft can't parse yet; their saved results were kept as values.");
    }
    wb.calc = calc_of(&book.calc, &mut report);
    wb.calc.precision_as_displayed = book.precision_as_displayed;
    wb.names_mut().extend(book.names.iter().map(|n| DefinedName {
        name: n.name.clone(),
        scope: n.scope,
        formula: n.formula.clone(),
        comment: String::new(),
        hidden: n.hidden,
    }));
    // Every .xls formula is a legacy (pre-dynamic-array) one: read with Excel's implicit `@`, like
    // an .xlsx formula without `cm`. Ctrl+Shift+Enter arrays are read as they are.
    let legacy = wb.sheets.iter().enumerate().map(|(si, s)| (si, legacy_cells(s))).collect();
    crate::array_formula::apply_legacy(&mut wb, legacy, functions);
    // The sheet the file was saved on, as Excel opens it, when it was read and is visible; else the
    // first visible sheet.
    let saved = book.active_sheet.filter(|&i| wb.sheets.get(i).is_some_and(|s| s.visibility == Visibility::Visible));
    wb.set_active_sheet(saved.or_else(|| wb.sheets.iter().position(|s| s.visibility == Visibility::Visible)).unwrap_or(0));
    // The overview comes first.
    report.warnings.insert(
        0,
        "Imported from an Excel 97-2003 (.xls) workbook: values, formulas, cell formatting, merged cells, column widths, row heights, defined names and data validation were read, and so were hyperlinks, comments with their boxes, pictures (PNG, JPEG, BMP, EMF, WMF), simple shapes (rectangles, ellipses, triangles, lines, text boxes), \"cell value is\" and formula conditional formats and the AutoFilter range. Charts (kind, data and title; not their formatting) and the page setup (paper, orientation, scale, margins, header and footer, breaks) were read too. Shape text formatting, curves, groups and other AutoShapes are not imported. Other features are not imported yet. Save as .xlsx; saving .xls is not supported.".into(),
    );
    Ok((wb, report))
}

/// The cells holding a formula that is not a Ctrl+Shift+Enter array.
fn legacy_cells(sheet: &Sheet) -> Vec<CellRef> {
    sheet.cells.iter().filter(|(_, c)| c.formula.as_ref().is_some_and(|f| f.array.is_none())).map(|(at, _)| at).collect()
}

fn cell_ref(c: x::CellRef) -> CellRef {
    CellRef::new(c.row, c.col)
}

fn range(r: x::Range) -> RangeRef {
    RangeRef::new(cell_ref(r.first), cell_ref(r.last))
}

fn value(v: &x::Value) -> Value {
    match v {
        x::Value::Number(n) => Value::number(*n),
        x::Value::Text(s) => Value::Text(s.clone()),
        x::Value::Bool(b) => Value::Bool(*b),
        x::Value::Error(e) => Value::Error(CellError::parse(e.as_str()).unwrap_or(CellError::NA)),
        _ => Value::Empty,
    }
}

fn calc_of(c: &x::Calc, report: &mut ReadReport) -> CalcSettings {
    let mut calc = CalcSettings::default();
    if let Some(mode) = c.mode {
        calc.mode = match mode {
            x::CalcMode::Manual => CalcMode::Manual,
            x::CalcMode::AutomaticExceptTables => CalcMode::AutomaticExceptTables,
            _ => CalcMode::Automatic,
        };
    }
    if let Some(on) = c.iterative {
        calc.iterative = on;
    }
    crate::import_iteration_limits(&mut calc, c.max_iterations.map(u32::from), c.max_change, report);
    calc
}

/// One worksheet. `unparsed` is set when a formula's text is one GridCraft can't parse: the cell
/// keeps its saved result.
fn sheet_of(s: &x::Sheet, styles: &[StyleId], unparsed: &mut bool) -> Sheet {
    let style = |f: Option<u16>| f.and_then(|i| styles.get(usize::from(i)).copied()).unwrap_or(StyleId::DEFAULT);
    let mut sheet = Sheet::new(&s.name);
    sheet.visibility = match s.visibility {
        x::Visibility::Hidden => Visibility::Hidden,
        x::Visibility::VeryHidden => Visibility::VeryHidden,
        _ => Visibility::Visible,
    };
    for (at, c) in &s.cells {
        let formula = c.formula.as_ref().and_then(|f| {
            let mut parsed = Formula::new(&f.text);
            if parsed.expr.is_none() {
                *unparsed = true;
                return None;
            }
            // A one-cell Ctrl+Shift+Enter array keeps its range, as when an .xlsx is read: it
            // evaluates as an array, not with implicit intersection.
            parsed.array = f.array.map(range);
            Some(Arc::new(parsed))
        });
        sheet.cells.set(cell_ref(*at), Cell { value: value(&c.value), formula, style: style(c.format), py: None });
    }
    sheet.merges = s.merges.iter().map(|r| range(*r)).collect();
    sheet.filter_mode = s.filter_mode;
    if let Some(h) = s.default_row_height {
        sheet.default_row_height = pt_to_px(f64::from(h) / 20.0);
    }
    for (&col, c) in &s.columns {
        let px = col_width_to_px(f64::from(c.width) / 256.0);
        let info = LineInfo {
            size: (c.custom_width || px != sheet.default_col_width).then_some(px),
            // fUserSet. craft-xls does not expose fBestFit, so a width AutoFit stored with both
            // flags also counts as set by hand here (#1077).
            custom: c.custom_width,
            hidden: c.hidden,
            outline: c.outline,
            collapsed: c.collapsed,
            style: c.format.map(|f| style(Some(f))).filter(|&id| id != StyleId::DEFAULT),
            xlsx_width: None,
        };
        if info != LineInfo::default() {
            sheet.cols.insert(u32::from(col), info);
        }
    }
    for (&r, row) in &s.rows {
        let px = pt_to_px(f64::from(row.height) / 20.0);
        let info = LineInfo {
            custom: row.custom_height,
            hidden: row.hidden,
            size: (row.custom_height || (px - sheet.default_row_height).abs() > 0.5).then_some(px),
            outline: row.outline,
            collapsed: row.collapsed,
            style: row.format.map(|f| style(Some(f))).filter(|&id| id != StyleId::DEFAULT),
            xlsx_width: None,
        };
        if info != LineInfo::default() {
            sheet.rows.insert(r, info);
        }
    }
    if let Some(v) = s.view {
        sheet.show_formulas = v.show_formulas;
        sheet.show_gridlines = v.show_gridlines;
        sheet.show_headings = v.show_headings;
        sheet.show_zeros = v.show_zeros;
        sheet.right_to_left = v.right_to_left;
    }
    sheet.freeze = s.freeze.map(|f| (f.rows, f.columns));
    sheet.validations = s.validations.iter().filter_map(validation_of).collect();
    sheet.cond_formats = s
        .conditional_formats
        .iter()
        .filter_map(conditional_of)
        .zip(1u32..)
        .map(|(mut c, priority)| {
            c.priority = priority;
            c
        })
        .collect();
    for n in &s.notes {
        let note_box = n.anchor.map(|a| note_box_of(&sheet, n.cell, a));
        sheet.comments.insert(
            cell_ref(n.cell),
            Comment {
                author: n.author.clone(),
                text: n.text.clone(),
                replies: Vec::new(),
                threaded: false,
                resolved: false,
                visible: n.visible,
                dates: Vec::new(),
                note_box,
                preserved_note_text: None,
                uid: Default::default(),
                other_threads: Vec::new(),
            },
        );
    }
    sheet.autofilter = s.autofilter.map(|r| AutoFilter { range: range(r), criteria: Vec::new() });
    if let Some(text) = &s.print_area {
        sheet.print.print_area = crate::read::parse_print_area(text);
    }
    if let Some(text) = &s.print_titles {
        let (rows, cols) = crate::read::parse_print_titles(text);
        sheet.print.title_rows = rows;
        sheet.print.title_cols = cols;
    }
    place_page_setup(&mut sheet, &s.page);
    sheet
}

/// The sheet's page setup. Only what the file states replaces the default, so a sheet with no
/// page records prints as a new one does.
fn place_page_setup(sheet: &mut Sheet, p: &x::PageSetup) {
    let print = &mut sheet.print;
    if let Some(name) = p.paper.and_then(|id| crate::tables::paper_name(u32::from(id))) {
        print.paper = name.to_string();
    }
    if p.landscape {
        print.orientation = gridcraft_model::Orientation::Landscape;
    }
    for (i, m) in [p.left, p.right, p.top, p.bottom, p.header_margin, p.footer_margin].into_iter().enumerate() {
        if let Some(m) = m.filter(|m| (0.0..=10.0).contains(m)) {
            print.margins[i] = m as f32;
        }
    }
    if p.fit_to_page {
        print.fit_to = Some((p.fit.0, p.fit.1));
    } else if let Some(scale) = p.scale.filter(|s| (10..=400).contains(s)) {
        print.scale = scale;
    }
    print.gridlines = p.gridlines;
    print.headings = p.headings;
    print.center_h = p.center_h;
    print.center_v = p.center_v;
    print.draft = p.draft;
    if p.black_and_white {
        print.black_and_white = Some(true);
    }
    if p.over_then_down {
        print.page_order = gridcraft_model::PageOrder::OverThenDown;
    }
    print.first_page_number = p.first_page_number.and_then(|n| u32::try_from(n).ok());
    print.header = p.header.clone();
    print.footer = p.footer.clone();
    print.row_breaks = p.row_breaks.iter().copied().filter(|r| *r < gridcraft_core::MAX_ROWS).collect();
    print.col_breaks = p.col_breaks.iter().copied().filter(|c| *c < gridcraft_core::MAX_COLS).collect();
}

/// Cells with a hyperlink on one sheet at most, as the .xlsx reader allows.
const MAX_LINK_CELLS: usize = 10_000;
/// Characters of one hyperlink target at most, as the .xlsx reader allows.
const MAX_LINK_TARGET: usize = 2_084 * 2;

/// The sheet's hyperlinks, one per cell the link covers. A file or address with a place in it
/// reads as `target#place`; a link with only a place is a link inside the workbook.
fn place_hyperlinks(sheet: &mut Sheet, s: &x::Sheet, report: &mut ReadReport) {
    let mut dropped = false;
    for h in &s.hyperlinks {
        let external = h.target.is_some();
        let target = match (h.target.as_deref(), h.location.as_deref()) {
            (Some(t), Some(l)) => format!("{t}#{l}"),
            (Some(t), None) => t.to_string(),
            (None, Some(l)) => l.trim_start_matches('#').to_string(),
            (None, None) => continue,
        };
        if target.is_empty() || target.len() > MAX_LINK_TARGET {
            dropped = true;
            continue;
        }
        let link = Hyperlink { target, tooltip: None, external, auto_pasted: false };
        for c in range(h.range).iter() {
            if sheet.hyperlinks.len() >= MAX_LINK_CELLS {
                dropped = true;
                break;
            }
            sheet.hyperlinks.insert(c, link.clone());
        }
    }
    if dropped {
        report.warn("Some hyperlinks in .xls files were too long or covered too many cells and were skipped.");
    }
}

/// A comment's box: its corners as columns and rows from the comment's cell and the pixel offset
/// into that column and row ([MS-XLS] 2.5.193 gives 1/1024 of a column and 1/256 of a row).
fn note_box_of(sheet: &Sheet, cell: x::CellRef, a: x::ClientAnchor) -> NoteBox {
    let (cell_col, cell_row) = (i64::from(cell.col), i64::from(cell.row));
    let px = |points: f32, fraction: f64| (f64::from(points) * 96.0 / 72.0 * fraction).round().max(0.0) as u32;
    let corner = |col: u16, dx: u16, row: u16, dy: u16| NoteCorner {
        col: i64::from(col) - cell_col,
        col_px: px(sheet.col_width(u32::from(col)), f64::from(dx) / 1024.0),
        row: i64::from(row) - cell_row,
        row_px: px(sheet.row_height(u32::from(row)), f64::from(dy) / 256.0),
    };
    NoteBox { from: corner(a.col1, a.dx1, a.row1, a.dy1), to: corner(a.col2, a.dx2, a.row2, a.dy2), size_pt: None }
}

/// Simple shapes: rectangles, ellipses, triangles, lines and text boxes. The outline is on unless
/// the file says otherwise (Excel writes it explicitly); flips are not kept.
fn place_shapes(sheet: &mut Sheet, s: &x::Sheet, next_id: &mut u32) {
    for sh in &s.shapes {
        let kind = match sh.kind {
            x::ShapeKind::Rectangle => ShapeKind::Rectangle,
            x::ShapeKind::RoundedRectangle => ShapeKind::RoundedRectangle,
            x::ShapeKind::Ellipse => ShapeKind::Ellipse,
            x::ShapeKind::Triangle => ShapeKind::Triangle,
            x::ShapeKind::Line => ShapeKind::Line,
            x::ShapeKind::Arrow => ShapeKind::Arrow,
            x::ShapeKind::TextBox => ShapeKind::TextBox,
        };
        let format = ShapeFormat {
            no_fill: sh.filled == Some(false),
            no_line: sh.lined == Some(false),
            line_width_pt: sh.line_width_pt.map(f64::from),
            ..ShapeFormat::default()
        };
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        sheet.shapes.push(Shape {
            id,
            kind,
            anchor: anchor_of(sheet, sh.anchor),
            fill: color(sh.fill),
            line: color(sh.line),
            text: sh.text.clone(),
            format,
            rotation: sh.rotation.rem_euclid(360.0),
            math: Default::default(),
        });
    }
}

/// A client anchor as the model's: offsets are a fraction of the cell (1/1024 of the column's
/// width, 1/256 of the row's height) and the size follows from the sheet's own widths and heights.
fn anchor_of(sheet: &Sheet, a: x::ClientAnchor) -> Anchor {
    let (c1, r1, c2, r2) = (u32::from(a.col1), u32::from(a.row1), u32::from(a.col2), u32::from(a.row2));
    let x1 = sheet.col_left(c1) + f64::from(a.dx1) / 1024.0 * f64::from(sheet.col_width(c1));
    let y1 = sheet.row_top(r1) + f64::from(a.dy1) / 256.0 * f64::from(sheet.row_height(r1));
    let x2 = sheet.col_left(c2) + f64::from(a.dx2) / 1024.0 * f64::from(sheet.col_width(c2));
    let y2 = sheet.row_top(r2) + f64::from(a.dy2) / 256.0 * f64::from(sheet.row_height(r2));
    Anchor {
        cell: CellRef::new(r1, c1),
        dx: (x1 - sheet.col_left(c1)) as f32,
        dy: (y1 - sheet.row_top(r1)) as f32,
        width: (x2 - x1).max(0.0) as f32,
        height: (y2 - y1).max(0.0) as f32,
        mode: AnchorMode::MoveAndSize,
    }
}

fn chart_kind(k: x::ChartKind) -> ChartKind {
    match k {
        x::ChartKind::Bar { horizontal: false, stacked: false, .. } => ChartKind::ColumnClustered,
        x::ChartKind::Bar { horizontal: false, percent: false, .. } => ChartKind::ColumnStacked,
        x::ChartKind::Bar { horizontal: false, .. } => ChartKind::ColumnStacked100,
        x::ChartKind::Bar { stacked: false, .. } => ChartKind::BarClustered,
        x::ChartKind::Bar { percent: false, .. } => ChartKind::BarStacked,
        x::ChartKind::Bar { .. } => ChartKind::BarStacked100,
        x::ChartKind::Line { stacked: false, .. } => ChartKind::Line,
        x::ChartKind::Line { percent: false, .. } => ChartKind::LineStacked,
        x::ChartKind::Line { .. } => ChartKind::LineStacked100,
        x::ChartKind::Area { stacked: false, .. } => ChartKind::Area,
        x::ChartKind::Area { percent: false, .. } => ChartKind::AreaStacked,
        x::ChartKind::Area { .. } => ChartKind::AreaStacked100,
        x::ChartKind::Pie => ChartKind::Pie,
        x::ChartKind::Doughnut => ChartKind::Doughnut,
        // Bubble sizes are not read, so a bubble chart is drawn as its points.
        x::ChartKind::Scatter | x::ChartKind::Bubble => ChartKind::Scatter,
        x::ChartKind::Radar => ChartKind::Radar,
    }
}

/// The sheet's charts: the series keep the references the file gave them.
fn place_charts(sheet: &mut Sheet, s: &x::Sheet, next_id: &mut u32) {
    for c in &s.charts {
        let series = c
            .series
            .iter()
            .filter_map(|cs| {
                Some(Series {
                    name: cs.name_ref.clone().or_else(|| cs.name.clone()),
                    categories: cs.categories.clone(),
                    values: cs.values.clone()?,
                    ..Series::default()
                })
            })
            .collect();
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        sheet.charts.push(Chart {
            id,
            kind: chart_kind(c.kind),
            anchor: anchor_of(sheet, c.anchor),
            title: c.title.clone(),
            series,
            legend: if c.legend { LegendPos::Right } else { LegendPos::None },
            data_labels: false,
            data_table: None,
            gridlines: true,
            style: Chart::DEFAULT_STYLE,
            hole_size: 50,
            first_slice_angle: 0,
            x_title: None,
            y_title: None,
            source: None,
            by_rows: false,
            pivot: None,
            axis_number_formats: Default::default(),
            axis_scaling: Default::default(),
            pivot_label_formats: Vec::new(),
            chart_lines: Default::default(),
            label_parts: Default::default(),
        });
    }
}

/// Pictures in PNG, JPEG, BMP, EMF or WMF, as the .xlsx reader accepts them, placed from the sheet's
/// own column widths and row heights (so after the columns and rows are set).
fn place_objects(sheet: &mut Sheet, s: &x::Sheet, next_id: &mut u32) {
    for p in &s.pictures {
        let anchor = anchor_of(sheet, p.anchor);
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        sheet.images.push(Image { id, anchor, data: Arc::clone(&p.data), mime: p.mime.to_string(), alt: String::new() });
    }
}

fn operator_of(o: x::Operator) -> CfOperator {
    match o {
        x::Operator::NotBetween => CfOperator::NotBetween,
        x::Operator::Equal => CfOperator::Equal,
        x::Operator::NotEqual => CfOperator::NotEqual,
        x::Operator::Greater => CfOperator::Greater,
        x::Operator::Less => CfOperator::Less,
        x::Operator::GreaterOrEqual => CfOperator::GreaterOrEqual,
        x::Operator::LessOrEqual => CfOperator::LessOrEqual,
        _ => CfOperator::Between,
    }
}

/// A conditional format: "cell value is" and formula rules, with the parts of the format they
/// set. Rules come in file order, which is Excel's priority order. A differential fill's colour
/// is stored as the background of a solid pattern ([MS-XLS] 2.5.81), so that is read first.
fn conditional_of(c: &x::ConditionalFormat) -> Option<CondFormat> {
    let ranges: Vec<RangeRef> = c.ranges.iter().map(|r| range(*r)).collect();
    if ranges.is_empty() {
        return None;
    }
    let f = &c.format;
    let mut style = Style::default();
    if let Some(code) = &f.number_format {
        style.num_fmt = NumFmt::new(code);
    }
    if let Some(b) = f.bold {
        style.font.bold = b;
        style.dxf_stated.bold = !b;
    }
    if let Some(i) = f.italic {
        style.font.italic = i;
        style.dxf_stated.italic = !i;
    }
    if let Some(s) = f.strike {
        style.font.strike = s;
        style.dxf_stated.strike = !s;
    }
    if let Some(u) = f.underline {
        style.font.underline = match u {
            x::Underline::Single => Underline::Single,
            x::Underline::Double => Underline::Double,
            x::Underline::SingleAccounting => Underline::SingleAccounting,
            x::Underline::DoubleAccounting => Underline::DoubleAccounting,
            _ => Underline::None,
        };
        style.dxf_stated.underline = style.font.underline == Underline::None;
    }
    if let Some(col) = f.font_color {
        style.font.color = color(col);
    }
    for (src, dst) in [
        (f.left, &mut style.borders.left),
        (f.right, &mut style.borders.right),
        (f.top, &mut style.borders.top),
        (f.bottom, &mut style.borders.bottom),
    ] {
        if let Some(l) = src {
            *dst = line(l);
        }
    }
    if let Some(fill) = f.fill {
        let p = fill.pattern.map(pattern).unwrap_or(PatternType::Solid);
        style.fill = match p {
            PatternType::None => Fill::default(),
            PatternType::Solid => Fill::solid(color(fill.bg.or(fill.fg).unwrap_or(x::Color::Auto))),
            p => Fill { pattern: p, fg: color(fill.fg.unwrap_or(x::Color::Auto)), bg: color(fill.bg.unwrap_or(x::Color::Auto)) },
        };
    }
    let style = Box::new(style);
    let rule = match &c.rule {
        x::ConditionRule::CellIs { operator, formula1, formula2 } => {
            CfRule::CellIs { op: operator_of(*operator), a: formula1.clone(), b: formula2.clone(), style }
        }
        x::ConditionRule::Expression { formula } => CfRule::Expression { formula: formula.clone(), style },
    };
    Some(CondFormat { ranges, rule, priority: 0, stop_if_true: false })
}

/// A data validation rule, as `sheet_read` maps a SpreadsheetML `dataValidation`: a list that
/// is not a literal refers to cells (`=…`).
fn validation_of(v: &x::DataValidation) -> Option<Validation> {
    let ranges: Vec<RangeRef> = v.ranges.iter().map(|r| range(*r)).collect();
    if ranges.is_empty() {
        return None;
    }
    let kind = match v.kind {
        x::ValidationType::Whole => ValidationKind::Whole,
        x::ValidationType::Decimal => ValidationKind::Decimal,
        x::ValidationType::List => ValidationKind::List,
        x::ValidationType::Date => ValidationKind::Date,
        x::ValidationType::Time => ValidationKind::Time,
        x::ValidationType::TextLength => ValidationKind::TextLength,
        x::ValidationType::Custom => ValidationKind::Custom,
        _ => ValidationKind::Any,
    };
    let f1 = if kind == ValidationKind::List && !v.formula1.is_empty() && !v.formula1.starts_with('"') {
        format!("={}", v.formula1)
    } else {
        v.formula1.clone()
    };
    Some(Validation {
        ranges,
        kind,
        op: operator_of(v.operator),
        f1,
        f2: v.formula2.clone(),
        allow_blank: v.allow_blank,
        in_cell_dropdown: v.in_cell_dropdown,
        input_title: v.prompt_title.clone(),
        input_message: v.prompt.clone(),
        show_input: v.show_prompt,
        error_title: v.error_title.clone(),
        error_message: v.error.clone(),
        error_style: match v.error_style {
            x::ErrorStyle::Warning => ErrorStyle::Warning,
            x::ErrorStyle::Information => ErrorStyle::Information,
            _ => ErrorStyle::Stop,
        },
        show_error: v.show_error,
    })
}

fn color(c: x::Color) -> Color {
    match c {
        x::Color::Rgb(rgb) => Color::Rgb(rgb),
        _ => Color::Auto,
    }
}

fn font_of(f: &x::Font) -> Font {
    let mut font = Font::default();
    if let Some(name) = &f.name {
        font.name = name.clone();
    }
    if let Some(size) = f.size {
        font.size = size;
    }
    font.bold = f.bold;
    font.italic = f.italic;
    font.strike = f.strike;
    font.underline = match f.underline {
        x::Underline::Single => Underline::Single,
        x::Underline::Double => Underline::Double,
        x::Underline::SingleAccounting => Underline::SingleAccounting,
        x::Underline::DoubleAccounting => Underline::DoubleAccounting,
        _ => Underline::None,
    };
    font.vert = match f.script {
        x::Script::Superscript => VertAlign::Superscript,
        x::Script::Subscript => VertAlign::Subscript,
        _ => VertAlign::Baseline,
    };
    font.color = color(f.color);
    font.family = f.family;
    font.charset = f.charset;
    font
}

fn border_style(s: x::BorderStyle) -> BorderStyle {
    use x::BorderStyle as B;
    match s {
        B::Thin => BorderStyle::Thin,
        B::Medium => BorderStyle::Medium,
        B::Dashed => BorderStyle::Dashed,
        B::Dotted => BorderStyle::Dotted,
        B::Thick => BorderStyle::Thick,
        B::Double => BorderStyle::Double,
        B::Hair => BorderStyle::Hair,
        B::MediumDashed => BorderStyle::MediumDashed,
        B::DashDot => BorderStyle::DashDot,
        B::MediumDashDot => BorderStyle::MediumDashDot,
        B::DashDotDot => BorderStyle::DashDotDot,
        B::MediumDashDotDot => BorderStyle::MediumDashDotDot,
        B::SlantDashDot => BorderStyle::SlantDashDot,
        _ => BorderStyle::None,
    }
}

fn line(l: x::BorderLine) -> BorderLine {
    let style = border_style(l.style);
    if style == BorderStyle::None {
        return BorderLine::default();
    }
    BorderLine { style, color: color(l.color) }
}

fn pattern(p: x::Pattern) -> PatternType {
    use x::Pattern as P;
    match p {
        P::Solid => PatternType::Solid,
        P::Gray50 => PatternType::Gray50,
        P::Gray75 => PatternType::Gray75,
        P::Gray25 => PatternType::Gray25,
        P::DarkHorizontal => PatternType::DarkHorizontal,
        P::DarkVertical => PatternType::DarkVertical,
        P::DarkDown => PatternType::DarkDown,
        P::DarkUp => PatternType::DarkUp,
        P::DarkGrid => PatternType::DarkGrid,
        P::DarkTrellis => PatternType::DarkTrellis,
        P::LightHorizontal => PatternType::LightHorizontal,
        P::LightVertical => PatternType::LightVertical,
        P::LightDown => PatternType::LightDown,
        P::LightUp => PatternType::LightUp,
        P::LightGrid => PatternType::LightGrid,
        P::LightTrellis => PatternType::LightTrellis,
        P::Gray125 => PatternType::Gray125,
        P::Gray0625 => PatternType::Gray0625,
        _ => PatternType::None,
    }
}

/// The model style of one XF.
fn style_of(f: &x::CellFormat) -> Style {
    let a = f.align;
    let b = f.borders;
    Style {
        font: font_of(&f.font),
        num_fmt: if f.number_format.eq_ignore_ascii_case("General") { NumFmt::default() } else { NumFmt::new(&f.number_format) },
        protection: Protection { locked: f.locked, hidden: f.hidden },
        align: Alignment {
            h: match a.h {
                x::HAlign::Left => HAlign::Left,
                x::HAlign::Center => HAlign::Center,
                x::HAlign::Right => HAlign::Right,
                x::HAlign::Fill => HAlign::Fill,
                x::HAlign::Justify => HAlign::Justify,
                x::HAlign::CenterAcross => HAlign::CenterAcross,
                x::HAlign::Distributed => HAlign::Distributed,
                _ => HAlign::General,
            },
            v: match a.v {
                x::VAlign::Top => VAlign::Top,
                x::VAlign::Center => VAlign::Center,
                x::VAlign::Justify => VAlign::Justify,
                x::VAlign::Distributed => VAlign::Distributed,
                _ => VAlign::Bottom,
            },
            wrap: a.wrap,
            shrink: a.shrink,
            indent: a.indent,
            rotation: a.rotation,
            reading_order: None,
            padding: [None; 4],
        },
        borders: Borders {
            left: line(b.left),
            right: line(b.right),
            top: line(b.top),
            bottom: line(b.bottom),
            diag_down: line(b.diag_down),
            diag_up: line(b.diag_up),
        },
        fill: match pattern(f.fill.pattern) {
            PatternType::None => Fill::default(),
            PatternType::Solid => Fill::solid(color(f.fill.fg)),
            p => Fill { pattern: p, fg: color(f.fill.fg), bg: color(f.fill.bg) },
        },
        ..Style::default()
    }
}
