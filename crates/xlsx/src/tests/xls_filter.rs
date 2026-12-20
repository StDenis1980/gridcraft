//! An `.xls` sheet in filter mode: the rows its filter hid count as filtered out.

use crate::read_xls;

const BOF: u16 = 0x0809;
const FILTER_MODE: u16 = 0x009B;
const ROW: u16 = 0x0208;

/// The workbook stream of a one-sheet `.xls` (numbers in A1:A3), with a ROW record hiding the
/// third row and, when `filter_mode`, a FilterMode record in the sheet.
fn xls(filter_mode: bool) -> Vec<u8> {
    let rows = vec![vec!["1".to_string()], vec!["2".to_string()], vec!["3".to_string()]];
    let file = craft_xls::testing::workbook(&[("Data", rows)]).unwrap();
    let stream = craft_cfb::CompoundFile::open(&file).unwrap().read_path("Workbook").unwrap();
    // Records of the sheet substream: after its BOF (the second one) go the ROW record, and
    // before its EOF (the last record) the FilterMode record. Neither moves a BOUNDSHEET offset
    // the sheet's own BOF is at.
    let mut out = Vec::new();
    let (mut at, mut bofs) = (0, 0);
    while at + 4 <= stream.len() {
        let id = u16::from_le_bytes([stream[at], stream[at + 1]]);
        let len = usize::from(u16::from_le_bytes([stream[at + 2], stream[at + 3]]));
        let end = at + 4 + len;
        if end + 4 > stream.len() && bofs == 2 && filter_mode {
            out.extend_from_slice(&FILTER_MODE.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        }
        out.extend_from_slice(&stream[at..end]);
        if id == BOF {
            bofs += 1;
            if bofs == 2 {
                let mut row = Vec::new();
                for v in [2u16, 0, 1, 255, 0, 0, 0x0020, 0] {
                    row.extend_from_slice(&v.to_le_bytes());
                }
                out.extend_from_slice(&ROW.to_le_bytes());
                out.extend_from_slice(&(row.len() as u16).to_le_bytes());
                out.extend_from_slice(&row);
            }
        }
        at = end;
    }
    craft_xls::testing::compound("Workbook", &out).unwrap()
}

#[test]
fn rows_hidden_under_a_filter_are_filtered_out() {
    let (wb, _) = read_xls(&xls(false)).unwrap();
    let sh = wb.sheet(0).unwrap();
    assert!(sh.is_row_hidden(2), "the ROW record hides the third row");
    assert!(!sh.filter_mode && !sh.is_row_filtered(2), "hidden by hand without the record");
    let (wb, _) = read_xls(&xls(true)).unwrap();
    let sh = wb.sheet(0).unwrap();
    assert!(sh.filter_mode && sh.is_row_filtered(2));
    assert!(!sh.is_row_filtered(1), "a visible row is not filtered out");
}
