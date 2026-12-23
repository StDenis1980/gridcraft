//! `.xls` comments, pictures, conditional formats and the AutoFilter range: what `craft-xls`
//! reads is placed on the model sheet. The `craft-xls` records are built directly; its own
//! tests cover the record decoding.

use std::sync::Arc;

use craft_xls as x;
use gridcraft_model::{CfOperator, CfRule, PatternType, Workbook};

use crate::FunctionInfo;
use crate::xls::map_book;

fn open(sheet: x::Sheet) -> (Workbook, Vec<String>) {
    let book = x::Workbook { sheets: vec![x::Sheet { name: "Sheet1".into(), ..sheet }], ..x::Workbook::default() };
    let (wb, report) = map_book(book, &[], FunctionInfo::default()).unwrap();
    // The first warning is the overview of what a read covers.
    (wb, report.warnings.into_iter().skip(1).collect())
}

fn picture(mime: &'static str, anchor: x::ClientAnchor) -> x::Picture {
    x::Picture { anchor, data: Arc::new(vec![1, 2, 3]), mime }
}

#[test]
fn a_comment_lands_on_its_cell_with_author_text_and_visibility() {
    let note = x::Note { cell: x::CellRef::new(2, 1), author: "Ana".into(), text: "Check this".into(), visible: true, anchor: None };
    let (wb, _) = open(x::Sheet { notes: vec![note], ..x::Sheet::default() });
    let comments = &wb.sheets[0].comments;
    assert_eq!(comments.len(), 1);
    let c = comments.get(&gridcraft_core::CellRef::new(2, 1)).expect("comment on B3");
    assert_eq!((c.author.as_str(), c.text.as_str(), c.visible, c.threaded), ("Ana", "Check this", true, false));
}

#[test]
fn a_picture_spans_the_cells_it_was_anchored_to_and_a_wider_anchor_is_wider() {
    let narrow = x::ClientAnchor { col1: 1, row1: 1, col2: 2, row2: 3, ..x::ClientAnchor::default() };
    let wide = x::ClientAnchor { col2: 4, ..narrow };
    let (wb, warnings) = open(x::Sheet { pictures: vec![picture("image/png", narrow), picture("image/jpeg", wide)], ..x::Sheet::default() });
    let images = &wb.sheets[0].images;
    assert_eq!(images.len(), 2);
    assert_eq!((images[0].anchor.cell.row, images[0].anchor.cell.col), (1, 1));
    assert!(images[0].anchor.width > 0.0 && images[0].anchor.height > 0.0);
    assert!(images[1].anchor.width > images[0].anchor.width);
    assert_ne!(images[0].id, images[1].id);
    assert_eq!(images[0].data.as_slice(), &[1, 2, 3]);
    assert!(!warnings.iter().any(|w| w.contains("pictures")), "{warnings:?}");
}

#[test]
fn bitmap_and_metafile_pictures_are_kept_as_the_xlsx_reader_keeps_them() {
    let anchor = x::ClientAnchor { col2: 1, row2: 1, ..x::ClientAnchor::default() };
    let pictures = ["image/bmp", "image/x-emf", "image/x-wmf"].map(|m| picture(m, anchor)).to_vec();
    let (wb, warnings) = open(x::Sheet { pictures, ..x::Sheet::default() });
    let mimes: Vec<_> = wb.sheets[0].images.iter().map(|i| i.mime.as_str()).collect();
    assert_eq!(mimes, ["image/bmp", "image/x-emf", "image/x-wmf"]);
    assert!(!warnings.iter().any(|w| w.contains("pictures were skipped")), "{warnings:?}");
    // Metafiles are kept, and the person is told that their text is not drawn yet.
    assert!(warnings.iter().any(|w| w.contains("without their text")), "{warnings:?}");
    let (_, plain) = open(x::Sheet { pictures: vec![picture("image/bmp", anchor)], ..x::Sheet::default() });
    assert!(!plain.iter().any(|w| w.contains("without their text")), "{plain:?}");
}

fn shape(kind: x::ShapeKind, anchor: x::ClientAnchor) -> x::Shape {
    x::Shape {
        anchor,
        kind,
        text: String::new(),
        fill: x::Color::Auto,
        line: x::Color::Auto,
        filled: None,
        lined: None,
        line_width_pt: None,
        rotation: 0.0,
    }
}

#[test]
fn shapes_keep_their_kind_place_colours_outline_rotation_and_text() {
    use gridcraft_model::{Color, ShapeKind};
    let narrow = x::ClientAnchor { col1: 1, row1: 1, col2: 2, row2: 3, ..x::ClientAnchor::default() };
    let wide = x::ClientAnchor { col2: 5, ..narrow };
    let styled = x::Shape {
        text: "Total".into(),
        fill: x::Color::Rgb(0x112233),
        line: x::Color::Rgb(0x445566),
        filled: Some(true),
        lined: Some(false),
        line_width_pt: Some(2.0),
        rotation: 45.0,
        ..shape(x::ShapeKind::Ellipse, narrow)
    };
    let shapes = vec![styled, shape(x::ShapeKind::Arrow, wide), shape(x::ShapeKind::TextBox, narrow)];
    let (wb, warnings) = open(x::Sheet { shapes, ..x::Sheet::default() });
    let s = &wb.sheets[0].shapes;
    assert_eq!(s.iter().map(|s| s.kind).collect::<Vec<_>>(), [ShapeKind::Ellipse, ShapeKind::Arrow, ShapeKind::TextBox]);
    assert_eq!((s[0].anchor.cell.row, s[0].anchor.cell.col), (1, 1));
    assert!(s[1].anchor.width > s[0].anchor.width);
    assert_eq!((s[0].text.as_str(), s[0].fill, s[0].line, s[0].rotation), ("Total", Color::Rgb(0x112233), Color::Rgb(0x445566), 45.0));
    assert!(s[0].format.no_line && !s[0].format.no_fill);
    assert_eq!(s[0].format.line_width_pt, Some(2.0));
    assert_eq!(s[1].fill, Color::Auto);
    assert!(s.iter().map(|s| s.id).collect::<std::collections::HashSet<_>>().len() == 3, "ids are distinct");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn a_shape_and_a_picture_do_not_share_an_object_id() {
    let anchor = x::ClientAnchor { col2: 1, row2: 1, ..x::ClientAnchor::default() };
    let (wb, _) =
        open(x::Sheet { shapes: vec![shape(x::ShapeKind::Rectangle, anchor)], pictures: vec![picture("image/png", anchor)], ..x::Sheet::default() });
    assert_ne!(wb.sheets[0].shapes[0].id, wb.sheets[0].images[0].id);
}

#[test]
fn a_comment_box_is_placed_from_its_anchor_and_a_wider_anchor_is_wider() {
    let note = |anchor| x::Note { cell: x::CellRef::new(2, 1), author: String::new(), text: "n".into(), visible: false, anchor };
    let small = x::ClientAnchor { col1: 2, dx1: 512, row1: 1, dy1: 0, col2: 4, dx2: 0, row2: 5, dy2: 128 };
    let large = x::ClientAnchor { col2: 7, ..small };
    let (wb, _) = open(x::Sheet { notes: vec![note(Some(small))], ..x::Sheet::default() });
    let b = wb.sheets[0].comments[&gridcraft_core::CellRef::new(2, 1)].note_box.expect("box");
    // Relative to the comment's cell (row 2, column 1).
    assert_eq!((b.from.col, b.from.row, b.to.col, b.to.row), (1, -1, 3, 3));
    assert!(b.from.col_px > 0 && b.to.row_px > 0, "{b:?}");
    let (wb2, _) = open(x::Sheet { notes: vec![note(Some(large))], ..x::Sheet::default() });
    assert!(wb2.sheets[0].comments[&gridcraft_core::CellRef::new(2, 1)].note_box.unwrap().to.col > b.to.col);
    let (wb3, _) = open(x::Sheet { notes: vec![note(None)], ..x::Sheet::default() });
    assert!(wb3.sheets[0].comments[&gridcraft_core::CellRef::new(2, 1)].note_box.is_none());
}

#[test]
fn conditional_formats_keep_their_rule_their_format_and_their_order() {
    let rule = |formula: &str| x::ConditionalFormat {
        ranges: vec![x::Range::new(x::CellRef::new(0, 0), x::CellRef::new(9, 0))],
        rule: x::ConditionRule::CellIs { operator: x::Operator::Greater, formula1: formula.into(), formula2: None },
        format: x::DifferentialFormat {
            bold: Some(true),
            fill: Some(x::DxfFill { pattern: Some(x::Pattern::Solid), fg: None, bg: Some(x::Color::Rgb(0x00FF00)) }),
            ..x::DifferentialFormat::default()
        },
    };
    let expr =
        x::ConditionalFormat { rule: x::ConditionRule::Expression { formula: "A1<0".into() }, format: x::DifferentialFormat::default(), ..rule("0") };
    let (wb, warnings) = open(x::Sheet { conditional_formats: vec![rule("100"), expr], ..x::Sheet::default() });
    let cf = &wb.sheets[0].cond_formats;
    assert_eq!(cf.len(), 2);
    assert!(cf[0].priority < cf[1].priority);
    let CfRule::CellIs { op, a, style, .. } = &cf[0].rule else { panic!("cell-is rule expected") };
    assert_eq!((*op, a.as_str()), (CfOperator::Greater, "100"));
    assert!(style.font.bold);
    assert_eq!(style.fill.pattern, PatternType::Solid);
    assert!(matches!(&cf[1].rule, CfRule::Expression { formula, .. } if formula == "A1<0"));
    assert!(!warnings.iter().any(|w| w.contains("conditional")), "{warnings:?}");
}

#[test]
fn the_autofilter_range_is_kept() {
    let range = x::Range::new(x::CellRef::new(0, 0), x::CellRef::new(5, 2));
    let (wb, _) = open(x::Sheet { autofilter: Some(range), ..x::Sheet::default() });
    let af = wb.sheets[0].autofilter.as_ref().expect("autofilter");
    assert_eq!((af.range.start.row, af.range.end.row, af.range.end.col), (0, 5, 2));
}
