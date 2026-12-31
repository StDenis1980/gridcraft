//! OPC package access through `craft-opc`: zip parts read against GridCraft's limits,
//! relationships with GridCraft's `Rel`, part-name resolution, and a deterministic zip writer.
//! Parts are parsed with this crate's XML reader.

use crate::IoError;
use crate::xml::{self, El};

pub use craft_opc::{normalize, resolve, split_dir};

/// Largest decompressed part accepted.
pub const MAX_PART: u64 = 512 * 1024 * 1024;
/// Largest total decompressed size read from one package.
pub const MAX_TOTAL: u64 = 1024 * 1024 * 1024;
/// Most entries accepted in the zip directory.
pub const MAX_ENTRIES: usize = 200_000;

const LIMITS: craft_opc::Limits = craft_opc::Limits::new(MAX_ENTRIES, MAX_PART, MAX_TOTAL);

pub struct Package<'a> {
    opc: craft_opc::LazyPackage<'a>,
    /// `None` only while [`Package::take_craft`] has it out (a sheet read converts rows into the
    /// rest of the context as they arrive).
    craft: Option<craft_xlsx::Package<'a>>,
    /// The archive bytes, for questions only the zip directory can answer (a part's size).
    bytes: &'a [u8],
}

/// A relationship.
#[derive(Clone, Debug)]
pub struct Rel {
    pub id: String,
    /// Last path segment of the relationship type (`worksheet`, `styles`, …): the same for the
    /// transitional and strict namespaces.
    pub kind: String,
    /// Resolved part name (no leading `/`), or the raw target for external relationships.
    pub target: String,
    pub external: bool,
}

/// GridCraft's wording of a package error.
fn error(e: craft_opc::Error) -> IoError {
    use craft_opc::Error as E;
    match e {
        E::Zip(m) | E::Write(m) => IoError::Zip(m),
        E::TooManyEntries { declared, .. } => IoError::TooLarge(format!("{declared} zip entries")),
        E::PartTooLarge { part, limit } => IoError::TooLarge(format!("{part} expands to more than {limit} bytes")),
        E::PackageTooLarge { .. } => IoError::TooLarge("package expands to more than 1 GB".into()),
        E::Xml { part, error } => IoError::Xml(format!("{part}: {error}")),
        e if e.is_limit() => IoError::TooLarge(e.to_string()),
        e => IoError::Zip(e.to_string()),
    }
}

/// GridCraft's wording of a `craft-xlsx` error.
pub(crate) fn craft_error(e: craft_xlsx::Error) -> IoError {
    match e {
        craft_xlsx::Error::Zip(m) => IoError::Zip(m),
        craft_xlsx::Error::Xml(m) => IoError::Xml(m),
        craft_xlsx::Error::Invalid(m) => IoError::Format(m),
        craft_xlsx::Error::TooLarge(m) => IoError::TooLarge(m),
    }
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Package<'a>, IoError> {
        let opc = craft_opc::LazyPackage::open(bytes, &LIMITS).map_err(error)?;
        let craft = craft_xlsx::Package::open(bytes, &craft_xlsx::Limits::default()).map_err(craft_error)?;
        Ok(Package { opc, craft: Some(craft), bytes })
    }

    pub(crate) fn craft_mut(&mut self) -> Result<&mut craft_xlsx::Package<'a>, IoError> {
        self.craft.as_mut().ok_or_else(|| IoError::Format("the sheet package is in use".into()))
    }

    /// Takes the craft package out, so a caller can use it while it also borrows the rest of the
    /// context; give it back with [`Package::put_craft`].
    pub(crate) fn take_craft(&mut self) -> Option<craft_xlsx::Package<'a>> {
        self.craft.take()
    }

    pub(crate) fn put_craft(&mut self, craft: craft_xlsx::Package<'a>) {
        self.craft = Some(craft);
    }

    /// Every part's (normalized) name, sorted.
    #[cfg(test)]
    pub fn names(&self) -> Vec<String> {
        self.opc.names().into_iter().map(str::to_string).collect()
    }

    pub fn has(&self, part: &str) -> bool {
        self.opc.has(part)
    }

    /// What the package has that GridCraft cannot keep at all: slicers on PivotTables and timelines name
    /// PivotTable cache ids and item numbers it rewrites, so they are dropped. Saving says so instead of
    /// staying silent. `slicers_kept`: every slicer in the file was read into the model (table slicers).
    pub fn unkept_content(&self, slicers_kept: bool) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for (prefix, what) in
            [("xl/slicers/", "slicers"), ("xl/slicerCaches/", "slicers"), ("xl/timelines/", "timelines"), ("xl/timelineCaches/", "timelines")]
        {
            if what == "slicers" && slicers_kept {
                continue;
            }
            if self.has_part_under(prefix) && !found.iter().any(|w| w == what) {
                found.push(what.to_string());
            }
        }
        found
    }

    /// Whether any part's (normalized) name starts with `prefix`, compared without case.
    pub fn has_part_under(&self, prefix: &str) -> bool {
        let prefix = prefix.trim_start_matches('/').to_ascii_lowercase();
        self.opc.names().into_iter().any(|n| n.trim_start_matches('/').to_ascii_lowercase().starts_with(&prefix))
    }

    /// How many parts under `prefix` (compared without case) have a name ending in `suffix`.
    pub fn count_parts_under(&self, prefix: &str, suffix: &str) -> usize {
        let prefix = prefix.trim_start_matches('/').to_ascii_lowercase();
        self.opc
            .names()
            .into_iter()
            .filter(|n| {
                let n = n.trim_start_matches('/').to_ascii_lowercase();
                n.starts_with(&prefix) && n.ends_with(suffix)
            })
            .count()
    }

    /// A part's unpacked size, read from the zip directory without decompressing it; `None` when
    /// the package has no such part.
    pub fn part_size(&self, part: &str) -> Option<u64> {
        let wanted = self.opc.canonical(part)?;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(self.bytes)).ok()?;
        (0..zip.len()).find_map(|i| {
            let file = zip.by_index(i).ok()?;
            // An archive may store the name with a leading slash or backslashes: compare through
            // the same canonical lookup the reader resolves the part with, not the raw entry name.
            let name = file.name().ok()?;
            (self.opc.canonical(&name).as_deref() == Some(wanted.as_str())).then(|| file.size())
        })
    }

    /// Reads a part's bytes; `Ok(None)` when it doesn't exist.
    pub fn read(&mut self, part: &str) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read(part).map_err(error)
    }

    /// Reads a part the reader can do without (the caller warns and goes on when it fails). A read
    /// that fails partway is charged this part's whole allowance instead of ending the package's.
    pub fn read_optional_limited(&mut self, part: &str, maximum: u64) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read_optional_limited(part, maximum).map_err(error)
    }

    /// Reads a small metadata part without allowing it to expand to the general part limit.
    pub fn read_limited(&mut self, part: &str, maximum: u64) -> Result<Option<Vec<u8>>, IoError> {
        self.opc.read_limited(part, maximum).map_err(error)
    }

    pub fn read_xml(&mut self, part: &str) -> Result<Option<El>, IoError> {
        Ok(self.read_xml_with_source(part)?.map(|(xml, _)| xml))
    }

    /// Reads and parses a part, returning the bytes it was parsed from (the caller that must not
    /// read the part again keeps them, e.g. for the data model's declaration).
    pub fn read_xml_with_source(&mut self, part: &str) -> Result<Option<(El, Vec<u8>)>, IoError> {
        self.read(part)?.map(|bytes| xml::parse(&bytes).map(|xml| (xml, bytes)).map_err(|e| prefix(part, e))).transpose()
    }

    /// Relationships of a part (`xl/workbook.xml` → `xl/_rels/workbook.xml.rels`). Missing or
    /// broken rels parts give an empty list.
    pub fn rels(&mut self, part: &str) -> Result<Vec<Rel>, IoError> {
        let rels = self.opc.rels(part).map_err(error)?;
        Ok(rels
            .list
            .into_iter()
            .map(|r| {
                let kind = r.kind().to_string();
                Rel { id: r.id, kind, target: r.target, external: r.external }
            })
            .collect())
    }
}

/// The first part whose declared unpacked size is over [`MAX_PART`], with that size.
pub fn oversized_part(bytes: &[u8]) -> Option<(String, u64)> {
    craft_opc::declared_oversized(bytes, &LIMITS)
}

pub(crate) fn prefix(part: &str, e: IoError) -> IoError {
    match e {
        IoError::Xml(m) => IoError::Xml(format!("{part}: {m}")),
        o => o,
    }
}

// ---------------------------------------------------------------- writing

/// A zip package being written: every entry deflated, with one fixed timestamp.
pub struct ZipOut {
    zip: craft_opc::ZipOut,
}

impl ZipOut {
    pub fn new() -> ZipOut {
        ZipOut { zip: craft_opc::ZipOut::new() }
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<(), IoError> {
        self.zip.add(name, data, craft_opc::Compression::Deflate).map_err(error)
    }
    pub fn finish(self) -> Result<Vec<u8>, IoError> {
        self.zip.finish().map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolving() {
        assert_eq!(resolve("xl", "worksheets/sheet1.xml"), "xl/worksheets/sheet1.xml");
        assert_eq!(resolve("xl/worksheets", "../drawings/d1.xml"), "xl/drawings/d1.xml");
        assert_eq!(resolve("xl/worksheets", "/xl/tables/t.xml"), "xl/tables/t.xml");
        assert_eq!(resolve("", "xl/workbook.xml"), "xl/workbook.xml");
        assert_eq!(resolve("a", "../../../x"), "x");
        assert_eq!(split_dir("xl/workbook.xml"), ("xl", "workbook.xml"));
        assert_eq!(split_dir("x.xml"), ("", "x.xml"));
    }

    #[test]
    fn part_size_finds_an_entry_stored_with_a_leading_slash() {
        // A writer that stores the model as `/xl/model/item.data` still declares its size in the
        // zip directory: the reader resolves the part (leading slash ignored), so the size lookup
        // must answer through the same canonical names or `DroppedPart::size` comes back empty.
        let model = b"model bytes";
        let bytes = crate::tests::make_zip(&[
            ("[Content_Types].xml", crate::tests::CT.as_bytes()),
            ("_rels/.rels", crate::tests::ROOT_RELS.as_bytes()),
            ("/xl/model/item.data", model.as_slice()),
        ]);
        let pkg = Package::open(&bytes).expect("the package opens");
        assert_eq!(pkg.part_size("xl/model/item.data"), Some(model.len() as u64));
        assert_eq!(pkg.part_size("/xl/model/item.data"), Some(model.len() as u64));
        assert_eq!(pkg.part_size("xl/absent.xml"), None);
    }
}
