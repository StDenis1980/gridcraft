//! Exact-match lookups (VLOOKUP, HLOOKUP, MATCH) over a block of constants, answered from a hashed
//! index the host keeps for the pass instead of materialising and scanning the block per formula.
//! Whatever this can't answer exactly as the library function does goes to that function.

use super::{Area, CellError, Ev, Evaluator, Expr, MAX_CELLS, Value, err};
use gridcraft_core::{CellRef, RangeRef};

/// An exact-match argument written as a constant: FALSE or 0.
fn exact_literal(e: Option<&Expr>) -> bool {
    matches!(e, Some(Expr::Bool(false))) || matches!(e, Some(Expr::Number(n)) if *n == 0.0)
}

impl Evaluator<'_> {
    /// `None`: this call is for the library function.
    pub(super) fn exact_lookup(&mut self, name: &str, args: &[Expr]) -> Option<Ev> {
        let vertical = name != "HLOOKUP";
        let wanted = if name == "MATCH" { 3 } else { 4 };
        if args.len() != wanted || !exact_literal(args.last()) || !matches!(args[1], Expr::Ref(_) | Expr::Struct(_) | Expr::Name(_)) {
            return None;
        }
        let Ev::R(areas) = self.eval(&args[1]) else { return None };
        let [area] = areas.as_slice() else { return None };
        let area: Area = *area;
        let block = self.read_range(&area);
        if u64::from(block.height()) * u64::from(block.width()) > MAX_CELLS {
            return None;
        }
        // The vector searched: MATCH takes a single row or column, the others the first of the table.
        let line = if name == "MATCH" {
            if block.height() != 1 && block.width() != 1 {
                return None;
            }
            block
        } else if vertical {
            RangeRef::new(block.start, CellRef::new(block.end.row, block.start.col))
        } else {
            RangeRef::new(block.start, CellRef::new(block.start.row, block.end.col))
        };
        let index = self.host.exact_index(area.sheet, line)?;
        let needle = match self.value(&args[0]) {
            Value::Array(_) => return None,
            Value::Error(e) => return Some(err(e)),
            Value::Empty => Value::Number(0.0),
            v => v,
        };
        if name == "MATCH" {
            return Some(match index.first_match(&needle, true) {
                Some(p) => Ev::V(Value::Number((p + 1) as f64)),
                None => err(CellError::NA),
            });
        }
        let Value::Number(n) = self.value(&args[2]) else { return None };
        // NaN too: it would pass `n < 1.0` and become index 0.
        if n.is_nan() || n < 1.0 {
            return Some(err(CellError::Value));
        }
        let idx = (n.trunc() as u64 - 1) as u32;
        let across = if vertical { block.width() } else { block.height() };
        if u64::from(idx) >= u64::from(across) {
            return Some(err(CellError::Ref));
        }
        let Some(p) = index.first_match(&needle, true) else { return Some(err(CellError::NA)) };
        let cell = if vertical {
            CellRef::new(block.start.row + p as u32, block.start.col + idx)
        } else {
            CellRef::new(block.start.row + idx, block.start.col + p as u32)
        };
        Some(Ev::V(self.host.cell_value(area.sheet, cell)))
    }
}
