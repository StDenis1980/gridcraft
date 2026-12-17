//! Thai, Devanagari and CJK text reaches exported PDFs in an embedded font when the machine has
//! one with those glyphs; without one the text keeps the non-embedded CID font. Each case skips
//! when no installed font draws its text.

use gridcraft_pdf::Font;
use serde_json::json;

fn find(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn export(text: &str) -> Vec<u8> {
    let mut s = gridcraft_engine::Session::new();
    s.new_workbook();
    s.execute("cell.set", json!({"cell": "A1", "input": text})).unwrap();
    let out = s.execute("file.exportPdf", json!({})).unwrap();
    gridcraft_engine::io::base64_decode(out["base64"].as_str().unwrap()).unwrap()
}

#[test]
fn other_scripts_are_embedded_when_a_font_has_them() {
    // One sample character per script, and its code in the ToUnicode map.
    for (name, text, c, code) in [
        ("Thai", "สวัสดี", 'ส', b"<0E2A>".as_slice()),
        ("Devanagari", "नमस्ते", 'न', b"<0928>".as_slice()),
        ("Japanese", "こんにちは", 'こ', b"<3053>".as_slice()),
        ("Korean", "안녕하세요", '안', b"<C548>".as_slice()),
    ] {
        let pdf = export(text);
        if !gridcraft_pdf::can_draw(Font::Helvetica, c) {
            eprintln!("no system font with {name}; skipped");
            continue;
        }
        assert!(find(&pdf, b"/FontFile2") && find(&pdf, code), "{name} text is embedded");
    }
}
