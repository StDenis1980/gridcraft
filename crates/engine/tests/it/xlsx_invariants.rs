//! Saved .xlsx packages keep the structural rules that Excel checks when it opens a file, and
//! that it answers with "We found a problem with some content… repair?" when they are broken
//! (ECMA-376 Part 1: counts that match their children, indexes inside their tables, ascending
//! rows and cells, non-overlapping merges, unique names, and every relationship target present).
//! The seeds are the sample workbooks and the Tinta templates, which together use charts, tables,
//! validation, conditional formats and merged cells. This is a static check against the written
//! rules; it does not replace opening a file in Excel.

use std::collections::HashSet;
use std::io::{Cursor, Read};

use gridcraft_engine::io::save_bytes;
use gridcraft_engine::{sample, tinta_templates};

/// The start tags of `xml` in order: the name and the attributes (values still escaped).
fn tags(xml: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        let end = rest.find('>').unwrap_or(rest.len());
        let body = &rest[..end];
        rest = &rest[end.min(rest.len())..];
        if body.starts_with('/') || body.starts_with('?') || body.starts_with('!') {
            continue;
        }
        let body = body.trim_end_matches('/');
        let name_end = body.find(char::is_whitespace).unwrap_or(body.len());
        let mut attrs = Vec::new();
        let mut a = &body[name_end..];
        while let Some(eq) = a.find('=') {
            let key = a[..eq].trim().to_string();
            let after = &a[eq + 1..];
            let quote = after.chars().next().unwrap_or('"');
            let close = after[1..].find(quote).map_or(after.len(), |c| c + 1);
            attrs.push((key, after[1..close].to_string()));
            a = &after[(close + 1).min(after.len())..];
        }
        out.push((body[..name_end].to_string(), attrs));
    }
    out
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// The text between `<name…>` and `</name>`, the first time it appears.
fn section<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<{name}>")).or_else(|| xml.find(&format!("<{name} ")))?;
    let end = xml[start..].find(&format!("</{name}>"))? + start;
    Some(&xml[start..end])
}

fn col_number(letters: &str) -> u32 {
    letters.bytes().fold(0, |n, b| n * 26 + u32::from(b - b'A' + 1))
}

/// `B12` as (column, row).
fn split_ref(r: &str) -> Option<(u32, u32)> {
    let i = r.find(|c: char| c.is_ascii_digit())?;
    Some((col_number(&r[..i]), r[i..].parse().ok()?))
}

fn range_of(r: &str) -> Option<(u32, u32, u32, u32)> {
    let (a, b) = r.split_once(':').unwrap_or((r, r));
    let (c0, r0) = split_ref(a)?;
    let (c1, r1) = split_ref(b)?;
    Some((c0, r0, c1, r1))
}

struct Package {
    parts: Vec<(String, String)>,
}

impl Package {
    fn read(bytes: &[u8]) -> Package {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip package");
        let mut parts = Vec::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).expect("an entry");
            let name = f.name().expect("a name").to_string();
            let mut data = Vec::new();
            f.read_to_end(&mut data).expect("readable");
            parts.push((name, String::from_utf8_lossy(&data).into_owned()));
        }
        Package { parts }
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.parts.iter().find(|(n, _)| n == name).map(|(_, d)| d.as_str())
    }
    fn names(&self, prefix: &str) -> Vec<&str> {
        self.parts.iter().map(|(n, _)| n.as_str()).filter(|n| n.starts_with(prefix) && n.ends_with(".xml")).collect()
    }
}

fn check_styles(pkg: &Package, problems: &mut Vec<String>) -> (usize, usize) {
    let Some(styles) = pkg.get("xl/styles.xml") else {
        problems.push("no xl/styles.xml".into());
        return (0, 0);
    };
    let mut counts = std::collections::HashMap::new();
    for (container, child) in [
        ("numFmts", "numFmt"),
        ("fonts", "font"),
        ("fills", "fill"),
        ("borders", "border"),
        ("cellStyleXfs", "xf"),
        ("cellXfs", "xf"),
        ("cellStyles", "cellStyle"),
        ("dxfs", "dxf"),
    ] {
        let Some(sec) = section(styles, container) else { continue };
        let head = sec.split('>').next().unwrap_or("");
        let declared: Option<usize> = tags(&format!("{head}>")).first().and_then(|(_, a)| attr(a, "count")).and_then(|c| c.parse().ok());
        // Children are the start tags of that name at nesting depth one: count those that are not inside another child of the same kind.
        let n = tags(sec).iter().skip(1).filter(|(name, _)| name == child).count();
        if let Some(d) = declared
            && d != n
        {
            problems.push(format!("styles: <{container} count={d}> holds {n} <{child}>"));
        }
        counts.insert(container, n);
    }
    let get = |k: &str| counts.get(k).copied().unwrap_or(0);
    if let Some(sec) = section(styles, "cellXfs") {
        for (name, a) in tags(sec) {
            if name != "xf" {
                continue;
            }
            for (key, limit) in [("fontId", "fonts"), ("fillId", "fills"), ("borderId", "borders")] {
                if let Some(v) = attr(&a, key).and_then(|v| v.parse::<usize>().ok())
                    && v >= get(limit)
                {
                    problems.push(format!("styles: a cell format has {key}={v} but there are {} {limit}", get(limit)));
                }
            }
        }
    }
    (get("cellXfs"), get("dxfs"))
}

fn check_workbook(pkg: &Package, problems: &mut Vec<String>) {
    let Some(wb) = pkg.get("xl/workbook.xml") else {
        problems.push("no xl/workbook.xml".into());
        return;
    };
    let (mut names, mut ids) = (HashSet::new(), HashSet::new());
    for (name, a) in tags(wb) {
        if name == "sheet" {
            let n = attr(&a, "name").unwrap_or("");
            let decoded = n.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
            if decoded.is_empty() || decoded.chars().count() > 31 || decoded.contains(['[', ']', ':', '*', '?', '/', '\\']) {
                problems.push(format!("workbook: sheet name `{decoded}` is not allowed"));
            }
            if decoded.starts_with('\'') || decoded.ends_with('\'') {
                problems.push(format!("workbook: sheet name `{decoded}` starts or ends with an apostrophe"));
            }
            if !names.insert(decoded.to_lowercase()) {
                problems.push(format!("workbook: two sheets are named `{decoded}`"));
            }
            if !ids.insert(attr(&a, "sheetId").unwrap_or("").to_string()) {
                problems.push("workbook: a sheetId is used twice".into());
            }
        }
    }
    let mut defined = HashSet::new();
    for (name, a) in tags(wb) {
        if name == "definedName" {
            let key = (attr(&a, "name").unwrap_or("").to_lowercase(), attr(&a, "localSheetId").unwrap_or("").to_string());
            if !defined.insert(key.clone()) {
                problems.push(format!("workbook: defined name `{}` is declared twice", key.0));
            }
        }
    }
}

fn check_sheet(part: &str, xml: &str, cell_formats: usize, dxfs: usize, strings: usize, problems: &mut Vec<String>) {
    let mut last_row = 0u32;
    let mut row = 0u32;
    let mut last_col = 0u32;
    let (mut merges, mut declared_merges) = (Vec::new(), None);
    for (name, a) in tags(xml) {
        match name.as_str() {
            "row" => {
                let r: u32 = attr(&a, "r").and_then(|r| r.parse().ok()).unwrap_or(0);
                if r <= last_row {
                    problems.push(format!("{part}: row {r} does not follow row {last_row}"));
                }
                (last_row, row, last_col) = (r, r, 0);
            }
            "c" => {
                if let Some((col, r)) = attr(&a, "r").and_then(split_ref) {
                    if r != row {
                        problems.push(format!("{part}: cell {} sits in row {row}", attr(&a, "r").unwrap_or("")));
                    }
                    if col <= last_col {
                        problems.push(format!("{part}: cell {} is not right of the one before it", attr(&a, "r").unwrap_or("")));
                    }
                    last_col = col;
                }
                if let Some(s) = attr(&a, "s").and_then(|s| s.parse::<usize>().ok())
                    && s >= cell_formats
                {
                    problems.push(format!("{part}: a cell uses format {s} of {cell_formats}"));
                }
            }
            "mergeCells" => declared_merges = attr(&a, "count").and_then(|c| c.parse::<usize>().ok()),
            "mergeCell" => {
                if let Some(r) = attr(&a, "ref").and_then(range_of) {
                    merges.push(r);
                }
            }
            "cfRule" => {
                if let Some(d) = attr(&a, "dxfId").and_then(|d| d.parse::<usize>().ok())
                    && d >= dxfs
                {
                    problems.push(format!("{part}: a conditional format uses dxf {d} of {dxfs}"));
                }
            }
            "col" => {
                let (min, max): (u32, u32) =
                    (attr(&a, "min").and_then(|v| v.parse().ok()).unwrap_or(0), attr(&a, "max").and_then(|v| v.parse().ok()).unwrap_or(0));
                if min == 0 || max < min {
                    problems.push(format!("{part}: a column range {min}-{max} is not valid"));
                }
            }
            _ => {}
        }
    }
    if let Some(d) = declared_merges
        && d != merges.len()
    {
        problems.push(format!("{part}: mergeCells count={d} holds {}", merges.len()));
    }
    for (i, a) in merges.iter().enumerate() {
        for b in &merges[i + 1..] {
            if a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3 {
                problems.push(format!("{part}: two merged ranges overlap"));
            }
        }
    }
    // Shared-string cells: index inside the table.
    let mut rest = xml;
    while let Some(i) = rest.find("t=\"s\"") {
        rest = &rest[i..];
        if let Some(v) = rest.find("<v>").and_then(|v| rest[v + 3..].split('<').next()).and_then(|v| v.parse::<usize>().ok())
            && v >= strings
        {
            problems.push(format!("{part}: a cell names shared string {v} of {strings}"));
        }
        rest = &rest[5..];
    }
    // Data validation formulas are limited to 255 characters.
    for piece in xml.split("<formula1>").skip(1) {
        let text = piece.split("</formula1>").next().unwrap_or("");
        let decoded = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
        if decoded.chars().count() > 255 {
            problems.push(format!("{part}: a validation formula is {} characters long", decoded.chars().count()));
        }
    }
}

fn check_tables(pkg: &Package, problems: &mut Vec<String>) {
    let (mut names, mut ids) = (HashSet::new(), HashSet::new());
    for part in pkg.names("xl/tables/") {
        let xml = pkg.get(part).unwrap_or("");
        let all = tags(xml);
        if let Some((_, a)) = all.first() {
            if !names.insert(attr(a, "name").unwrap_or("").to_lowercase()) {
                problems.push(format!("{part}: a table name is used twice"));
            }
            if !ids.insert(attr(a, "id").unwrap_or("").to_string()) {
                problems.push(format!("{part}: a table id is used twice"));
            }
        }
        let mut columns = HashSet::new();
        let mut declared = None;
        let mut found = 0usize;
        for (name, a) in &all {
            if name == "tableColumns" {
                declared = attr(a, "count").and_then(|c| c.parse::<usize>().ok());
            }
            if name == "tableColumn" {
                found += 1;
                if !columns.insert(attr(a, "name").unwrap_or("").to_lowercase()) {
                    problems.push(format!("{part}: two columns are named the same"));
                }
            }
        }
        if declared.is_some_and(|d| d != found) {
            problems.push(format!("{part}: tableColumns count does not match its columns"));
        }
    }
}

fn check_relationships(pkg: &Package, problems: &mut Vec<String>) {
    let content_types = pkg.get("[Content_Types].xml").unwrap_or("");
    let ct = tags(content_types);
    let defaults: HashSet<String> =
        ct.iter().filter(|(n, _)| n == "Default").filter_map(|(_, a)| attr(a, "Extension").map(str::to_lowercase)).collect();
    let overrides: HashSet<String> =
        ct.iter().filter(|(n, _)| n == "Override").filter_map(|(_, a)| attr(a, "PartName").map(str::to_string)).collect();
    for (name, _) in &pkg.parts {
        if name == "[Content_Types].xml" || name.ends_with('/') {
            continue;
        }
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
        if !overrides.contains(&format!("/{name}")) && !defaults.contains(&ext) {
            problems.push(format!("{name} has no content type"));
        }
    }
    for (name, data) in &pkg.parts {
        if !name.ends_with(".rels") {
            continue;
        }
        let dir = name.trim_end_matches(".rels").rsplit_once("_rels/").map_or("", |(d, _)| d).to_string();
        for (tag, a) in tags(data) {
            if tag != "Relationship" || attr(&a, "TargetMode") == Some("External") {
                continue;
            }
            let target = attr(&a, "Target").unwrap_or("");
            let path = if let Some(abs) = target.strip_prefix('/') {
                abs.to_string()
            } else {
                let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
                for seg in target.split('/') {
                    match seg {
                        ".." => {
                            parts.pop();
                        }
                        "." | "" => {}
                        s => parts.push(s),
                    }
                }
                parts.join("/")
            };
            if pkg.get(&path).is_none() {
                problems.push(format!("{name}: target {path} is missing"));
            }
        }
    }
}

#[test]
fn saved_workbooks_keep_the_structure_excel_checks_on_open() {
    let mut seeds: Vec<(String, gridcraft_engine::model::Workbook)> =
        ["sales", "budget", "grades"].iter().filter_map(|n| sample::build(n).map(|wb| (format!("sample {n}"), wb))).collect();
    for (id, _, _) in tinta_templates::TEMPLATES {
        if let Some(wb) = tinta_templates::build(id) {
            seeds.push((format!("template {id}"), wb));
        }
    }
    assert!(seeds.len() >= 5, "the seeds are there");
    let mut all = Vec::new();
    for (what, wb) in &seeds {
        let bytes = save_bytes(wb, "seed.xlsx").expect("saves");
        let pkg = Package::read(&bytes);
        let mut problems = Vec::new();
        let (formats, dxfs) = check_styles(&pkg, &mut problems);
        check_workbook(&pkg, &mut problems);
        let strings = pkg.get("xl/sharedStrings.xml").map(|s| tags(s).iter().filter(|(n, _)| n == "si").count()).unwrap_or(0);
        if let Some(sst) = pkg.get("xl/sharedStrings.xml")
            && let Some((_, a)) = tags(sst).first()
            && attr(a, "uniqueCount").and_then(|c| c.parse::<usize>().ok()).is_some_and(|c| c != strings)
        {
            problems.push("sharedStrings: uniqueCount does not match the strings".into());
        }
        for part in pkg.names("xl/worksheets/") {
            check_sheet(part, pkg.get(part).unwrap_or(""), formats, dxfs, strings, &mut problems);
        }
        check_tables(&pkg, &mut problems);
        check_relationships(&pkg, &mut problems);
        all.extend(problems.into_iter().map(|p| format!("{what}: {p}")));
    }
    assert!(all.is_empty(), "{} structural problem(s):\n{}", all.len(), all.join("\n"));
}

/// The checker itself: broken sheet XML is reported, so a clean run above means something.
#[test]
fn the_checker_reports_broken_sheet_xml() {
    let xml = r#"<worksheet><sheetData><row r="2"><c r="B2" s="9"/><c r="A2"/></row><row r="1"><c r="A1" t="s"><v>7</v></c></row></sheetData><mergeCells count="3"><mergeCell ref="A1:B2"/><mergeCell ref="B2:C3"/></mergeCells></worksheet>"#;
    let mut problems = Vec::new();
    check_sheet("sheet", xml, 2, 0, 1, &mut problems);
    let text = problems.join("\n");
    for expected in ["does not follow row", "not right of", "uses format 9", "shared string 7", "mergeCells count=3", "overlap"] {
        assert!(text.contains(expected), "`{expected}` was not reported:\n{text}");
    }
}

/// Workbooks opened from other files and saved again keep the same rules. Point
/// `GRIDCRAFT_INVARIANTS_DIR` at a folder of .xls/.xlsx files; without it the test has nothing to do.
#[test]
fn files_opened_from_a_folder_and_saved_again_keep_the_structure() {
    let Some(dir) = std::env::var_os("GRIDCRAFT_INVARIANTS_DIR") else { return };
    let mut all = Vec::new();
    let mut seen = 0;
    let mut entries: Vec<_> = std::fs::read_dir(dir).expect("folder").flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if !(name.ends_with(".xls") || name.ends_with(".xlsx")) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok((wb, _)) = gridcraft_engine::io::open_bytes(&name, &bytes) else { continue };
        let Ok(saved) = save_bytes(&wb, "again.xlsx") else { continue };
        seen += 1;
        let pkg = Package::read(&saved);
        let mut problems = Vec::new();
        let (formats, dxfs) = check_styles(&pkg, &mut problems);
        check_workbook(&pkg, &mut problems);
        let strings = pkg.get("xl/sharedStrings.xml").map(|s| tags(s).iter().filter(|(n, _)| n == "si").count()).unwrap_or(0);
        for part in pkg.names("xl/worksheets/") {
            check_sheet(part, pkg.get(part).unwrap_or(""), formats, dxfs, strings, &mut problems);
        }
        check_tables(&pkg, &mut problems);
        check_relationships(&pkg, &mut problems);
        all.extend(problems.into_iter().map(|p| format!("{name}: {p}")));
    }
    eprintln!("re-saved {seen} files");
    assert!(all.is_empty(), "{} structural problem(s):\n{}", all.len(), all.join("\n"));
}
