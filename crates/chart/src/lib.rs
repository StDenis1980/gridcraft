//! GridCraft charts (layer L3, toolkit-free).
//!
//! - [`resolve`] pulls series names, categories and values out of a workbook,
//! - [`render`] lays a chart out into a list of drawing primitives ([`Prim`]) that any UI
//!   toolkit (or the built-in [`rasterize`]) can paint,
//! - [`render_sparkline`] draws in-cell sparklines and [`render_sparkline_vector`] keeps individual bars for vector export,
//! - [`rasterize`] turns primitives into RGBA pixels for PNG export and tests.
//!
//! The look (palette, greys, spacing) is GridCraft's own design.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod axis;
mod raster;
mod render;
mod resolve;
mod sparkline;
mod trend;

#[cfg(test)]
mod tests;

pub use gridcraft_model::{Chart, ChartKind, LegendPos, SparklineKind, Trendline, TrendlineKind};
use serde::{Deserialize, Serialize};

pub use axis::{Scale, apply_scaling, format_number, nice_scale};
pub use raster::rasterize;
pub use render::{ChartLabels, Swatch, legend_entries, legend_entries_with, render, render_with_labels, supports_trendline};
pub use resolve::{
    default_palette, formula_is_volatile, formula_is_volatile_with, has_volatile_name, has_volatile_series, has_volatile_series_with, resolve,
    series_color, series_name,
};
pub use sparkline::{render_sparkline, render_sparkline_vector};

/// Straight (non-premultiplied) RGBA colour.
pub type Rgba = [u8; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// A drawing primitive in chart coordinates (origin top-left, y down, units = points/pixels).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Prim {
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
        radius: f32,
    },
    Line {
        pts: Vec<[f32; 2]>,
        color: Rgba,
        width: f32,
        dash: bool,
    },
    Polygon {
        pts: Vec<[f32; 2]>,
        fill: Rgba,
        stroke: Option<(Rgba, f32)>,
    },
    /// Pie/doughnut sector: centre, radii, angles in radians (0 = 12 o'clock, clockwise).
    Wedge {
        cx: f32,
        cy: f32,
        r_outer: f32,
        r_inner: f32,
        a0: f32,
        a1: f32,
        fill: Rgba,
        stroke: Option<(Rgba, f32)>,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Rgba>,
        stroke: Option<(Rgba, f32)>,
    },
    /// Text anchored at `(x, y)` per `align`/`valign`, rotated by `rotation` radians about the anchor.
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        color: Rgba,
        bold: bool,
        align: HAlign,
        valign: VAlign,
        rotation: f32,
    },
}

/// Measures text width (the UI passes real font metrics; tests use a fixed-width approximation).
pub trait Measure {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32;

    /// Screen renderers can combine marks within one pixel. Vector output keeps each
    /// mark in source order so that zooming in reveals the original geometry.
    fn merge_subpixel_marks(&self) -> bool {
        true
    }

    /// Physical pixels per chart unit, as the output is painted (zoom times screen scale). Marks
    /// are merged only when they are closer than one of these pixels.
    fn pixels_per_unit(&self) -> f32 {
        1.0
    }
}

/// Fixed-width approximation: `0.55 × size` per character (bold 10% wider).
#[derive(Clone, Copy, Debug, Default)]
pub struct ApproxMeasure;

impl Measure for ApproxMeasure {
    fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        let n = text.chars().count() as f32;
        n * 0.55 * size * if bold { 1.1 } else { 1.0 }
    }
}

/// Resolved data: series names, categories and values pulled from the workbook.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartData {
    pub categories: Vec<String>,
    /// Outer levels of a multi-level category axis (a category range two columns wide beside a
    /// column of values: year beside month), nearest the labels first. One entry per category,
    /// non-empty where a group starts: `["2023", "", "", "2024", "", ""]`.
    #[serde(default)]
    pub category_levels: Vec<Vec<String>>,
    pub series: Vec<SeriesData>,
    /// Workbook-theme colours for the points of pie-like charts, repeating (point `j` uses entry `j % len`); empty uses the default theme.
    #[serde(default)]
    pub palette: Vec<Rgba>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeriesData {
    pub name: String,
    pub values: Vec<Option<f64>>,
    /// Numeric X values (scatter, bubble).
    pub x: Option<Vec<Option<f64>>>,
    /// Bubble sizes.
    pub sizes: Option<Vec<Option<f64>>>,
    pub color: Rgba,
    /// The kind this series is drawn as. `resolve` sets it from `Chart::series_kind`. `render`
    /// reads it for every series of a vertical cartesian or scatter chart, so a hand-built
    /// `ChartData` sets it too (`SeriesData::default()` gives `ColumnClustered`).
    pub kind: ChartKind,
    /// Plotted against the secondary (right) value axis.
    pub secondary: bool,
    /// Draw line segments as a smoothed (spline) curve.
    pub smooth: bool,
    /// Trendlines to fit and draw over this series.
    pub trendlines: Vec<TrendlineData>,
    /// Number format code of the source values ("General" by default).
    pub number_format: String,
    /// Number format typed for the data labels; `None` labels with `number_format`.
    #[serde(default)]
    pub label_number_format: Option<String>,
    /// Error bars to draw, already resolved to a distance for every point.
    #[serde(default)]
    pub error_bars: Vec<ErrorBarData>,
    /// Fills of single points (index, colour) that differ from the series colour.
    #[serde(default)]
    pub point_colors: Vec<(usize, Rgba)>,
    /// Width and dash of the series' line.
    pub line: gridcraft_model::SeriesLine,
    /// Marker shape and size of the series.
    pub marker: gridcraft_model::SeriesMarker,
}

/// Error bars of a series with each point's reach computed (0 where a side is off or a custom
/// value is missing), so drawing needs no workbook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ErrorBarData {
    /// Along X (scatter and bubble charts) rather than along the values.
    pub x: bool,
    pub plus: Vec<f64>,
    pub minus: Vec<f64>,
    pub end_cap: bool,
    pub color: Rgba,
}

/// A trendline to draw: the model settings with the line colour resolved against the theme.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrendlineData {
    pub spec: Trendline,
    pub color: Rgba,
}

impl SeriesData {
    /// The colour point `j` is drawn in when it has a fill of its own.
    pub fn point_color_override(&self, j: usize) -> Option<Rgba> {
        self.point_colors.iter().find(|(i, _)| *i == j).map(|(_, c)| *c)
    }
}

impl Default for SeriesData {
    fn default() -> Self {
        SeriesData {
            name: String::new(),
            values: vec![],
            x: None,
            sizes: None,
            color: [0x15, 0x60, 0x82, 0xFF],
            kind: ChartKind::ColumnClustered,
            secondary: false,
            smooth: false,
            trendlines: vec![],
            number_format: "General".into(),
            label_number_format: None,
            error_bars: vec![],
            point_colors: vec![],
            line: Default::default(),
            marker: Default::default(),
        }
    }
}
