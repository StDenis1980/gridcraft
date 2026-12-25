//! Table slicers: read from a package built the way Excel lays one out, written back, and kept
//! through a save. Packages are built in code.

use std::collections::BTreeMap;
use std::io::Read;

use gridcraft_core::{CellRef, RangeRef, Value};
use gridcraft_model::*;

use super::make_zip;
use crate::{read_xlsx, write_xlsx};

const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const NS_X14: &str = "http://schemas.microsoft.com/office/spreadsheetml/2009/9/main";
const NS_X15: &str = "http://schemas.microsoft.com/office/spreadsheetml/2010/11/main";
const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

fn unzip(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut s = String::new();
            let name = f.name().unwrap().to_string();
            let _ = f.read_to_string(&mut s);
            (name, s)
        })
        .collect()
}

fn rels(items: &[(&str, &str, &str)]) -> String {
    let mut s = String::from(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#);
    for (id, ty, target) in items {
        let ty = if ty.starts_with("http") { (*ty).to_string() } else { format!("{NS_R}/{ty}") };
        s.push_str(&format!(r#"<Relationship Id="{id}" Type="{ty}" Target="{target}"/>"#));
    }
    s.push_str("</Relationships>");
    s
}

const SALES: [(&str, &str, u32, f64); 8] = [
    ("East", "A", 2024, 10.5),
    ("West", "B", 2024, 20.0),
    ("North", "A", 2025, 30.0),
    ("South", "B", 2025, 40.0),
    ("East", "B", 2025, 50.0),
    ("West", "A", 2024, 60.0),
    ("North", "B", 2024, 70.0),
    ("South", "A", 2025, 80.0),
];

/// What an Excel file with table slicers holds, as the format lays it out: a table "tblSales" with a
/// filter on Region (East and West), three slicers (Region, Product, Year) in `xl/slicers/slicer1.xml`,
/// their caches, a defined name for each cache, and the drawing objects that place them. `slicer_cache`
/// replaces the Region cache's table reference (to make it a PivotTable slicer, say).
fn excel_package(region_cache: &str) -> Vec<u8> {
    let types = r#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/tables/table1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/><Override PartName="/xl/drawings/drawing1.xml" ContentType="application/vnd.openxmlformats-officedocument.drawing+xml"/><Override PartName="/xl/slicers/slicer1.xml" ContentType="application/vnd.ms-excel.slicer+xml"/><Override PartName="/xl/slicerCaches/slicerCache1.xml" ContentType="application/vnd.ms-excel.slicerCache+xml"/><Override PartName="/xl/slicerCaches/slicerCache2.xml" ContentType="application/vnd.ms-excel.slicerCache+xml"/><Override PartName="/xl/slicerCaches/slicerCache3.xml" ContentType="application/vnd.ms-excel.slicerCache+xml"/></Types>"#;
    let workbook = format!(
        r#"<?xml version="1.0"?><workbook xmlns="{NS_MAIN}" xmlns:r="{NS_R}"><sheets><sheet name="Sales" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="Slicer_Region">#N/A</definedName><definedName name="Slicer_Product">#N/A</definedName><definedName name="Slicer_Year">#N/A</definedName></definedNames><extLst><ext uri="{{46BE6895-7355-4a93-B00E-2C351335B9C9}}" xmlns:x15="{NS_X15}"><x15:slicerCaches xmlns:x14="{NS_X14}"><x14:slicerCache r:id="rId2"/><x14:slicerCache r:id="rId3"/><x14:slicerCache r:id="rId4"/></x15:slicerCaches></ext></extLst></workbook>"#
    );
    let mut rows = String::new();
    rows.push_str(r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Region</t></is></c><c r="B1" t="inlineStr"><is><t>Product</t></is></c><c r="C1" t="inlineStr"><is><t>Year</t></is></c><c r="D1" t="inlineStr"><is><t>Amount</t></is></c></row>"#);
    for (i, (region, product, year, amount)) in SALES.iter().enumerate() {
        let r = i + 2;
        let hidden = if matches!(*region, "North" | "South") { r#" hidden="1""# } else { "" };
        rows.push_str(&format!(
            r#"<row r="{r}"{hidden}><c r="A{r}" t="inlineStr"><is><t>{region}</t></is></c><c r="B{r}" t="inlineStr"><is><t>{product}</t></is></c><c r="C{r}"><v>{year}</v></c><c r="D{r}"><v>{amount}</v></c></row>"#
        ));
    }
    let sheet = format!(
        r#"<?xml version="1.0"?><worksheet xmlns="{NS_MAIN}" xmlns:r="{NS_R}"><sheetData>{rows}</sheetData><drawing r:id="rId1"/><tableParts count="1"><tablePart r:id="rId2"/></tableParts><extLst><ext uri="{{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}}" xmlns:x15="{NS_X15}"><x14:slicerList xmlns:x14="{NS_X14}"><x14:slicer r:id="rId3"/></x14:slicerList></ext></extLst></worksheet>"#
    );
    let table = format!(
        r#"<?xml version="1.0"?><table xmlns="{NS_MAIN}" id="1" name="tblSales" displayName="tblSales" ref="A1:D9" totalsRowShown="0"><autoFilter ref="A1:D9"><filterColumn colId="0"><filters><filter val="East"/><filter val="West"/></filters></filterColumn></autoFilter><tableColumns count="4"><tableColumn id="1" name="Region"/><tableColumn id="2" name="Product"/><tableColumn id="3" name="Year"/><tableColumn id="4" name="Amount"/></tableColumns><tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/></table>"#
    );
    let anchor = |from_col: u32, id: u32, name: &str| {
        format!(
            r#"<xdr:twoCellAnchor editAs="oneCell"><xdr:from><xdr:col>{from_col}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>1</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>{}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>9</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><mc:AlternateContent xmlns:mc="{NS_MC}"><mc:Choice xmlns:a15="http://schemas.microsoft.com/office/drawing/2012/main" Requires="a15"><xdr:graphicFrame macro=""><xdr:nvGraphicFramePr><xdr:cNvPr id="{id}" name="{name}"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/></xdr:xfrm><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2010/slicer"><sle:slicer xmlns:sle="http://schemas.microsoft.com/office/drawing/2010/slicer" name="{name}"/></a:graphicData></a:graphic></xdr:graphicFrame></mc:Choice><mc:Fallback><xdr:sp macro="" textlink=""><xdr:nvSpPr><xdr:cNvPr id="0" name=""/><xdr:cNvSpPr><a:spLocks noTextEdit="1"/></xdr:cNvSpPr></xdr:nvSpPr><xdr:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1" cy="1"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></xdr:spPr></xdr:sp></mc:Fallback></mc:AlternateContent><xdr:clientData/></xdr:twoCellAnchor>"#,
            from_col + 2
        )
    };
    let drawing = format!(
        r#"<?xml version="1.0"?><xdr:wsDr xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">{}{}{}</xdr:wsDr>"#,
        anchor(5, 2, "Region"),
        anchor(8, 3, "Product"),
        anchor(11, 4, "Year")
    );
    let slicers = format!(
        r#"<?xml version="1.0"?><slicers xmlns="{NS_X14}" xmlns:mc="{NS_MC}" mc:Ignorable="x" xmlns:x="{NS_MAIN}"><slicer name="Region" cache="Slicer_Region" caption="Region" columnCount="2" style="SlicerStyleLight3" showCaption="0" rowHeight="241300"/><slicer name="Product" cache="Slicer_Product" caption="Product" rowHeight="241300"/><slicer name="Year" cache="Slicer_Year" caption="Year" rowHeight="241300"/></slicers>"#
    );
    let cache = |name: &str, source: &str, ext: &str| {
        format!(
            r#"<?xml version="1.0"?><slicerCacheDefinition xmlns="{NS_X14}" xmlns:mc="{NS_MC}" mc:Ignorable="x" xmlns:x="{NS_MAIN}" name="{name}" sourceName="{source}">{ext}</slicerCacheDefinition>"#
        )
    };
    let table_ext = |column: u32| {
        format!(
            r#"<extLst><ext uri="{{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}}" xmlns:x15="{NS_X15}"><x15:tableSlicerCache tableId="1" column="{column}"/></ext></extLst>"#
        )
    };
    let region = cache("Slicer_Region", "Region", region_cache);
    let product = cache("Slicer_Product", "Product", &table_ext(2));
    let year = cache("Slicer_Year", "Year", &table_ext(3));
    let root_rels = rels(&[("rId1", "officeDocument", "xl/workbook.xml")]);
    let wb_rels = rels(&[
        ("rId1", "worksheet", "worksheets/sheet1.xml"),
        ("rId2", "http://schemas.microsoft.com/office/2007/relationships/slicerCache", "slicerCaches/slicerCache1.xml"),
        ("rId3", "http://schemas.microsoft.com/office/2007/relationships/slicerCache", "slicerCaches/slicerCache2.xml"),
        ("rId4", "http://schemas.microsoft.com/office/2007/relationships/slicerCache", "slicerCaches/slicerCache3.xml"),
    ]);
    let sheet_rels = rels(&[
        ("rId1", "drawing", "../drawings/drawing1.xml"),
        ("rId2", "table", "../tables/table1.xml"),
        ("rId3", "http://schemas.microsoft.com/office/2007/relationships/slicer", "../slicers/slicer1.xml"),
    ]);
    make_zip(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
        ("xl/worksheets/_rels/sheet1.xml.rels", sheet_rels.as_bytes()),
        ("xl/tables/table1.xml", table.as_bytes()),
        ("xl/drawings/drawing1.xml", drawing.as_bytes()),
        ("xl/slicers/slicer1.xml", slicers.as_bytes()),
        ("xl/slicerCaches/slicerCache1.xml", region.as_bytes()),
        ("xl/slicerCaches/slicerCache2.xml", product.as_bytes()),
        ("xl/slicerCaches/slicerCache3.xml", year.as_bytes()),
    ])
}

fn region_table_cache() -> String {
    format!(
        r#"<extLst><ext uri="{{2F2917AC-EB37-4324-AD4E-5DD8C200BD13}}" xmlns:x15="{NS_X15}"><x15:tableSlicerCache tableId="1" column="1"/></ext></extLst>"#
    )
}

#[test]
fn table_slicers_are_read_with_their_filter() {
    let (wb, report) = read_xlsx(&excel_package(&region_table_cache())).unwrap();
    let sheet = wb.sheet(0).unwrap();
    assert_eq!(sheet.slicers.len(), 3, "{:?}", report.warnings);
    let region = sheet.slicers.iter().find(|s| s.column == "Region").unwrap();
    assert_eq!(region.table, "tblSales");
    assert_eq!(region.columns, 2);
    assert_eq!(region.selected.as_deref(), Some(&["East".to_string(), "West".to_string()][..]), "the selection is the table's filter");
    assert!(sheet.slicers.iter().filter(|s| s.column != "Region").all(|s| s.selected.is_none()), "the other columns are not filtered");
    assert!(
        region.anchor.cell.col < sheet.slicers.iter().find(|s| s.column == "Year").unwrap().anchor.cell.col,
        "they sit where the drawing put them"
    );
    assert!(wb.unkept_content.is_empty(), "nothing is lost: {:?}", wb.unkept_content);
    assert!(wb.names.iter().all(|n| !n.name.starts_with("Slicer_")), "the cache names are written again from the slicers");
    assert!(report.warnings.iter().all(|w| !w.contains("slicer")), "{:?}", report.warnings);
}

#[test]
fn table_slicers_survive_a_save_as_excel_lays_them_out() {
    let (wb, _) = read_xlsx(&excel_package(&region_table_cache())).unwrap();
    let bytes = write_xlsx(&wb).unwrap();
    let parts = unzip(&bytes);
    // The five things a table slicer is.
    assert!(parts.keys().any(|k| k.starts_with("xl/slicers/slicer")), "{:?}", parts.keys());
    assert_eq!(parts.keys().filter(|k| k.starts_with("xl/slicerCaches/slicerCache") && !k.contains("_rels")).count(), 3);
    let types = &parts["[Content_Types].xml"];
    assert!(types.contains("application/vnd.ms-excel.slicer+xml") && types.contains("application/vnd.ms-excel.slicerCache+xml"), "{types}");
    let slicers = &parts["xl/slicers/slicer1.xml"];
    assert!(slicers.contains(r#"name="Region""#) && slicers.contains(r#"cache="Slicer_Region""#), "{slicers}");
    assert!(
        slicers.contains(r#"style="SlicerStyleLight3""#) && slicers.contains(r#"showCaption="0""#),
        "what the file said is written back: {slicers}"
    );
    assert!(slicers.contains(r#"columnCount="2""#), "{slicers}");
    let cache: &String =
        parts.iter().find(|(k, v)| k.starts_with("xl/slicerCaches/") && v.contains(r#"sourceName="Product""#)).map(|(_, v)| v).unwrap();
    assert!(cache.contains(r#"tableId="1""#) && cache.contains(r#"column="2""#), "{cache}");
    let workbook = &parts["xl/workbook.xml"];
    assert_eq!(workbook.matches("<definedName name=\"Slicer_Region\"").count(), 1, "{workbook}");
    assert!(workbook.contains("{46BE6895-7355-4a93-B00E-2C351335B9C9}"), "{workbook}");
    assert!(parts["xl/worksheets/sheet1.xml"].contains("{3A4CF648-6AED-40f4-86FF-DC5316D8AED3}"));
    let drawing = parts.iter().find(|(k, _)| k.starts_with("xl/drawings/drawing") && !k.contains("_rels")).map(|(_, v)| v).unwrap();
    assert_eq!(drawing.matches("drawing/2010/slicer").count(), 3 * 2, "a frame per slicer: {drawing}");

    // Every relationship id the new parts use is declared.
    let wb_rels = &parts["xl/_rels/workbook.xml.rels"];
    for id in workbook.split("r:id=\"").skip(1).map(|s| s.split('"').next().unwrap()) {
        assert!(wb_rels.contains(&format!("Id=\"{id}\"")), "{id} in {wb_rels}");
    }
}

#[test]
fn a_saved_table_slicer_reads_back_the_same() {
    let (wb, _) = read_xlsx(&excel_package(&region_table_cache())).unwrap();
    let (again, report) = read_xlsx(&write_xlsx(&wb).unwrap()).unwrap();
    let (a, b) = (wb.sheet(0).unwrap(), again.sheet(0).unwrap());
    assert_eq!(a.slicers.len(), b.slicers.len(), "{:?}", report.warnings);
    for x in &a.slicers {
        let y = b.slicers.iter().find(|y| y.column == x.column).unwrap();
        assert_eq!((&x.table, &x.caption, x.columns, &x.selected), (&y.table, &y.caption, y.columns, &y.selected));
        assert_eq!(x.file.style, y.file.style);
        assert_eq!(x.file.other, y.file.other);
        assert_eq!(x.anchor.cell, y.anchor.cell, "{} stays where it was", x.column);
    }
    assert!(again.unkept_content.is_empty());
    // The file's own slicer lists are no "Excel extension not modelled": that warning opens a message box.
    assert!(report.warnings.iter().all(|w| !w.contains("extension")), "{:?}", report.warnings);
}

#[test]
fn a_slicer_made_here_is_written_for_the_other_program() {
    let mut wb = Workbook::new();
    let sheet = wb.sheet_mut(0).unwrap();
    sheet.set_value(CellRef::new(0, 0), Value::text("Region"));
    sheet.set_value(CellRef::new(0, 1), Value::text("Amount"));
    for (i, (r, _, _, a)) in SALES.iter().enumerate() {
        sheet.set_value(CellRef::new(i as u32 + 1, 0), Value::text(*r));
        sheet.set_value(CellRef::new(i as u32 + 1, 1), Value::number(*a));
    }
    let range = RangeRef::parse("A1:B9").unwrap();
    sheet.tables.push(Table {
        id: 1,
        name: "Sales".into(),
        range,
        header_row: true,
        totals_row: false,
        columns: ["Region", "Amount"]
            .iter()
            .map(|n| TableColumn {
                name: (*n).into(),
                totals: TotalsFn::None,
                totals_label: None,
                formula: None,
                unique_name: None,
                query_field_id: None,
                xml: None,
            })
            .collect(),
        style: String::new(),
        banded_rows: true,
        banded_cols: false,
        first_col: false,
        last_col: false,
        filter_button: true,
        filter: vec![],
        table_type: None,
        connection_id: None,
        query_table: None,
    });
    sheet.slicers.push(Slicer {
        id: 90,
        table: "Sales".into(),
        column: "Region".into(),
        caption: "Region".into(),
        anchor: Anchor { cell: CellRef::new(2, 4), dx: 3.0, dy: 2.0, width: 150.0, height: 180.0, mode: AnchorMode::MoveOnly },
        selected: None,
        columns: 1,
        file: SlicerFile::default(),
    });
    let bytes = write_xlsx(&wb).unwrap();
    let (back, report) = read_xlsx(&bytes).unwrap();
    let s = &back.sheet(0).unwrap().slicers;
    assert_eq!(s.len(), 1, "{:?}", report.warnings);
    assert_eq!((s[0].table.as_str(), s[0].column.as_str()), ("Sales", "Region"));
    assert_eq!(s[0].anchor.cell, CellRef::new(2, 4));
    assert!(s[0].anchor.width > 100.0 && s[0].anchor.height > 100.0, "its size is kept: {:?}", s[0].anchor);
    assert!(!report.warnings.iter().any(|w| w.contains("slicer")), "{:?}", report.warnings);
    let names: Vec<&str> = back.names.iter().map(|n| n.name.as_str()).collect();
    assert!(names.is_empty(), "the cache name is a name of the file, not of the model: {names:?}");
}

#[test]
fn a_slicer_on_a_pivot_table_is_still_reported_as_lost() {
    let pivot_cache = r#"<data><tabular pivotCacheId="1"><items count="1"><i x="0" s="1"/></items></tabular></data>"#;
    let (wb, report) = read_xlsx(&excel_package(pivot_cache)).unwrap();
    assert_eq!(wb.sheet(0).unwrap().slicers.len(), 2, "the table slicers are kept");
    assert!(wb.unkept_content.iter().any(|w| w == "slicers"), "the one on a PivotTable is not: {:?}", wb.unkept_content);
    assert!(report.warnings.iter().any(|w| w.contains("slicer")), "{:?}", report.warnings);
}
