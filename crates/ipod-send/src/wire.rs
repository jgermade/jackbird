//! What crosses between the web's page and `jackbird-ipod-wasm`, as bytes: a [`Drive`] read from
//! the iPod, the library's rows, and what to write. The page's side is
//! `src/lib/ipod-db/wire.ts`; both are held to the cases below.
//!
//! Little-endian throughout. A text is its UTF-8's length (`u32`) then its bytes; a blob, the
//! same; a missing text or blob is the length `0xFFFFFFFF` alone. A list is its count (`u32`) then
//! its items. A value is a tag byte (0 `NULL`, 1 an `i64`, 2 an `f64`, 3 a text, 4 a blob) then
//! its bytes.

use std::collections::BTreeMap;

use jackbird_ipod::library::{self, Command, Rows, Table, Value, schema::FILES};

/// A missing text or blob.
const MISSING: u32 = u32::MAX;

/// Writes the wire's values.
#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    /// A `u32`.
    pub fn u32(&mut self, n: u32) -> &mut Self {
        self.0.extend_from_slice(&n.to_le_bytes());
        self
    }

    /// An `i64`.
    pub fn i64(&mut self, n: i64) -> &mut Self {
        self.0.extend_from_slice(&n.to_le_bytes());
        self
    }

    /// A count of items, or a length.
    pub fn len(&mut self, n: usize) -> &mut Self {
        self.u32(u32::try_from(n).expect("fewer than 4 GB"))
    }

    /// A blob.
    pub fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.len(b.len());
        self.0.extend_from_slice(b);
        self
    }

    /// A text.
    pub fn text(&mut self, t: &str) -> &mut Self {
        self.bytes(t.as_bytes())
    }

    /// A blob, or the missing mark.
    pub fn maybe_bytes(&mut self, b: Option<&[u8]>) -> &mut Self {
        match b {
            Some(b) => self.bytes(b),
            None => self.u32(MISSING),
        }
    }

    /// A text, or the missing mark.
    pub fn maybe_text(&mut self, t: Option<&str>) -> &mut Self {
        self.maybe_bytes(t.map(str::as_bytes))
    }

    /// A library value.
    pub fn value(&mut self, v: &Value) -> &mut Self {
        match v {
            Value::Null => self.0.push(0),
            Value::Integer(n) => {
                self.0.push(1);
                self.i64(*n);
            }
            Value::Real(x) => {
                self.0.push(2);
                self.0.extend_from_slice(&x.to_le_bytes());
            }
            Value::Text(t) => {
                self.0.push(3);
                self.text(t);
            }
            Value::Blob(b) => {
                self.0.push(4);
                self.bytes(b);
            }
        }
        self
    }
}

/// Reads the wire's values; each read fails, never panics, on bytes cut short.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.bytes.len());
        let Some(end) = end else {
            return Err(format!(
                "the request ends at {} of {} bytes",
                self.bytes.len(),
                self.at + n
            ));
        };
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    /// A `u32`.
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }

    /// An `i32`.
    pub fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }

    /// An `i64`.
    pub fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().expect("eight bytes")))
    }

    /// A `u64`.
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().expect("eight bytes")))
    }

    /// A blob, or `None` for the missing mark.
    pub fn maybe_bytes(&mut self) -> Result<Option<&'a [u8]>, String> {
        match self.u32()? {
            MISSING => Ok(None),
            n => self.take(n as usize).map(Some),
        }
    }

    /// A blob.
    pub fn bytes(&mut self) -> Result<&'a [u8], String> {
        self.maybe_bytes()?.ok_or_else(|| "a blob is missing".to_string())
    }

    /// A text, or `None` for the missing mark.
    pub fn maybe_text(&mut self) -> Result<Option<String>, String> {
        self.maybe_bytes()?
            .map(|b| String::from_utf8(b.to_vec()).map_err(|_| "a text is not UTF-8".to_string()))
            .transpose()
    }

    /// A text.
    pub fn text(&mut self) -> Result<String, String> {
        self.maybe_text()?.ok_or_else(|| "a text is missing".to_string())
    }

    /// A count of items, bounded by what is left (each item takes a byte at least), so a wrong
    /// count cannot make the reader allocate much.
    pub fn count(&mut self) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > self.bytes.len() - self.at {
            return Err(format!("a list of {n} items in {} bytes", self.bytes.len() - self.at));
        }
        Ok(n)
    }

    /// A library value.
    pub fn value(&mut self) -> Result<Value, String> {
        Ok(match self.take(1)?[0] {
            0 => Value::Null,
            1 => Value::Integer(self.i64()?),
            2 => Value::Real(f64::from_le_bytes(self.take(8)?.try_into().expect("eight bytes"))),
            3 => Value::Text(self.text()?),
            4 => Value::Blob(self.bytes()?.to_vec()),
            tag => return Err(format!("a value's tag is {tag}")),
        })
    }

    /// Whether every byte was read.
    pub fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}

/// A [`crate::Drive`]: `SysInfo`, `SysInfoExtended` (texts or missing), `iTunesCDB`, `iTunesDB`,
/// `ArtworkDB` (blobs or missing); the image files (a list of a name and a `u64` size); the
/// `Music/` folders (a list of a name and a list of its files' names).
pub fn write_drive(w: &mut Writer, drive: &crate::Drive) {
    w.maybe_text(drive.sysinfo.as_deref())
        .maybe_text(drive.extended.as_deref())
        .maybe_bytes(drive.cdb.as_deref())
        .maybe_bytes(drive.db.as_deref())
        .maybe_bytes(drive.artwork.as_deref())
        .len(drive.images.len());
    for (name, size) in &drive.images {
        w.text(name);
        w.0.extend_from_slice(&size.to_le_bytes());
    }
    w.len(drive.music.len());
    for (folder, files) in &drive.music {
        w.text(folder).len(files.len());
        for f in files {
            w.text(f);
        }
    }
}

/// [`write_drive`]'s reading.
pub fn read_drive(r: &mut Reader) -> Result<crate::Drive, String> {
    let sysinfo = r.maybe_text()?;
    let extended = r.maybe_text()?;
    let cdb = r.maybe_bytes()?.map(<[u8]>::to_vec);
    let db = r.maybe_bytes()?.map(<[u8]>::to_vec);
    let artwork = r.maybe_bytes()?.map(<[u8]>::to_vec);
    let mut images = BTreeMap::new();
    for _ in 0..r.count()? {
        let name = r.text()?;
        images.insert(name, r.u64()?);
    }
    let mut music = BTreeMap::new();
    for _ in 0..r.count()? {
        let folder = r.text()?;
        let files = (0..r.count()?).map(|_| r.text()).collect::<Result<Vec<_>, _>>()?;
        music.insert(folder, files);
    }
    Ok(crate::Drive {
        sysinfo,
        extended,
        cdb,
        db,
        artwork,
        images,
        music,
    })
}

/// The library's rows: a list of files, each its name and a list of tables, each its name, its
/// columns (a list of texts) and its rows (a list of rows, each as many values as columns).
pub fn write_rows(w: &mut Writer, rows: &[Rows]) {
    w.len(rows.len());
    for file in rows {
        w.text(&file.file).len(file.tables.len());
        for table in &file.tables {
            w.text(&table.name).len(table.columns.len());
            for c in &table.columns {
                w.text(c);
            }
            w.len(table.rows.len());
            for row in &table.rows {
                for v in row {
                    w.value(v);
                }
            }
        }
    }
}

/// [`write_rows`]'s reading.
pub fn read_rows(r: &mut Reader) -> Result<Vec<Rows>, String> {
    let mut files = Vec::new();
    for _ in 0..r.count()? {
        let file = r.text()?;
        let mut tables = Vec::new();
        for _ in 0..r.count()? {
            let name = r.text()?;
            let columns = (0..r.count()?).map(|_| r.text()).collect::<Result<Vec<_>, _>>()?;
            let mut rows = Vec::new();
            for _ in 0..r.count()? {
                rows.push((0..columns.len()).map(|_| r.value()).collect::<Result<Vec<_>, _>>()?);
            }
            tables.push(Table { name, columns, rows });
        }
        files.push(Rows { file, tables });
    }
    Ok(files)
}

/// The post-process: a list of a name and its SQL.
pub fn write_commands(w: &mut Writer, commands: &[Command]) {
    w.len(commands.len());
    for c in commands {
        w.text(&c.name).text(&c.sql);
    }
}

/// The library to make, as `jackbird_ipod_sqlite::write` makes it, for a SQLite that is not
/// `rusqlite` (the web's): a list of the five files ([`FILES`], in order), each its name, its
/// schema's name, its page size (`u32`) and `user_version` (`i64`), then a list of its tables,
/// each its name, its `CREATE` statement (with the columns it was read with, when it has rows:
/// [`library::create_with`]), its columns (a list of texts; none for a table made empty) and its
/// rows. Each file is made with `auto_vacuum` full, its pragmas before its first table; then the
/// post-process (a list of a name and its SQL) is run on the first file with the others attached
/// under their schemas' names, every command whatever the ones before it did.
pub fn write_library(w: &mut Writer, rows: &[Rows], commands: &[Command]) {
    w.len(FILES.len());
    for file in &FILES {
        let given = rows.iter().find(|r| r.file == file.name);
        w.text(file.name)
            .text(file.schema_name)
            .u32(file.page_size)
            .i64(file.user_version)
            .len(file.tables.len());
        for (name, create) in file.tables {
            match given.and_then(|r| r.table(name)).filter(|t| !t.columns.is_empty()) {
                Some(table) => {
                    w.text(name)
                        .text(&library::create_with(create, &table.columns))
                        .len(table.columns.len());
                    for c in &table.columns {
                        w.text(c);
                    }
                    w.len(table.rows.len());
                    for row in &table.rows {
                        for v in row {
                            w.value(v);
                        }
                    }
                }
                None => {
                    w.text(name).text(create).len(0).len(0);
                }
            }
        }
    }
    write_commands(w, commands);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive() -> crate::Drive {
        crate::Drive {
            sysinfo: None,
            extended: Some("<plist>ü</plist>".into()),
            cdb: Some(vec![1, 2, 3]),
            db: None,
            artwork: Some(Vec::new()),
            images: [("F1056_1.ithmb".to_string(), 6_455_296u64)].into_iter().collect(),
            music: [
                ("F00".to_string(), vec!["AAAA.mp3".to_string(), "BBBB.m4a".to_string()]),
                ("F01".to_string(), vec![]),
            ]
            .into_iter()
            .collect(),
        }
    }

    #[test]
    fn a_drive_reads_back_as_it_was_written() {
        let mut w = Writer::default();
        write_drive(&mut w, &drive());
        // The page writes these bytes (src/lib/ipod-db/wire.ts): the same layout, byte for byte.
        assert_eq!(
            w.0[..20],
            [
                0xFF, 0xFF, 0xFF, 0xFF, 17, 0, 0, 0, b'<', b'p', b'l', b'i', b's', b't', b'>', 0xC3, 0xBC, b'<', b'/',
                b'p'
            ]
        );
        let mut r = Reader::new(&w.0);
        assert_eq!(read_drive(&mut r).unwrap(), drive());
        assert!(r.done());
    }

    #[test]
    fn rows_read_back_as_they_were_written() {
        let rows = vec![Rows {
            file: "Library.itdb".into(),
            tables: vec![
                Table {
                    name: "item".into(),
                    columns: vec!["pid".into(), "title".into(), "rating".into(), "art".into(), "x".into()],
                    rows: vec![
                        vec![
                            Value::Integer(-6_450_187_065_278_421_731),
                            Value::Text("Sin carátula".into()),
                            Value::Real(0.5),
                            Value::Blob(vec![0, 255]),
                            Value::Null,
                        ],
                        vec![
                            Value::Integer(3),
                            Value::Text(String::new()),
                            Value::Real(-1.0),
                            Value::Blob(vec![]),
                            Value::Null,
                        ],
                    ],
                },
                Table {
                    name: "empty".into(),
                    columns: vec![],
                    rows: vec![],
                },
            ],
        }];
        let mut w = Writer::default();
        write_rows(&mut w, &rows);
        let mut r = Reader::new(&w.0);
        assert_eq!(read_rows(&mut r).unwrap(), rows);
        assert!(r.done());
    }

    #[test]
    fn the_library_is_its_five_files_each_with_its_schema() {
        let rows = vec![Rows {
            file: "Locations.itdb".into(),
            tables: vec![Table {
                name: "location".into(),
                columns: vec!["item_pid".into(), "location".into()],
                rows: vec![vec![Value::Integer(7), Value::Text("F00/AAAA.mp3".into())]],
            }],
        }];
        let mut w = Writer::default();
        write_library(
            &mut w,
            &rows,
            &[Command {
                name: "One".into(),
                sql: "SELECT 1;".into(),
            }],
        );
        let mut r = Reader::new(&w.0);
        assert_eq!(r.count().unwrap(), 5);
        for file in &FILES {
            assert_eq!(r.text().unwrap(), file.name);
            assert_eq!(r.text().unwrap(), file.schema_name);
            assert_eq!(
                (r.u32().unwrap(), r.i64().unwrap()),
                (file.page_size, file.user_version)
            );
            assert_eq!(r.count().unwrap(), file.tables.len());
            for (name, create) in file.tables {
                assert_eq!(r.text().unwrap(), *name);
                let sql = r.text().unwrap();
                let columns = (0..r.count().unwrap()).map(|_| r.text().unwrap()).collect::<Vec<_>>();
                let n = r.count().unwrap();
                let values = (0..n * columns.len()).map(|_| r.value().unwrap()).collect::<Vec<_>>();
                if file.name == "Locations.itdb" && *name == "location" {
                    // Made with the two columns it was read with.
                    assert_eq!(sql, library::create_with(create, &columns));
                    assert_eq!(columns, ["item_pid", "location"]);
                    assert_eq!(values, [Value::Integer(7), Value::Text("F00/AAAA.mp3".into())]);
                } else {
                    assert_eq!((sql.as_str(), columns.len(), n), (*create, 0, 0));
                }
            }
        }
        assert_eq!(r.count().unwrap(), 1);
        assert_eq!(
            (r.text().unwrap(), r.text().unwrap()),
            ("One".to_string(), "SELECT 1;".to_string())
        );
        assert!(r.done());
    }

    #[test]
    fn bytes_cut_short_or_wrong_are_an_error_never_a_panic() {
        let mut w = Writer::default();
        write_drive(&mut w, &drive());
        for end in 0..w.0.len() {
            assert!(read_drive(&mut Reader::new(&w.0[..end])).is_err(), "cut at {end}");
        }
        // A count larger than the bytes left.
        assert!(read_rows(&mut Reader::new(&[0xFF, 0xFF, 0xFF, 0x7F])).is_err());
        // A value's tag no writer writes.
        assert!(Reader::new(&[9]).value().is_err());
        // A text that is not UTF-8.
        assert!(Reader::new(&[1, 0, 0, 0, 0xFF]).text().is_err());
    }
}
