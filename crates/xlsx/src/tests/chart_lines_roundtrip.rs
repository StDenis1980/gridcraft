//! High-low, drop, up/down and series lines of a chart survive a save and reopen.

use gridcraft_model::{Anchor, Chart, ChartKind, ChartLines, LegendPos, Series, Sheet, Workbook};
use std::sync::Arc;

use crate::{read_xlsx, write_xlsx};

fn chart(id: u32, kind: ChartKind, lines: ChartLines) -> Chart {
    let series = |col: &str| Series {
        name: None,
        categories: Some("Data!$A$2:$A$5".into()),
        values: format!("Data!${col}$2:${col}$5"),
        bubble_sizes: None,
        color: None,
        secondary: false,
        kind: None,
        quartiles: Default::default(),
        smooth: false,
        trendlines: Vec::new(),
        label_number_format: None,
        number_format: None,
        innermost_categories: false,
        error_bars: Default::default(),
        point_colors: Default::default(),
        line: Default::default(),
        marker: Default::default(),
    };
    Chart {
        id,
        kind,
        anchor: Anchor { cell: gridcraft_core::CellRef::new(0, 3), width: 480.0, height: 300.0, ..Anchor::default() },
        title: None,
        series: vec![series("B"), series("C")],
        legend: LegendPos::Bottom,
        data_labels: false,
        data_table: None,
        gridlines: true,
        style: 2,
        hole_size: 75,
        first_slice_angle: 0,
        x_title: None,
        y_title: None,
        source: None,
        by_rows: false,
        pivot: None,
        axis_number_formats: Default::default(),
        axis_scaling: Default::default(),
        pivot_label_formats: Vec::new(),
        chart_lines: lines,
        label_parts: Default::default(),
    }
}

#[test]
fn the_extra_lines_of_a_chart_are_kept() {
    let all = ChartLines { high_low: true, drop: true, up_down_bars: true, series: false };
    let stacked = ChartLines { series: true, ..ChartLines::default() };
    let drop_only = ChartLines { drop: true, ..ChartLines::default() };
    let mut s = Sheet::new("Data");
    s.charts = vec![
        chart(1, ChartKind::Line, all),
        chart(2, ChartKind::ColumnStacked, stacked),
        chart(3, ChartKind::Area, drop_only),
        chart(4, ChartKind::Line, ChartLines::default()),
    ];
    let wb = Workbook { sheets: vec![Arc::new(s)], ..Default::default() };
    let (back, _) = read_xlsx(&write_xlsx(&wb).unwrap()).unwrap();
    let charts = &back.sheets[0].charts;
    assert_eq!(charts.len(), 4);
    assert_eq!(charts[0].chart_lines, all);
    assert_eq!(charts[1].chart_lines, stacked);
    assert_eq!(charts[2].chart_lines, drop_only);
    assert_eq!(charts[3].chart_lines, ChartLines::default(), "a chart without them stays without them");
}

#[test]
fn the_width_and_dash_of_a_series_line_are_kept() {
    use gridcraft_model::{Color, LineDash, SeriesLine};
    let mut c = chart(1, ChartKind::Line, ChartLines::default());
    for (i, s) in c.series.iter_mut().enumerate() {
        s.color = Some(Color::Rgb(0x336699 + i as u32));
    }
    c.series[0].line = SeriesLine { width: Some(4.5), dash: LineDash::LgDash };
    c.series[1].color = None;
    c.series[1].line = SeriesLine { width: Some(1.0), dash: LineDash::SysDot };
    let mut sheet = Sheet::new("Data");
    sheet.charts = vec![c];
    let wb = Workbook { sheets: vec![Arc::new(sheet)], ..Default::default() };
    let (back, _) = read_xlsx(&write_xlsx(&wb).unwrap()).unwrap();
    let series = &back.sheets[0].charts[0].series;
    assert_eq!(series[0].line.dash, LineDash::LgDash);
    assert!((series[0].line.width.unwrap() - 4.5).abs() < 0.01);
    assert_eq!(series[1].line.dash, LineDash::SysDot, "a styled line without a colour of its own is kept");
    assert!(series[1].color.is_none(), "and its colour stays automatic");
}

#[test]
fn a_series_marker_of_its_own_is_kept_and_the_charts_default_is_not_taken_for_one() {
    use gridcraft_model::{MarkerSymbol, SeriesMarker};
    let mut c = chart(1, ChartKind::Line, ChartLines::default());
    c.series[0].marker = SeriesMarker { symbol: Some(MarkerSymbol::Triangle), size: Some(9) };
    let mut sheet = Sheet::new("Data");
    sheet.charts = vec![c];
    let wb = Workbook { sheets: vec![Arc::new(sheet)], ..Default::default() };
    let (back, _) = read_xlsx(&write_xlsx(&wb).unwrap()).unwrap();
    let series = &back.sheets[0].charts[0].series;
    assert_eq!(series[0].marker, SeriesMarker { symbol: Some(MarkerSymbol::Triangle), size: Some(9) });
    assert_eq!(series[1].marker, SeriesMarker::default(), "the `none` the writer adds to plain lines is not an override");
}

#[test]
fn what_the_data_labels_show_is_kept() {
    use gridcraft_model::DataLabelParts;
    let parts = DataLabelParts { value: false, category: true, series: false, percent: true };
    let mut pie = chart(1, ChartKind::Pie, ChartLines::default());
    pie.data_labels = true;
    pie.label_parts = parts;
    let mut plain = chart(2, ChartKind::Line, ChartLines::default());
    plain.data_labels = true;
    let mut sheet = Sheet::new("Data");
    sheet.charts = vec![pie, plain];
    let wb = Workbook { sheets: vec![Arc::new(sheet)], ..Default::default() };
    let (back, _) = read_xlsx(&write_xlsx(&wb).unwrap()).unwrap();
    let charts = &back.sheets[0].charts;
    assert!(charts[0].data_labels);
    assert_eq!(charts[0].label_parts, parts);
    assert_eq!(charts[1].label_parts, DataLabelParts::default(), "value-only labels stay value-only");
}
