//! Table slicers in `.xlsx`: read into [`Slicer`] and written back.
//!
//! A table slicer is five things in a file: the slicer (`xl/slicers/slicerN.xml`, listed by the sheet
//! it sits on), the slicer cache (`xl/slicerCaches/slicerCacheN.xml`, listed by the workbook, which
//! names the table and the table column), a defined name for the cache, the drawing object that
//! places it, and the table's own filter, which holds the selection. GridCraft's [`Slicer`] is the
//! front end over that filter, so the selection is read from the table's filter and written with it.
//!
//! Slicers on a PivotTable, and timelines, are not modelled here: they name PivotTable caches and
//! item numbers that GridCraft rewrites, so they are not kept and saving says so
//! ([`Workbook::unkept_content`]).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use gridcraft_model::{Anchor, FilterCriterion, Slicer, SlicerFile, Table, Workbook};

use crate::IoError;
use crate::package::Rel;
use crate::read::Ctx;
use crate::write::{NS_REL, Out, Rels, XML_DECL};
use crate::xml::esc_attr;

pub(crate) const CT_SLICER: &str = "application/vnd.ms-excel.slicer+xml";
pub(crate) const CT_SLICER_CACHE: &str = "application/vnd.ms-excel.slicerCache+xml";
const REL_SLICER: &str = "http://schemas.microsoft.com/office/2007/relationships/slicer";
const REL_SLICER_CACHE: &str = "http://schemas.microsoft.com/office/2007/relationships/slicerCache";
const NS_X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const NS_X15: &str = "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main";
const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const NS_MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
/// The sheet extension that lists a sheet's table slicers.
pub(crate) const EXT_SHEET: &str = "{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}";
/// The workbook extension that lists the table slicer caches.
pub(crate) const EXT_BOOK: &str = "{46BE6895-7355-4a93-B00E-2C351335B9C9}";
/// The slicer cache extension that says which table column the cache filters.
const EXT_CACHE: &str = "{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}";
/// The height of a button when the file doesn't say (EMU).
const DEFAULT_ROW_HEIGHT: u32 = 241_300;
/// The most slicers read from one workbook.
const MAX_SLICERS: usize = 10_000;

/// What reading collects about slicers before the sheets are all read and the tables are known.
#[derive(Default)]
pub(crate) struct In {
    slicers: Vec<RawSlicer>,
    tables: Vec<TableFile>,
    anchors: Vec<(String, String, Anchor)>,
    /// A slicer or timeline object was seen that nothing here models.
    pub(crate) other_objects: bool,
    /// Slicers parts read (one per sheet that lists slicers).
    slicer_parts: usize,
}

struct RawSlicer {
    sheet: String,
    name: String,
    cache: String,
    caption: Option<String>,
    columns: u32,
    file: SlicerFile,
}

/// A table as the file numbers it: the slicer cache names the table and its column by these ids.
struct TableFile {
    sheet: String,
    id: u32,
    name: String,
    columns: Vec<(Option<u32>, String)>,
}

impl In {
    /// Remembers a table's file ids (called as each sheet's tables are read).
    pub(crate) fn table(&mut self, sheet: &str, id: Option<u32>, name: &str, columns: Vec<(Option<u32>, String)>) {
        if let Some(id) = id {
            self.tables.push(TableFile { sheet: sheet.to_string(), id, name: name.to_string(), columns });
        }
    }

    /// Remembers where the drawing puts the slicer called `name` (called as a drawing is read).
    pub(crate) fn anchor(&mut self, sheet: &str, name: &str, anchor: Anchor) {
        if self.anchors.len() < MAX_SLICERS {
            self.anchors.push((sheet.to_string(), name.to_string(), anchor));
        }
    }
}

/// Reads the slicers a sheet lists (`xl/slicers/slicerN.xml`); a part that can't be read is a warning.
pub(crate) fn read_sheet(cx: &mut Ctx<'_>, sheet_part: &str, sheet: &str) -> Result<(), IoError> {
    match read_parts(cx, sheet_part, sheet) {
        Err(IoError::TooLarge(m)) => Err(IoError::TooLarge(m)),
        Err(e) => {
            cx.warn(format!("slicers on sheet \"{sheet}\" could not be read: {e}"));
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

fn read_parts(cx: &mut Ctx<'_>, sheet_part: &str, sheet: &str) -> Result<(), IoError> {
    let rels = cx.pkg.rels(sheet_part)?;
    for rel in rels.iter().filter(|r| r.kind == "slicer" && !r.external) {
        let Some(root) = cx.optional_xml(&rel.target)? else { continue };
        cx.slicers.slicer_parts += 1;
        for s in root.kids("slicer") {
            if cx.slicers.slicers.len() >= MAX_SLICERS {
                cx.warn("more slicers than GridCraft reads; the rest were dropped");
                return Ok(());
            }
            let (Some(name), Some(cache)) = (s.attr("name"), s.attr("cache")) else { continue };
            let other = s
                .attrs
                .iter()
                .filter(|(k, _)| !matches!(k.as_str(), "name" | "cache" | "caption" | "columnCount" | "rowHeight" | "style" | "xmlns"))
                .cloned()
                .collect();
            let file = SlicerFile {
                name: name.to_string(),
                cache: cache.to_string(),
                style: s.attr("style").map(str::to_string),
                row_height: s.attr_u32("rowHeight"),
                other,
            };
            cx.slicers.slicers.push(RawSlicer {
                sheet: sheet.to_string(),
                name: name.to_string(),
                cache: cache.to_string(),
                caption: s.attr("caption").map(str::to_string),
                columns: s.attr_u32("columnCount").unwrap_or(1).clamp(1, 20_000),
                file,
            });
        }
    }
    Ok(())
}

/// What a slicer cache names, when it is the cache of a table slicer.
struct TableCache {
    table_id: u32,
    column: u32,
}

fn read_cache(cx: &mut Ctx<'_>, rel: &Rel) -> Result<Option<(String, TableCache)>, IoError> {
    let Some(root) = cx.optional_xml(&rel.target)? else { return Ok(None) };
    let Some(name) = root.attr("name") else { return Ok(None) };
    let table = root
        .child("extLst")
        .into_iter()
        .flat_map(|l| l.kids("ext"))
        .filter(|e| e.attr("uri").is_some_and(|u| u.eq_ignore_ascii_case(EXT_CACHE)))
        .find_map(|e| e.child("tableSlicerCache"))
        .and_then(|t| Some(TableCache { table_id: t.attr_u32("tableId")?, column: t.attr_u32("column")? }));
    Ok(table.map(|t| (name.to_string(), t)))
}

/// Turns what was read into the sheets' slicers, once every sheet and table is known. Anything that
/// can't be modelled (a PivotTable slicer, a timeline, a slicer on another sheet than its table, a
/// slicer with no drawing object) stays unkept, and the workbook says so. Returns whether
/// everything the file had was modelled.
pub(crate) fn assemble(cx: &mut Ctx<'_>, wb: &mut Workbook, wb_rels: &[Rel]) -> Result<bool, IoError> {
    let raw = std::mem::take(&mut cx.slicers.slicers);
    let tables = std::mem::take(&mut cx.slicers.tables);
    let anchors = std::mem::take(&mut cx.slicers.anchors);
    let mut caches: HashMap<String, TableCache> = HashMap::new();
    let mut cache_parts = 0usize;
    for rel in wb_rels.iter().filter(|r| r.kind == "slicerCache" && !r.external) {
        cache_parts += 1;
        if let Some((name, c)) = read_cache(cx, rel)? {
            caches.entry(name).or_insert(c);
        }
    }
    let mut modelled_caches: HashSet<String> = HashSet::new();
    let mut modelled = 0usize;
    for r in &raw {
        let Some(c) = caches.get(&r.cache) else { continue };
        let Some(tf) = tables.iter().find(|t| t.id == c.table_id) else { continue };
        // A slicer sits on its table's sheet in the model.
        if tf.sheet != r.sheet {
            continue;
        }
        let Some(column) = tf.columns.iter().find(|(id, _)| *id == Some(c.column)).map(|(_, n)| n.clone()) else { continue };
        let Some(anchor) = anchors.iter().find(|(s, n, _)| *s == r.sheet && *n == r.name).map(|(_, _, a)| *a) else { continue };
        let Some(si) = wb.sheets.iter().position(|s| s.name == r.sheet) else { continue };
        let id = cx.next_object_id();
        let Some(sheet) = wb.sheet_mut(si) else { continue };
        let Some(table) = sheet.tables.iter().find(|t| t.name == tf.name) else { continue };
        let Some(col_index) = table.column_index(&column) else { continue };
        let selected = table.filter.iter().find_map(|(off, f)| match f {
            FilterCriterion::Values { values, .. } if *off as usize == col_index => Some(values.clone()),
            _ => None,
        });
        let table_name = table.name.clone();
        sheet.slicers.push(Slicer {
            id,
            table: table_name,
            column: column.clone(),
            caption: r.caption.clone().unwrap_or(column),
            anchor,
            selected,
            columns: r.columns,
            file: r.file.clone(),
        });
        modelled += 1;
        modelled_caches.insert(r.cache.clone());
    }
    // The cache names are defined names in the file; they are written again from the slicers.
    if !modelled_caches.is_empty() {
        wb.names_mut().retain(|n| !(n.scope.is_none() && modelled_caches.iter().any(|c| c.eq_ignore_ascii_case(&n.name))));
    }
    // Every part under the slicer folders was one of those read: a stray part is content not kept.
    let parts_read = cx.pkg.count_parts_under("xl/slicers/", ".xml") == cx.slicers.slicer_parts
        && cx.pkg.count_parts_under("xl/slicerCaches/", ".xml") == cache_parts;
    let all_modelled = parts_read && modelled == raw.len() && modelled_caches.len() == cache_parts && !cx.slicers.other_objects;
    if !all_modelled && (cache_parts > 0 || !raw.is_empty() || !parts_read) {
        cx.warn("a slicer that is not on a table (a PivotTable slicer) could not be kept");
    }
    Ok(all_modelled)
}

/// A slicer to write: its position in the sheet's list, the names it is written with and the file
/// ids of its table and column.
pub(crate) struct Planned {
    pub index: usize,
    pub name: String,
    pub cache: String,
}

/// Lays out a sheet's slicers: finds each one's table (the sheet's tables with the ids they will be
/// written with, starting at `first_table_id`) and column, and writes each slicer cache not written
/// yet. A slicer whose table or column is gone is left out.
pub(crate) fn plan(sheet: &gridcraft_model::Sheet, tables: &[(&Table, Vec<String>)], first_table_id: u32, out: &mut Out) -> Vec<Planned> {
    let mut planned = Vec::new();
    for (index, sl) in sheet.slicers.iter().enumerate() {
        let Some((k, (_, cols))) = tables.iter().enumerate().find(|(_, (t, _))| t.name.eq_ignore_ascii_case(&sl.table)) else { continue };
        let Some(col) = cols.iter().position(|c| c.eq_ignore_ascii_case(&sl.column)) else { continue };
        let table_id = first_table_id + k as u32;
        let column_id = col as u32 + 1;
        let name = unique(&mut out.slicer_names, if sl.file.name.is_empty() { &sl.caption } else { &sl.file.name }, "Slicer");
        let cache = match out.slicer_cache_for.get(&(table_id, column_id)) {
            Some(c) => c.clone(),
            None => {
                let wanted = if sl.file.cache.is_empty() { format!("Slicer_{}", defined_name_part(&sl.column)) } else { sl.file.cache.clone() };
                let cache = unique(&mut out.slicer_cache_names, &wanted, "Slicer_");
                out.slicer_caches_written += 1;
                let part = format!("xl/slicerCaches/slicerCache{}.xml", out.slicer_caches_written);
                let xml = format!(
                    "{XML_DECL}<slicerCacheDefinition xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS_MAIN}\" name=\"{}\" sourceName=\"{}\"><extLst><ext uri=\"{EXT_CACHE}\" xmlns:x15=\"{NS_X15}\"><x15:tableSlicerCache tableId=\"{table_id}\" column=\"{column_id}\"/></ext></extLst></slicerCacheDefinition>",
                    esc_attr(&cache),
                    esc_attr(&sl.column)
                );
                out.part(&part, Some(CT_SLICER_CACHE), xml.into_bytes());
                out.slicer_cache_for.insert((table_id, column_id), cache.clone());
                out.slicer_caches.push((cache.clone(), part));
                cache
            }
        };
        planned.push(Planned { index, name, cache });
    }
    planned
}

/// Writes the sheet's slicers part and the relationship to it; returns the sheet extension that
/// lists it (for the sheet's `<extLst>`), or nothing when no slicer is written.
pub(crate) fn write_sheet(sheet: &gridcraft_model::Sheet, planned: &[Planned], rels: &mut Rels, out: &mut Out) -> String {
    if planned.is_empty() {
        return String::new();
    }
    out.slicer_parts += 1;
    let part = format!("xl/slicers/slicer{}.xml", out.slicer_parts);
    let mut s = format!("{XML_DECL}<slicers xmlns=\"{NS_X14}\" xmlns:mc=\"{NS_MC}\" mc:Ignorable=\"x\" xmlns:x=\"{NS_MAIN}\">");
    for p in planned {
        let Some(sl) = sheet.slicers.get(p.index) else { continue };
        let _ = write!(s, "<slicer name=\"{}\" cache=\"{}\" caption=\"{}\"", esc_attr(&p.name), esc_attr(&p.cache), esc_attr(&sl.caption));
        if sl.columns > 1 {
            let _ = write!(s, " columnCount=\"{}\"", sl.columns);
        }
        if let Some(style) = &sl.file.style {
            let _ = write!(s, " style=\"{}\"", esc_attr(style));
        }
        let _ = write!(s, " rowHeight=\"{}\"", sl.file.row_height.unwrap_or(DEFAULT_ROW_HEIGHT));
        for (k, v) in &sl.file.other {
            if k.chars().all(|c| c.is_ascii_alphanumeric()) {
                let _ = write!(s, " {k}=\"{}\"", esc_attr(v));
            }
        }
        s.push_str("/>");
    }
    s.push_str("</slicers>");
    out.part(&part, Some(CT_SLICER), s.into_bytes());
    let rid = rels.add_uri(REL_SLICER, &format!("../slicers/slicer{}.xml", out.slicer_parts));
    format!(
        "<ext uri=\"{EXT_SHEET}\" xmlns:x15=\"{NS_X15}\"><x14:slicerList xmlns:x14=\"{NS_X14}\"><x14:slicer xmlns:r=\"{NS_REL}\" r:id=\"{rid}\"/></x14:slicerList></ext>"
    )
}

/// The workbook's extension that lists the slicer caches, and their defined names; the caches get
/// their relationships here. Both empty when no slicer was written.
pub(crate) fn workbook_parts(caches: &[(String, String)], wb_rels: &mut Rels) -> (String, Vec<String>) {
    if caches.is_empty() {
        return (String::new(), vec![]);
    }
    let mut list = String::new();
    for (_, part) in caches {
        let rid = wb_rels.add_uri(REL_SLICER_CACHE, part.strip_prefix("xl/").unwrap_or(part));
        let _ = write!(list, "<x14:slicerCache r:id=\"{rid}\"/>");
    }
    let ext = format!("<ext uri=\"{EXT_BOOK}\" xmlns:x15=\"{NS_X15}\"><x15:slicerCaches xmlns:x14=\"{NS_X14}\">{list}</x15:slicerCaches></ext>");
    (ext, caches.iter().map(|(name, _)| name.clone()).collect())
}

/// The drawing object of a slicer: an anchor holding the slicer's frame, with a plain shape for
/// programs that don't know slicers.
pub(crate) fn drawing_xml(name: &str, id: usize, xdr_xfrm: &str, a_xfrm: &str) -> String {
    let name = esc_attr(name);
    format!(
        "<mc:AlternateContent xmlns:mc=\"{NS_MC}\"><mc:Choice xmlns:a15=\"http://schemas.microsoft.com/office/drawing/2012/main\" Requires=\"a15\"><xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"{id}\" name=\"{name}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr>{xdr_xfrm}<a:graphic><a:graphicData uri=\"http://schemas.microsoft.com/office/drawing/2010/slicer\"><sle:slicer xmlns:sle=\"http://schemas.microsoft.com/office/drawing/2010/slicer\" name=\"{name}\"/></a:graphicData></a:graphic></xdr:graphicFrame></mc:Choice><mc:Fallback><xdr:sp macro=\"\" textlink=\"\"><xdr:nvSpPr><xdr:cNvPr id=\"0\" name=\"\"/><xdr:cNvSpPr><a:spLocks noTextEdit=\"1\"/></xdr:cNvSpPr></xdr:nvSpPr><xdr:spPr>{a_xfrm}<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:solidFill><a:prstClr val=\"white\"/></a:solidFill></xdr:spPr><xdr:txBody><a:bodyPr vertOverflow=\"clip\" horzOverflow=\"clip\"/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\" sz=\"1100\"/><a:t>A slicer. It works only in a program that supports slicers.</a:t></a:r></a:p></xdr:txBody></xdr:sp></mc:Fallback></mc:AlternateContent>",
    )
}

/// `wanted` made unique among `taken` (case-insensitive) by a number after it, and recorded.
fn unique(taken: &mut HashSet<String>, wanted: &str, fallback: &str) -> String {
    let base = if wanted.trim().is_empty() { fallback.to_string() } else { wanted.to_string() };
    let mut candidate = base.clone();
    let mut n = 1u32;
    while !taken.insert(candidate.to_ascii_lowercase()) {
        n = n.saturating_add(1);
        candidate = format!("{base} {n}");
    }
    candidate
}

/// A column's name as part of a defined name: letters, digits and underscores only.
fn defined_name_part(column: &str) -> String {
    let s: String = column.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if s.is_empty() { "Column".into() } else { s }
}
