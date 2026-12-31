//! What `craft-ods` does not return from an ODS `content.xml`: row heights and hidden rows,
//! comments, hyperlinks and named ranges and expressions.

use craft_xml::El;

use crate::ods_formula::to_formula;

const MAX_ROWS: u32 = 1_048_576;
const MAX_COLS: u32 = 16_384;
const MAX_ITEMS: usize = 100_000;

pub(crate) struct RowSpan {
    pub first: u32,
    pub count: u32,
    /// `style:row-height` in points, when the row has a fixed height.
    pub height_pt: Option<f64>,
    pub hidden: bool,
}

pub(crate) struct Note {
    pub row: u32,
    pub col: u32,
    pub author: String,
    pub text: String,
}

pub(crate) struct Link {
    pub row: u32,
    pub col: u32,
    /// `#Sheet.A1` for a place in the file, else a URL or path.
    pub href: String,
}

pub(crate) struct Name {
    /// The table the name belongs to; `None` for the workbook.
    pub table: Option<usize>,
    pub name: String,
    /// The formula without `=`.
    pub formula: String,
}

#[derive(Default)]
pub(crate) struct TableExtra {
    pub rows: Vec<RowSpan>,
    pub notes: Vec<Note>,
    pub links: Vec<Link>,
}

#[derive(Default)]
pub(crate) struct Extra {
    pub tables: Vec<TableExtra>,
    pub names: Vec<Name>,
}

pub(crate) fn read(content: &El, styles: &craft_odf::style::Styles) -> Extra {
    let mut out = Extra::default();
    let Some(sp) = content.child("office:body").and_then(|b| b.child("office:spreadsheet")) else { return out };
    for (i, t) in sp.children("table:table").enumerate() {
        let mut x = TableExtra::default();
        let mut row = 0u32;
        rows(styles, t, &mut row, &mut x);
        out.tables.push(x);
        if let Some(n) = t.child("table:named-expressions") {
            names(n, Some(i), &mut out.names);
        }
    }
    if let Some(n) = sp.child("table:named-expressions") {
        names(n, None, &mut out.names);
    }
    out
}

fn rows(styles: &craft_odf::style::Styles, e: &El, next: &mut u32, x: &mut TableExtra) {
    for r in e.elements() {
        match r.name.as_str() {
            "table:table-row" => {
                let count = repeat(r, "table:number-rows-repeated").min(MAX_ROWS.saturating_sub(*next));
                if count == 0 {
                    return;
                }
                let height_pt = r.attr("table:style-name").and_then(|n| styles.style("table-row", n)).and_then(|s| {
                    let p = &s.properties;
                    let optimal = p.get("style:table-row-properties", "style:use-optimal-row-height") == Some("true");
                    p.get("style:table-row-properties", "style:row-height").filter(|_| !optimal).and_then(length)
                });
                let hidden = matches!(r.attr("table:visibility"), Some("collapse" | "collapsed" | "filter"));
                if height_pt.is_some() || hidden {
                    x.rows.push(RowSpan { first: *next, count, height_pt, hidden });
                }
                cells(r, *next, x);
                *next += count;
            }
            "table:table-rows" | "table:table-header-rows" | "table:table-row-group" => rows(styles, r, next, x),
            _ => {}
        }
    }
}

fn cells(row: &El, r: u32, x: &mut TableExtra) {
    let mut col = 0u32;
    for c in row.elements() {
        if !matches!(c.name.as_str(), "table:table-cell" | "table:covered-table-cell") {
            continue;
        }
        let count = repeat(c, "table:number-columns-repeated");
        if col >= MAX_COLS {
            break;
        }
        if x.notes.len() + x.links.len() < MAX_ITEMS {
            if let Some(a) = c.child("office:annotation") {
                let text = paragraphs(a);
                if !text.is_empty() {
                    let author = a.child("dc:creator").map(|d| d.text().into_owned()).unwrap_or_default();
                    x.notes.push(Note { row: r, col, author, text });
                }
            }
            let href = c.descendants().find(|d| d.name == "text:a").and_then(|a| a.attr("xlink:href")).filter(|h| !h.is_empty());
            if let Some(href) = href {
                x.links.push(Link { row: r, col, href: href.to_string() });
            }
        }
        col = col.saturating_add(count);
    }
}

fn paragraphs(annotation: &El) -> String {
    annotation.children("text:p").map(|p| p.text().into_owned()).collect::<Vec<_>>().join("\n")
}

fn repeat(e: &El, attr: &str) -> u32 {
    e.attr(attr).and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1)
}

fn names(list: &El, table: Option<usize>, out: &mut Vec<Name>) {
    for n in list.elements() {
        let Some(name) = n.attr("table:name") else { continue };
        let formula = match n.name.as_str() {
            "table:named-range" => n.attr("table:cell-range-address").and_then(|a| to_formula(&format!("of:=[{a}]"))),
            "table:named-expression" => {
                n.attr("table:expression").and_then(|e| if e.contains(":=") { to_formula(e) } else { to_formula(&format!("of:={e}")) })
            }
            _ => None,
        };
        if let Some(formula) = formula {
            out.push(Name { table, name: name.to_string(), formula });
        }
    }
}

/// A length in points (`0.5in`, `12pt`, `1cm`).
pub(crate) fn length(s: &str) -> Option<f64> {
    crate::ods_style::points(s)
}
