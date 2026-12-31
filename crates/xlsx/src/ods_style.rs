//! Cell formatting of an ODS file: number format, font, fill, borders and alignment, read from the
//! cell styles of `content.xml` and `styles.xml` with `craft-odf`.

use craft_odf::style::{Properties, Styles};
use craft_odf::{Limits, Package};
use gridcraft_model::{BorderLine, BorderStyle, Color, HAlign, NumFmt, Style, Underline, VAlign};

const TEXT: &str = "style:text-properties";
const CELL: &str = "style:table-cell-properties";
const PARA: &str = "style:paragraph-properties";

/// The styles of one ODS package.
pub(crate) struct OdsStyles {
    styles: Styles,
    /// The columns of each table, in the order the file lists the tables.
    tables: Vec<Vec<ColSpan>>,
    pub(crate) extra: crate::ods_extra::Extra,
}

/// A run of columns with the same style (`table:table-column`, with its repeat count).
pub(crate) struct ColSpan {
    pub first: u32,
    pub count: u32,
    /// `table:default-cell-style-name`: the style of the cells that state none.
    pub cell_style: Option<String>,
    /// `style:column-width` in points.
    pub width_pt: Option<f64>,
    pub hidden: bool,
}

const MAX_COLS: u32 = 16384;

impl OdsStyles {
    /// The styles of `bytes`, or `None` when the package or its styles cannot be read.
    pub(crate) fn load(bytes: &[u8]) -> Option<OdsStyles> {
        let mut pkg = Package::open(bytes, &Limits::DEFAULT).ok()?;
        let content = craft_xml::parse(&pkg.read("content.xml").ok()??).ok()?;
        let styles = pkg.read("styles.xml").ok().flatten().and_then(|b| craft_xml::parse(&b).ok());
        let styles = Styles::read(styles.as_ref(), Some(&content));
        let tables = content
            .child("office:body")
            .and_then(|b| b.child("office:spreadsheet"))
            .map(|sp| sp.children("table:table").map(|t| columns(&styles, t)).collect())
            .unwrap_or_default();
        let extra = crate::ods_extra::read(&content, &styles);
        Some(OdsStyles { styles, tables, extra })
    }

    /// The column runs of table number `index`.
    pub(crate) fn columns(&self, index: usize) -> &[ColSpan] {
        self.tables.get(index).map_or(&[], Vec::as_slice)
    }

    /// The default cell style of column `col` of table `index`.
    pub(crate) fn column_style(&self, index: usize, col: u32) -> Option<&str> {
        self.columns(index).iter().find(|c| col >= c.first && col - c.first < c.count).and_then(|c| c.cell_style.as_deref())
    }

    /// The format code of cell style `name` (through its parents), if it has a data style.
    pub(crate) fn format_code(&self, name: &str) -> Option<String> {
        let data = self.styles.chain("table-cell", name).into_iter().find_map(|s| s.data_style.clone())?;
        self.styles.data_styles().format_code(&data)
    }

    /// Applies what cell style `name` states to `s`. Returns false when it states nothing.
    pub(crate) fn apply(&self, name: &str, s: &mut Style) -> bool {
        if self.styles.style("table-cell", name).is_none() {
            return false;
        }
        if let Some(code) = self.format_code(name) {
            s.num_fmt = NumFmt::new(&code);
        }
        let p = self.styles.resolve("table-cell", Some(name));
        font(&self.styles, &p, s);
        cell(&p, s);
        true
    }
}

fn font(styles: &Styles, p: &Properties, s: &mut Style) {
    // A declared face wins over an inherited `fo:font-family`, as LibreOffice writes both.
    let family = p
        .get(TEXT, "style:font-name")
        .and_then(|n| styles.font(n))
        .map(|f| f.family.clone())
        .or_else(|| p.get(TEXT, "fo:font-family").map(|f| f.trim_matches('\'').to_string()));
    if let Some(f) = family.filter(|f| !f.is_empty()) {
        s.font.name = f;
        s.font.minor = false;
    }
    if let Some(size) = p.get(TEXT, "fo:font-size").and_then(points).filter(|v| *v > 0.0 && *v < 1000.0) {
        s.font.size = size as f32;
    }
    if let Some(w) = p.get(TEXT, "fo:font-weight") {
        s.font.bold = w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600);
    }
    if let Some(v) = p.get(TEXT, "fo:font-style") {
        s.font.italic = v == "italic" || v == "oblique";
    }
    if let Some(u) = p.get(TEXT, "style:text-underline-style") {
        s.font.underline = if u == "none" {
            Underline::None
        } else if p.get(TEXT, "style:text-underline-type") == Some("double") {
            Underline::Double
        } else {
            Underline::Single
        };
    }
    if let Some(v) = p.get(TEXT, "style:text-line-through-style") {
        s.font.strike = v != "none";
    }
    if let Some(c) = p.get(TEXT, "fo:color").and_then(Color::from_hex) {
        s.font.color = c;
    }
}

fn cell(p: &Properties, s: &mut Style) {
    if let Some(c) = p.get(CELL, "fo:background-color").and_then(Color::from_hex) {
        s.fill = gridcraft_model::Fill::solid(c);
    }
    for (attr, line) in [
        ("fo:border-left", &mut s.borders.left),
        ("fo:border-right", &mut s.borders.right),
        ("fo:border-top", &mut s.borders.top),
        ("fo:border-bottom", &mut s.borders.bottom),
    ] {
        if let Some(b) = p.get(CELL, attr) {
            *line = border(b);
        }
    }
    if let Some(v) = p.get(CELL, "style:vertical-align") {
        s.align.v = match v {
            "top" => VAlign::Top,
            "middle" => VAlign::Center,
            "bottom" => VAlign::Bottom,
            _ => s.align.v,
        };
    }
    if let Some(w) = p.get(CELL, "fo:wrap-option") {
        s.align.wrap = w == "wrap";
    }
    if let Some(a) = p.get(PARA, "fo:text-align") {
        s.align.h = match a {
            "start" | "left" => HAlign::Left,
            "end" | "right" => HAlign::Right,
            "center" => HAlign::Center,
            "justify" => HAlign::Justify,
            _ => s.align.h,
        };
    }
}

/// `0.74pt solid #000000`: a width, a line and a colour, in any order the file wrote them.
fn border(spec: &str) -> BorderLine {
    let mut width = None;
    let mut line = "solid";
    let mut color = Color::Auto;
    for part in spec.split_whitespace() {
        if let Some(w) = points(part) {
            width = Some(w);
        } else if let Some(c) = Color::from_hex(part).filter(|_| part.starts_with('#')) {
            color = c;
        } else {
            line = part;
        }
    }
    let style = match line {
        "none" | "hidden" => BorderStyle::None,
        "double" => BorderStyle::Double,
        "dotted" => BorderStyle::Dotted,
        "dashed" => BorderStyle::Dashed,
        _ => match width {
            Some(w) if w >= 2.0 => BorderStyle::Thick,
            Some(w) if w >= 1.0 => BorderStyle::Medium,
            Some(w) if w > 0.0 && w < 0.4 => BorderStyle::Hair,
            _ => BorderStyle::Thin,
        },
    };
    BorderLine { style, color: if style == BorderStyle::None { Color::Auto } else { color } }
}

/// A length in points: `10pt`, `0.5cm`, `3mm`, `0.1in`. `None` when it is not a length.
pub(crate) fn points(s: &str) -> Option<f64> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len()));
    let n: f64 = num.parse().ok()?;
    let k = match unit {
        "pt" | "" => 1.0,
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 25.4,
        "in" => 72.0,
        "pc" => 12.0,
        _ => return None,
    };
    n.is_finite().then_some(n * k)
}

/// The column runs of table `t`, looking through the groups and header sections that hold them.
fn columns(styles: &Styles, t: &craft_xml::El) -> Vec<ColSpan> {
    fn walk(styles: &Styles, e: &craft_xml::El, next: &mut u32, out: &mut Vec<ColSpan>) {
        for c in e.elements() {
            match c.name.as_str() {
                "table:table-column" => {
                    let count = c.attr("table:number-columns-repeated").and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
                    if *next >= MAX_COLS {
                        return;
                    }
                    let count = count.min(MAX_COLS - *next);
                    let width_pt = c
                        .attr("table:style-name")
                        .and_then(|n| styles.style("table-column", n))
                        .and_then(|st| st.properties.get("style:table-column-properties", "style:column-width").and_then(points));
                    out.push(ColSpan {
                        first: *next,
                        count,
                        cell_style: c.attr("table:default-cell-style-name").map(str::to_string),
                        width_pt,
                        hidden: matches!(c.attr("table:visibility"), Some("collapse" | "collapsed" | "filter")),
                    });
                    *next += count;
                }
                "table:table-columns" | "table:table-header-columns" | "table:table-column-group" => walk(styles, c, next, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(styles, t, &mut 0, &mut out);
    out
}
