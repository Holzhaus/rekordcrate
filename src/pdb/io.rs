// Copyright (c) 2026 Jan Holthuis <jan.holthuis@rub.de>
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy
// of the MPL was not distributed with this file, You can obtain one at
// http://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Parser for Pioneer DeviceSQL database exports (PDB).
//!
//! The Rekordbox DJ software uses writes PDB files to `/PIONEER/rekordbox/export.pdb`.
//!
//! Most of the file format has been reverse-engineered by Henry Betts, Fabian Lesniak and James
//! Elliott.
//!
//! - <https://github.com/Deep-Symmetry/crate-digger/blob/master/doc/Analysis.pdf>
//! - <https://djl-analysis.deepsymmetry.org/rekordbox-export-analysis/exports.html>
//! - <https://github.com/henrybetts/Rekordbox-Decoding>
//! - <https://github.com/flesniak/python-prodj-link/tree/master/prodj/pdblib>
//!
//! # Editing existing rows
//!
//! `Database::open` + `iter_rows` + `close` round-trips edits to disk, but each row is written
//! back at its **original fixed offset** — the page heap is never repacked.
//!
//! - **Size-stable edits are safe.** Mutating a fixed-width scalar field leaves the row's
//!   serialized length unchanged, so it lands cleanly in its slot.
//! - **Length-changing string edits corrupt the page**, and this is *not* detected: a longer
//!   string overwrites the next row, a shorter one leaves stale bytes. Grow or add strings by
//!   appending a new row via [`Database::add_row`] or [`crate::DeviceExport`] instead.
//!
//! `flush`/`close` cannot detect heap overflow.

use super::*;
use crate::util::{RekordcrateError, RekordcrateResult, TableIndex};
use binrw::{binrw, io::SeekFrom, BinRead, BinResult, BinWrite, Endian};
use fallible_iterator::{FallibleIterator, IteratorExt};
use std::io::{Read, Seek, Write};

/// Real exports declare a few more pages than the file contains. This limits how many, so that a
/// corrupt header cannot make us allocate gigabytes of memory.
const MAX_PAGES_PAST_END: u64 = 0x1_0000;

/// Assumes that the database starts at the beginning of the stream and spans all of it. The current
/// reader position does not matter, because the pages are only loaded later.
#[binrw::parser(reader)]
fn parse_pages(next_unused_page: PageIndex, page_size: u32) -> BinResult<Vec<LazyPage>> {
    let pos = reader.stream_position()?;
    let file_pages = reader.seek(SeekFrom::End(0))? / u64::from(page_size);
    reader.seek(SeekFrom::Start(pos))?;
    let num_pages = next_unused_page.0.saturating_sub(1);
    if u64::from(num_pages) > file_pages + MAX_PAGES_PAST_END {
        return Err(binrw::Error::AssertFail {
            pos,
            message: format!("page count {num_pages} is too large for the file size"),
        });
    }
    Ok(vec![LazyPage::NotLoaded; num_pages as usize])
}

/// A lazily loaded PDB database.
#[binrw]
#[brw(little)]
#[br(import(db_type: DatabaseType))]
#[derive(Debug, PartialEq)]
struct LazyDatabase {
    /// The PDB header.
    #[br(args(db_type))]
    #[bw(pad_size_to = header.page_size as usize)]
    header: Header,
    /// The pages of the database, initially not loaded.
    #[br(parse_with = parse_pages, args(header.next_unused_page, header.page_size))]
    #[bw(args(header.page_size))]
    pages: Vec<LazyPage>,
}

#[derive(Debug, PartialEq, Clone)]
enum LazyPage {
    NotLoaded,
    Loaded(Page),
}

impl BinWrite for LazyPage {
    type Args<'a> = (u32,);

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        (page_size,): Self::Args<'_>,
    ) -> BinResult<()> {
        match self {
            LazyPage::NotLoaded => {
                // Just seek forward without writing anything.
                writer.seek(SeekFrom::Current(page_size as i64))?;
                Ok(())
            }
            LazyPage::Loaded(page) => page.write_options(writer, endian, (page_size,)),
        }
    }
}

fn read_page<IO: Read + Seek>(
    io: &mut IO,
    page_index: PageIndex,
    page_size: u32,
    db_type: DatabaseType,
) -> RekordcrateResult<Page> {
    let endian = Endian::Little;
    let page_offset = SeekFrom::Start(page_index.offset(page_size));
    io.seek(page_offset).map_err(binrw::Error::Io)?;
    let page = Page::read_options(io, endian, (page_size, db_type))?;
    Ok(page)
}

/// A PDB database opened for reading or writing.
#[derive(Debug)]
pub struct Database<IO> {
    io: IO,
    db_type: DatabaseType,
    content: LazyDatabase,
}

/// Reference to a row stored in a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowRef {
    /// Index of the page that contains the row.
    pub page_index: PageIndex,
    /// Byte offset of the row inside the page data section.
    pub row_offset: u16,
}

impl<R: Read + Seek> Database<R> {
    /// Opens a PDB database without writing back to disk.
    /// Still allows modifying data in memory.
    pub fn open_non_persistent(mut io: R, db_type: DatabaseType) -> RekordcrateResult<Self> {
        let endian = Endian::Little;
        let content = LazyDatabase::read_options(&mut io, endian, (db_type,))?;
        Ok(Self {
            io,
            db_type,
            content,
        })
    }

    /// Loads a page into memory.
    pub fn load_page(&mut self, index: PageIndex) -> RekordcrateResult<&mut Page> {
        let page_entry = (index.0 as usize)
            .checked_sub(1)
            .and_then(|i| self.content.pages.get_mut(i))
            .ok_or_else(|| RekordcrateError::PageNotPresent(index))?;
        if let LazyPage::NotLoaded = page_entry {
            let page = read_page(
                &mut self.io,
                index,
                self.content.header.page_size,
                self.db_type,
            )?;
            *page_entry = LazyPage::Loaded(page);
        }
        match page_entry {
            LazyPage::Loaded(page) => Ok(page),
            _ => unreachable!(),
        }
    }

    /// Loads all pages for a table into memory and iterates over them.
    pub fn iter_pages_for_table<'db>(
        &'db mut self,
        table_index: TableIndex,
    ) -> RekordcrateResult<PageIterator<'db, R>> {
        let table = self
            .get_header()
            .tables
            .get(table_index.0)
            .ok_or_else(|| RekordcrateError::TableNotPresent(table_index))?;
        let (first_page, last_page) = (table.first_page, table.last_page);

        Ok(PageIterator {
            db_pages: self.content.pages.as_mut_slice(),
            db_pages_offset: 1, // Page indices are 1-based, so the first page is at offset 0 in the slice.
            db_io: &mut self.io,
            db_page_size: self.content.header.page_size,
            db_type: self.db_type,
            next_page: Some(first_page),
            last_page,
        })
    }

    /// Loads all pages for a page type into memory and iterates over them.
    pub fn iter_pages(&mut self, page_type: PageType) -> RekordcrateResult<PageIterator<'_, R>> {
        let (_, table) = self
            .get_header()
            .find_table(page_type)
            .ok_or_else(|| RekordcrateError::TableTypeNotPresent(page_type))?;
        let (first_page, last_page) = (table.first_page, table.last_page);

        Ok(PageIterator {
            db_pages: self.content.pages.as_mut_slice(),
            db_pages_offset: 1, // Page indices are 1-based, so the first page is at offset 0 in the slice.
            db_io: &mut self.io,
            db_page_size: self.content.header.page_size,
            db_type: self.db_type,
            next_page: Some(first_page),
            last_page,
        })
    }

    /// Loads all pages for a page type into memory and iterates over their data rows.
    pub fn iter_rows<'a, RowT: RowVariant + 'a>(
        &'a mut self,
    ) -> RekordcrateResult<impl FallibleIterator<Item = &'a mut RowT, Error = RekordcrateError>>
    {
        Ok(self
            .iter_pages(RowT::PAGE_TYPE)?
            .filter_map(|page| Ok(page.content.as_data_mut()))
            .flat_map(|dpc| {
                Ok(dpc
                    .rows
                    .values_mut()
                    .into_fallible()
                    .map_err(|_: core::convert::Infallible| unreachable!()))
            })
            // A corrupt table can link to pages of another type.
            .map(|row| {
                row.as_variant_mut()
                    .ok_or(RekordcrateError::IntegrityError("unexpected row type"))
            }))
    }

    /// Returns a reference to the underlying IO.
    #[must_use]
    pub fn get_ref(&self) -> &R {
        &self.io
    }

    /// Fails if a row of `row_size` bytes is too large for even an empty data page.
    pub(crate) fn check_row_size(&self, row_size: u16) -> RekordcrateResult<()> {
        let required = u32::from(row_size).next_multiple_of(4)
            + u32::from(RowGroup::HEADER_SIZE + RowGroup::OFFSET_SIZE);
        if required > DataPageContent::page_heap_size(self.content.header.page_size) {
            return Err(RekordcrateError::IntegrityError(
                "row is too large to fit in a page",
            ));
        }
        Ok(())
    }

    /// Returns a reference to the PDB header.
    #[must_use]
    pub fn get_header(&self) -> &Header {
        &self.content.header
    }

    /// Returns a mutable reference to the PDB header.
    #[must_use]
    pub fn get_header_mut(&mut self) -> &mut Header {
        &mut self.content.header
    }
}

impl<RW: Read + Write + Seek> Database<RW> {
    const DEFAULT_PAGE_SIZE: u32 = 4096;
    // TODO(acrilique): TBD the heuristic used by rekordbox to assign values to
    // next_page
    const PAGE_CHAIN_END: PageIndex = PageIndex(0x03FF_FFFF);

    /// Points the previous page's `next_page` field at `current_page_index`.
    fn relink_chain_end(
        &mut self,
        previous_page_index: PageIndex,
        current_page_index: PageIndex,
    ) -> RekordcrateResult<()> {
        let previous_page = self.load_page(previous_page_index)?;
        previous_page.header.next_page = current_page_index;
        // Keep both copies of `next_page` in index pages in sync.
        if let PageContent::Index(ref mut index_content) = previous_page.content {
            index_content.header.next_page = current_page_index;
        }
        Ok(())
    }

    /// Creates a new empty PDB database.
    ///
    /// Initializes each table with an index page followed by an empty data page.
    pub fn create(
        io: RW,
        db_type: DatabaseType,
        table_page_types: &[PageType],
    ) -> RekordcrateResult<Self> {
        let mut pages = Vec::with_capacity(table_page_types.len() * 2);
        let mut tables = Vec::with_capacity(table_page_types.len());

        let mut next_page = PageIndex::try_from(1)?;
        for &page_type in table_page_types {
            let index_page_index = next_page;
            next_page = PageIndex::try_from(next_page.0 + 1)?;

            let data_page_index = next_page;
            next_page = PageIndex::try_from(next_page.0 + 1)?;

            let mut index_page = Page::new_index(index_page_index, page_type, Self::PAGE_CHAIN_END);
            if let PageContent::Index(ref mut index_content) = index_page.content {
                index_content.header.next_page = Self::PAGE_CHAIN_END;
            }
            let data_page = Page::new_data(
                Self::DEFAULT_PAGE_SIZE,
                data_page_index,
                page_type,
                Self::PAGE_CHAIN_END,
            );

            tables.push(Table {
                page_type,
                empty_candidate: data_page_index.0,
                first_page: index_page_index,
                // Empty table: logical chain tail is the index page.
                last_page: index_page_index,
            });

            pages.push(LazyPage::Loaded(index_page));
            pages.push(LazyPage::Loaded(data_page));
        }

        let num_tables = table_page_types
            .len()
            .try_into()
            .map_err(|_| RekordcrateError::IntegrityError("too many tables"))?;
        let header = Header {
            page_size: Self::DEFAULT_PAGE_SIZE,
            num_tables,
            next_unused_page: next_page,
            unknown: 5,
            sequence: 1,
            tables,
        };

        Ok(Self {
            io,
            db_type,
            content: LazyDatabase { header, pages },
        })
    }

    /// Opens a PDB database for reading and writing.
    pub fn open(mut io: RW, db_type: DatabaseType) -> RekordcrateResult<Self> {
        let endian = Endian::Little;
        let content = LazyDatabase::read_options(&mut io, endian, (db_type,))?;
        Ok(Self {
            io,
            db_type,
            content,
        })
    }

    /// Flushes all changes to the underlying IO.
    pub fn flush(&mut self) -> RekordcrateResult<()> {
        let endian = Endian::Little;
        self.io.seek(SeekFrom::Start(0))?;
        self.content.write_options(&mut self.io, endian, ())?;

        let page_size = u64::from(self.content.header.page_size);
        let len = self.io.seek(SeekFrom::End(0))?;
        let missing = len.next_multiple_of(page_size) - len;
        if missing > 0 {
            std::io::copy(&mut std::io::repeat(0).take(missing), &mut self.io)?;
        }
        Ok(())
    }

    /// Closes the database, flushing changes.
    pub fn close(mut self) -> RekordcrateResult<()> {
        self.flush()?;
        Ok(())
    }

    /// Allocates a new empty data page and returns its page index.
    fn alloc_data_page(&mut self, page_type: PageType) -> RekordcrateResult<PageIndex> {
        let page_index = self.content.header.next_unused_page;
        self.content.header.next_unused_page = PageIndex::try_from(page_index.0 + 1)?;

        let page = Page::new_data(
            self.content.header.page_size,
            page_index,
            page_type,
            Self::PAGE_CHAIN_END,
        );
        self.content.pages.push(LazyPage::Loaded(page));

        Ok(page_index)
    }

    /// Tries to append a row to an existing page's heap. Returns `None` if the page
    /// can't hold it (index page, or no free space).
    fn try_insert_row(
        &mut self,
        page_index: PageIndex,
        row_size: u16,
        row: &mut Option<Row>,
    ) -> RekordcrateResult<Option<RowRef>> {
        let page = self.load_page(page_index)?;
        let row_offset = page.header.used_size;
        let insert = match page.allocate_row(row_size) {
            Some(insert) => insert,
            None => return Ok(None),
        };
        insert(row.take().expect("row should still be pending"));
        Ok(Some(RowRef {
            page_index,
            row_offset,
        }))
    }

    /// Adds a row to the table of its type, allocating a new page when needed.
    pub fn add_row<RowT: RowVariant>(&mut self, row: RowT) -> RekordcrateResult<RowRef> {
        let page_type = RowT::PAGE_TYPE;
        let row = row.into_row();
        let row_size = row.heap_bytes_required(());
        // Checked up front: failing after the fallback below would leave an empty page behind.
        self.check_row_size(row_size)?;
        let mut pending_row = Some(row);

        let (_, table) = self
            .content
            .header
            .find_table(page_type)
            .ok_or_else(|| RekordcrateError::TableTypeNotPresent(page_type))?;
        let old_last_page = table.last_page;
        let empty_candidate = PageIndex::try_from(table.empty_candidate)?;

        if let Some(row_ref) = self.try_insert_row(old_last_page, row_size, &mut pending_row)? {
            return Ok(row_ref);
        }

        // Reuse `empty_candidate` if it already is a data page of this table, rather than
        // allocating.
        if empty_candidate != old_last_page
            && self.load_page(empty_candidate).is_ok_and(|page| {
                page.header.page_type == page_type && matches!(page.content, PageContent::Data(_))
            })
        {
            if let Some(row_ref) =
                self.try_insert_row(empty_candidate, row_size, &mut pending_row)?
            {
                self.relink_chain_end(old_last_page, empty_candidate)?;
                let (_, table) = self
                    .content
                    .header
                    .find_table_mut(page_type)
                    .ok_or_else(|| RekordcrateError::TableTypeNotPresent(page_type))?;
                table.last_page = empty_candidate;
                return Ok(row_ref);
            }
        }

        let new_page_index = self.alloc_data_page(page_type)?;
        self.relink_chain_end(old_last_page, new_page_index)?;

        let (_, table) = self
            .content
            .header
            .find_table_mut(page_type)
            .ok_or_else(|| RekordcrateError::TableTypeNotPresent(page_type))?;
        table.last_page = new_page_index;

        self.try_insert_row(new_page_index, row_size, &mut pending_row)?
            .ok_or(RekordcrateError::IntegrityError(
                "newly allocated page has no room for row",
            ))
    }
}

/// An iterator over pages in a PDB database.
///
/// We use `FallibleIterator` instead of the standard `Iterator` trait
/// to improve the ergonomics of error handling while loading pages.
///
/// # Usage
///
/// ```no_run
/// # use rekordcrate::pdb::*;
/// # use rekordcrate::util::RekordcrateError;
/// # use rekordcrate::pdb::io::Database;
/// use fallible_iterator::FallibleIterator;
///
/// # let mut db: Database<std::fs::File> = unimplemented!();
/// // Loop over pages.
/// let mut page_iter = db.iter_pages(PageType::Plain(PlainPageType::Tracks))?;
/// while let Some(page) = page_iter.next()? {
///     // Process the page
/// }
///
/// // Iterate over pages using typical functional combinators.
/// // Note that combinators like `map` should return a `Result`.
/// let results: Vec<_> = db
///     .iter_pages(PageType::Plain(PlainPageType::Tracks))?
///     .map(|page| Ok(todo!()))
///     .collect()?;
/// # Ok::<(), RekordcrateError>(())
/// ```
#[derive(Debug)]
pub struct PageIterator<'db, IO> {
    db_pages: &'db mut [LazyPage],
    db_pages_offset: usize,
    db_io: &'db mut IO,
    db_page_size: u32,
    db_type: DatabaseType,

    next_page: Option<PageIndex>,
    last_page: PageIndex,
}

impl<'db, R: Read + Seek> FallibleIterator for PageIterator<'db, R> {
    type Item = &'db mut Page;
    type Error = RekordcrateError;

    /// Loads the next page in the iterator.
    fn next(&mut self) -> RekordcrateResult<Option<&'db mut Page>> {
        match self.next_page {
            None => Ok(None),
            Some(page_index) => {
                // Throw away references to pages lower than the next page index,
                // leaving our target page at the start of `pages`.
                // ASSUMPTION: pages in a table are linked in increasing order by index.
                let slice_index = (page_index.0 as usize)
                    .checked_sub(self.db_pages_offset)
                    .ok_or(RekordcrateError::PageOrderViolation(page_index))?;
                let db_pages: &'db mut [LazyPage] = std::mem::take(&mut self.db_pages);
                let (_, pages): (_, &'db mut [LazyPage]) = db_pages
                    .split_at_mut_checked(slice_index)
                    .ok_or(RekordcrateError::PageNotPresent(page_index))?;
                // Pull out the target page and leave the rest in `self.db_pages`.
                let (page_entry, pages): (&'db mut LazyPage, &'db mut [LazyPage]) = pages
                    .split_first_mut()
                    .ok_or(RekordcrateError::PageNotPresent(page_index))?;
                self.db_pages = pages;
                self.db_pages_offset = page_index.0 as usize + 1;

                if let LazyPage::NotLoaded = page_entry {
                    let page = read_page(self.db_io, page_index, self.db_page_size, self.db_type)?;
                    *page_entry = LazyPage::Loaded(page);
                }
                let page: &'db mut Page = match page_entry {
                    LazyPage::Loaded(page) => page,
                    _ => unreachable!(),
                };

                if page_index == self.last_page {
                    self.next_page = None;
                } else {
                    self.next_page = Some(page.header.next_page);
                }
                Ok(Some(page))
            }
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::fs::File;
    use std::io::Cursor;

    #[test]
    fn page_index_zero_is_an_error() {
        let mut db = open_test_db_rw();
        assert!(db.load_page(PageIndex(0)).is_err());
    }

    #[test]
    fn page_of_another_type_is_an_error() {
        let mut db = open_test_db_rw();
        // Let the tracks table point to the pages of the artists table.
        let tables = &mut db.content.header.tables;
        let artists = PageType::Plain(PlainPageType::Artists);
        let artists = tables.iter().find(|t| t.page_type == artists).unwrap();
        let (first_page, last_page) = (artists.first_page, artists.last_page);
        let tracks = PageType::Plain(PlainPageType::Tracks);
        let tracks = tables.iter_mut().find(|t| t.page_type == tracks).unwrap();
        (tracks.first_page, tracks.last_page) = (first_page, last_page);
        assert!(db.iter_rows::<Track>().unwrap().count().is_err());
    }

    const PLAIN_DB: &[u8] = include_bytes!("../../data/pdb/num_rows/export.pdb");

    fn open_patched(offset: usize, value: u32) -> RekordcrateResult<Database<Cursor<Vec<u8>>>> {
        let mut bytes = PLAIN_DB.to_vec();
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        Database::open_non_persistent(Cursor::new(bytes), DatabaseType::Plain)
    }

    #[test]
    fn too_small_page_size_is_an_error() {
        assert!(open_patched(4, 0).is_err());
    }

    #[test]
    fn excessive_page_count_is_an_error() {
        assert!(open_patched(12, u32::MAX).is_err());
    }

    #[test]
    fn overfull_index_page_is_an_error() {
        // The entry count of the first index page: page 1, page header, 24 bytes into its header.
        let mut db = open_patched(4096 + 32 + 24, 0xFFFF).unwrap();
        assert!(db.load_page(PageIndex(1)).is_err());
    }

    fn open_test_db_rw() -> Database<Cursor<Vec<u8>>> {
        let bytes = include_bytes!("../../data/pdb/num_rows/export.pdb");
        Database::open(Cursor::new(bytes.to_vec()), DatabaseType::Plain).unwrap()
    }

    fn get_table_row_count<RowT: RowVariant>(
        db: &mut Database<impl std::io::Read + std::io::Seek>,
    ) -> usize {
        db.iter_rows::<RowT>()
            .expect("Failed to load rows")
            .count()
            .expect("Failed to count rows")
    }

    #[test]
    fn test_pageiterator_safety() {
        // This was written when PageIterator used unsafe.
        // It's a small test and provides value in case we ever want to use unsafe again.
        // Run with `MIRIFLAGS="-Zmiri-disable-isolation" cargo +nightly miri test test_pageiterator_safety`.
        let file = File::open("data/pdb/num_rows/export.pdb").unwrap();
        let mut db = Database::open_non_persistent(file, DatabaseType::Plain).unwrap();
        let mut iter = db
            .iter_pages(PageType::Plain(PlainPageType::Tracks))
            .unwrap();

        let first = iter.next().unwrap().unwrap();
        let second = iter.next().unwrap().unwrap();

        // Should be disallowed since `db` is still borrowed by `iter` until all pages go out of scope.
        // let _iter2 = db
        //     .iter_pages(PageType::Plain(PlainPageType::Tracks))
        //     .unwrap();

        assert_eq!(
            first.header.page_type,
            PageType::Plain(PlainPageType::Tracks)
        );
        assert_eq!(
            second.header.page_type,
            PageType::Plain(PlainPageType::Tracks)
        );

        // Should be allowed since the `db` borrow can now be released.
        let _iter3 = db
            .iter_pages(PageType::Plain(PlainPageType::Tracks))
            .unwrap();
    }

    #[test]
    fn test_allocate_page_updates_header_and_storage() {
        let mut db = open_test_db_rw();
        let next_unused_before = db.content.header.next_unused_page;
        let page_count_before = db.content.pages.len();

        let new_page_index = db
            .alloc_data_page(PageType::Plain(PlainPageType::Keys))
            .unwrap();

        assert_eq!(new_page_index, next_unused_before);
        assert_eq!(db.content.pages.len(), page_count_before + 1);
        assert_eq!(
            db.content.header.next_unused_page,
            PageIndex::try_from(next_unused_before.0 + 1).unwrap()
        );

        let expected_next_page = Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END;
        let new_page = db.load_page(new_page_index).unwrap();
        assert_eq!(new_page.header.page_index, new_page_index);
        assert_eq!(
            new_page.header.page_type,
            PageType::Plain(PlainPageType::Keys)
        );
        assert_eq!(new_page.header.next_page, expected_next_page);
        assert!(matches!(new_page.content, PageContent::Data(_)));
    }

    #[test]
    fn test_add_row_updates_index_inner_next_page_when_linking_new_page() {
        let mut db = open_test_db_rw();
        let tracks_page_type = PageType::Plain(PlainPageType::Tracks);

        let (_, tracks_table) = db.content.header.find_table(tracks_page_type).unwrap();
        let tracks_first_page = tracks_table.first_page;
        let original_last_page = tracks_table.last_page;

        let row = {
            let page = db.load_page(original_last_page).unwrap();
            let data_content = page.content.as_data().expect("expected data page");
            data_content
                .rows
                .values()
                .find_map(Track::from_row)
                .expect("expected existing track row")
                .clone()
        };

        {
            let first_page = db.load_page(tracks_first_page).unwrap();
            assert!(matches!(first_page.content, PageContent::Index(_)));
        }

        {
            let first_page = db.load_page(tracks_first_page).unwrap();
            first_page.header.next_page = Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END;
            match &mut first_page.content {
                PageContent::Index(index_content) => {
                    index_content.header.next_page = Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END;
                }
                _ => panic!("expected index page"),
            }
        }

        let (_, tracks_table_mut) = db.content.header.find_table_mut(tracks_page_type).unwrap();
        tracks_table_mut.last_page = tracks_first_page;

        let row_ref = db.add_row(row).unwrap();
        assert_eq!(row_ref.row_offset, 0);

        let first_page = db.load_page(tracks_first_page).unwrap();
        assert_eq!(first_page.header.next_page, row_ref.page_index);
        match &first_page.content {
            PageContent::Index(index_content) => {
                assert_eq!(index_content.header.next_page, row_ref.page_index);
            }
            _ => panic!("expected index page"),
        }

        let (_, tracks_table_after) = db.content.header.find_table(tracks_page_type).unwrap();
        assert_eq!(tracks_table_after.last_page, row_ref.page_index);
    }

    #[test]
    fn test_add_row_allocates_reachable_page() {
        let mut data = Vec::from(include_bytes!("../../data/pdb/num_rows/export.pdb"));

        // Capture state before modification (read-only snapshot via open_non_persistent).
        let next_unused_before = {
            let db =
                Database::open_non_persistent(Cursor::new(&data[..]), DatabaseType::Plain).unwrap();
            db.get_header().next_unused_page
        };
        let entries_before = get_table_row_count::<HistoryEntry>(
            &mut Database::open_non_persistent(Cursor::new(&data[..]), DatabaseType::Plain)
                .unwrap(),
        );

        let added = {
            // Owned, growable buffer: allocating pages extends the DB past its original length.
            let mut db = Database::open(Cursor::new(data.clone()), DatabaseType::Plain).unwrap();

            let template_row =
                db.iter_pages(PageType::Plain(PlainPageType::HistoryEntries))
                    .expect("failed to load HistoryEntries pages")
                    .find_map(|page| {
                        Ok(page.content.as_data().and_then(|d| {
                            d.rows.values().find_map(HistoryEntry::from_row).cloned()
                        }))
                    })
                    .expect("no HistoryEntry rows found")
                    .expect("expected a HistoryEntry row");

            // The last page has 8 bytes free; a HistoryEntry is larger, so this forces allocation.
            db.add_row(template_row.clone())
                .expect("failed to append HistoryEntry row");
            // The second append lands on the freshly allocated page, which exercises link-following.
            db.add_row(template_row.clone())
                .expect("failed to append second HistoryEntry row");

            // Test-private field access: flush then move the cursor out without a public accessor.
            db.flush().expect("failed to flush database");
            data = db.io.into_inner();
            2
        };

        let next_unused_after = {
            let db =
                Database::open_non_persistent(Cursor::new(&data[..]), DatabaseType::Plain).unwrap();
            db.get_header().next_unused_page
        };
        assert!(
            next_unused_after > next_unused_before,
            "expected next_unused_page to advance after appending ({:?} -> {:?})",
            next_unused_before,
            next_unused_after
        );

        let mut db = Database::open_non_persistent(Cursor::new(&data[..]), DatabaseType::Plain)
            .expect("failed to reopen database");
        let entries_after = get_table_row_count::<HistoryEntry>(&mut db);
        assert_eq!(
            entries_after,
            entries_before + added,
            "appended rows not reachable on re-read; the new page was allocated but never linked into the chain"
        );
    }

    #[test]
    fn test_create_initializes_index_data_pairs() {
        let table_page_types = [
            PageType::Plain(PlainPageType::Tracks),
            PageType::Plain(PlainPageType::Artists),
        ];
        let db = Database::create(
            Cursor::new(Vec::new()),
            DatabaseType::Plain,
            &table_page_types,
        )
        .unwrap();

        assert_eq!(db.content.header.page_size, 4096);
        assert_eq!(db.content.header.num_tables, 2);
        assert_eq!(
            db.content.header.next_unused_page,
            PageIndex::try_from(5).unwrap()
        );
        assert_eq!(db.content.pages.len(), 4);

        let tracks_table = &db.content.header.tables[0];
        assert_eq!(tracks_table.first_page, PageIndex::try_from(1).unwrap());
        assert_eq!(tracks_table.last_page, PageIndex::try_from(1).unwrap());

        let artists_table = &db.content.header.tables[1];
        assert_eq!(artists_table.first_page, PageIndex::try_from(3).unwrap());
        assert_eq!(artists_table.last_page, PageIndex::try_from(3).unwrap());

        let tracks_index = match &db.content.pages[0] {
            LazyPage::Loaded(page) => page,
            LazyPage::NotLoaded => panic!("expected loaded page"),
        };
        assert!(matches!(tracks_index.content, PageContent::Index(_)));
        assert_eq!(
            tracks_index.header.next_page,
            Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END
        );
        match &tracks_index.content {
            PageContent::Index(index_content) => {
                assert_eq!(
                    index_content.header.next_page,
                    Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END
                );
            }
            _ => panic!("expected index page"),
        }

        let tracks_data = match &db.content.pages[1] {
            LazyPage::Loaded(page) => page,
            LazyPage::NotLoaded => panic!("expected loaded page"),
        };
        assert!(matches!(tracks_data.content, PageContent::Data(_)));
        assert_eq!(
            tracks_data.header.next_page,
            Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END
        );
    }

    #[test]
    fn test_flush_writes_whole_pages_when_last_page_is_empty() {
        let table_page_types = [
            PageType::Plain(PlainPageType::Tracks),
            PageType::Plain(PlainPageType::Artists),
        ];
        let mut db = Database::create(
            Cursor::new(Vec::new()),
            DatabaseType::Plain,
            &table_page_types,
        )
        .unwrap();
        db.flush().unwrap();

        // Header page plus an index and a data page per table.
        assert_eq!(db.get_ref().get_ref().len(), 5 * 4096);

        // Flushing again must not grow the database.
        db.flush().unwrap();
        assert_eq!(db.get_ref().get_ref().len(), 5 * 4096);
    }

    #[test]
    fn test_create_uses_chain_end_sentinel_for_all_new_data_pages() {
        let table_page_types = [
            PageType::Plain(PlainPageType::Tracks),
            PageType::Plain(PlainPageType::Genres),
            PageType::Plain(PlainPageType::Artists),
        ];
        let db = Database::create(
            Cursor::new(Vec::new()),
            DatabaseType::Plain,
            &table_page_types,
        )
        .unwrap();

        for page_entry in &db.content.pages {
            let page = match page_entry {
                LazyPage::Loaded(page) => page,
                LazyPage::NotLoaded => panic!("expected loaded page"),
            };

            if matches!(page.content, PageContent::Data(_)) {
                assert_eq!(
                    page.header.next_page,
                    Database::<Cursor<Vec<u8>>>::PAGE_CHAIN_END
                );
            }
        }
    }
}
