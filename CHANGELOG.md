# Changelog

All notable changes to this project will be documented in this file.

## [unreleased]

## [0.4.1](https://github.com/Holzhaus/rekordcrate/compare/v0.4.0...v0.4.1) - 2027-01-01

### Bug Fixes

- *(anlz)* reject overflowing entry counts
- *(anlz)* don't preallocate corrupt string lengths
- *(pdb)* reject too short string lengths
- *(pdb)* reject invalid page indices in index entries
- *(pdb)* return an error for page index zero
- *(pdb)* return an error for unexpected row types
- *(pdb)* reject too small page sizes
- *(pdb)* reject page counts far beyond the file size
- *(pdb)* reject overfull index pages
- *(pdb)* reject strings with invalid UTF-8
- *(anlz)* reject impossible section sizes
- *(pdb)* reject non-ASCII bytes in ASCII strings

### Dependencies

- *(deps)* update rust crate thiserror to v2.0.25 ([#337](https://github.com/Holzhaus/rekordcrate/pull/337))
- *(deps)* update rust crate thiserror to v2.0.27 ([#338](https://github.com/Holzhaus/rekordcrate/pull/338))

### Documentation

- *(readme)* fix typos and demo export path
- *(pdb)* document stream assumptions of page parser

### Refactor

- *(pdb)* merge duplicate index page attributes

### Testing

- *(anlz)* cover overflowing entry counts
- *(anlz)* cover oversized string lengths
- *(pdb)* cover too short string lengths
- *(pdb)* cover invalid page indices in index entries
- *(pdb)* cover page index zero
- *(pdb)* cover unexpected row types
- *(pdb)* cover too small page sizes
- *(pdb)* cover excessive page counts
- *(pdb)* cover overfull index pages
- *(pdb)* cover strings with invalid UTF-8
- *(anlz)* cover impossible section sizes

## [0.4.0](https://github.com/Holzhaus/rekordcrate/compare/v0.3.0...v0.4.0) - 2026-12-24

### Bug Fixes

- *(pdb)* adhere to rows alignment to type alignment when writing
- Plain Hotcues being rejected due to cuetype mismatch
- *(pdb)* change padding logic for track rows
- *(pdb)* pass parsing stage of track_page test
- *(pdb)* apply review feedback for 3d5d57c
- *(pdb)* validate row count in RowGroup to avoid silent overflow
- *(pdb)* allow unused method to pass CI
- *(pdb)* pass track_page test by not reversing in present_rows
- *(pdb)* re-add comments removed during merge
- *(pdb)* pass 5 more test_pdb_num_rows* tests
- doctest broken by previous string refactor commit
- *(pdb)* all tests pass + clean up comments
- *(pdb)* apply review feedback for 78ee51c
- *(pdb)* accept review feedback for 969d507
- `genres_page` test offset padding and rowgroup ordering
- *(pdb)* WIP pass artists_page test
- add `ofs_name` field to Album row and correctly (de-)serialize it
- *(pdb)* set fixed 4-byte alignment on labels
- fixup! feat: add `VarOffsetTail` as an abstraction for trailing var-len data
- *(pdb)* set 4-byte alignment for Artwork rows
- *(pdb)* increase struct fields visibility in ext.rs for use in tests
- *(pdb)* add padding field to tag struct
- *(pdb)* set fixed 4-byte alignment for tag rows
- *(pdb)* add mapping for optional NonZero<u32> in ParentId struct
- *(pdb)* explicit pattern matching to avoid extra `clone()`
- *(pdb)* custom `BinWrite` for `IndexPageContent` to comply with binary
- *(pdb)* address feedback by @Swiftb0y
- *(pdb)* only allow PageIndex values less than 0x03FF_FFFF
- Fix various compiler or clippy warnings with Rust 1.90
- *(device)* load_settings, don't fail if settings files are missing
- build status badge/shield
- *(anlz)* change type of `comment` field and capture trailing bytes
- *(xml)* do not error on empty playlist nodes
- *(pdb)* align Ucs2le strings to 4 bytes
- *(cli)* make DumpFormat impl ValueEnum without the json feature
- *(anlz)* Correct waveform data structure bugs and add missing PWVC section
- correct frequency band mapping in waveform previews
- address new clippy error in 1.100

### Dependencies

- *(deps)* bump quick-xml from 0.37.2 to 0.37.5
- *(deps)* bump binrw from 0.14.1 to 0.15.0
- *(deps)* bump quick-xml from 0.37.5 to 0.38.1
- *(deps)* bump modular-bitfield from 0.11.2 to 0.12.0
- *(deps)* bump thiserror from 2.0.15 to 2.0.16
- *(deps)* bump quick-xml from 0.38.1 to 0.38.3
- *(deps)* bump chrono from 0.4.41 to 0.4.42
- *(deps)* bump clap from 4.5.45 to 4.5.47
- *(deps)* bump serde from 1.0.219 to 1.0.224
- *(deps)* bump serde from 1.0.224 to 1.0.226
- *(deps)* bump clap from 4.5.47 to 4.5.48
- *(deps)* bump thiserror from 2.0.16 to 2.0.17
- *(deps)* Update dependencies in `Cargo.lock`
- *(deps)* Update modular-bitfield to 0.13.0
- *(deps)* bump clap from 4.5.49 to 4.5.50
- *(deps)* bump clap from 4.5.50 to 4.5.51
- *(deps)* bump rust-toolchain from 1.90 to 1.91
- *(deps)* bump quick-xml from 0.38.3 to 0.38.4
- *(deps)* bump clap from 4.5.51 to 4.5.52
- *(deps)* bump clap from 4.5.52 to 4.5.53
- *(deps)* bump modular-bitfield from 0.13.0 to 0.13.1
- *(deps)* bump chrono from 0.4.42 to 0.4.43
- *(deps)* bump thiserror from 2.0.17 to 2.0.18
- *(deps)* bump rust-toolchain from 1.91 to 1.94
- *(deps)* bump rust-toolchain from 1.94 to 1.95
- *(deps)* bump binrw from 0.15.0 to 0.15.1
- *(deps)* bump clap from 4.5.53 to 4.6.1
- *(deps)* bump parse-display from 0.10.0 to 0.11.0
- *(deps)* bump quick-xml from 0.38.4 to 0.40.1
- *(deps)* bump chrono from 0.4.43 to 0.4.44
- *(deps)* bump pretty-hex from 0.4.1 to 0.4.2
- *(deps)* bump rust-toolchain from 1.95 to 1.96
- *(deps)* bump binrw from 0.15.1 to 0.15.2
- *(deps)* bump rust-toolchain from 1.96 to 1.98
- *(deps)* bump rust-toolchain from 1.98 to 1.100
- *(deps)* pin dependencies ([#300](https://github.com/Holzhaus/rekordcrate/pull/300))
- *(deps)* lock file maintenance ([#308](https://github.com/Holzhaus/rekordcrate/pull/308))
- *(deps)* update rust crate pretty-hex to v0.5.2
- *(deps)* update rust crate quick-xml to 0.43
- *(deps)* update docker.io/library/rust:1.100-slim-trixie docker digest to ad7ede6 ([#312](https://github.com/Holzhaus/rekordcrate/pull/312))

### Documentation

- *(pdb)* add doc comments for struct fields in ext.rs
- link to upstream Tag row docs in docs
- *(pdb)* enhance documentation for some index page fields
- fix comment for Track enum variant

### Features

- *(pdb)* Implement support for serialization of table pages
- use "clean" buffer in `track_page` test & refactor `DeviceSQLString` construction
- add `artist_page_long` test to cover the 0x64 artist subtype
- get `labels_page` passing
- add `VarOffsetTail` as an abstraction for trailing var-len data
- replace `VarOffsetTail` with `OffsetArray` and add ExplicitPadding
- parse rekordbox exportExt.pdb format
- convert dump-ext-pdb into flag instead with some guessing magic
- *(pdb)* initial index page implementation
- *(pdb)* add methods to create new and empty `IndexEntry` instances
- *(pdb)* parse MenuItem rows (table 17)
- also print playlist content (artist - title) for list-playlists
- *(device)* Add preliminary high-level API for reading settings
- *(cli)* Add command to list settings from device export
- *(device)* Add methods to read playlist entries and tracks
- *(cli)* Add command to export playlists as M3U
- *(pdb)* add History row type
- *(xml)* publicise xml structs
- *(xml)* publicise members
- *(anlz)* add support for 3-band waveforms in 2EX files
- *(anlz)* replace FixedUtf16String with LenPrefixedWideString
- *(pdb)* Encapsulate database reading/writing in a lazy container
- *(setting)* Improve settings ergonomics
- *(xml)* Use proper `NaiveDate` format
- *(xml)* Make fields public
- *(xml)* Parse ratings
- *(xml)* Parse position mark colors
- *(cli)* add JSON output support for dump cmds
- *(pdb)* add row and page writing to Database
- *(pdb)* add defaults module for always-present tables
- *(device)* add DeviceExport
- *(anlz)* add device analysis path calculation
- use anlz hash algorithm when adding a track to a device export
- add hardened container image

### Refactor

- simplify `Page` and `RowGroup` parsing
- fix test `assert_eq!(result, expected)` parameter order
- move `Row::Artist`-specific padding to `Artist` struct
- remove length `assert_eq` from roundtrip tests
- use `VarOffsetTail` for Artist rows
- use `VarOffsetTail` for `Album` struct
- move `VarOffsetTail` to its own module
- add separate row `Subtype` type
- remodel OffsetArray so it can be used with (almost) any type
- Use OffsetArray for Track rows
- Cleanup `pdb/offset_array.rs` a little by reducing duplication
- OffsetArray->OffsetArrayContainer, OffsetArrayImpl->OffsetArray
- outline page test buffers
- *(pdb)* prepare for index page implementation
- *(pdb)* address feedback from @Swiftb0y
- *(pdb)* address NITs from @Swiftb0y
- *(pdb)* rename get_* methods to into_* to align with `std`
- *(pdb)* `#[br(temp, assert/#[bw(calc` -> `#[brw(magic` in structs
- *(pdb)* remove unused methods from `Page` impl
- *(pdb)* address NITs from @Holzhaus and make clippy happy
- *(pdb)* remove unneeded explicit padding from tag rows
- optimize impl fmt::Display for DeviceSQLString
- *(pdb)* rename MenuItem to Menu and add MenuVisibility enum
- *(device)* Add support for PDB and move code from `main`
- *(device)* expose Pdb in DeviceExport and remove wrappers
- *(device)* return track references instead of clones
- *(cli)* use Pdb abstraction for playlist listing
- implement Display for Settings to reduce some duplication
- *(main)* Improve error handling in dump-pdb
- *(xml)* Add `xml` feature flag
- *(xml)* Remove `entries` and rename `tracks` in `Collection`
- *(cli)* propagate serde_json errors instead of panicking
- improve CLI error handling
- shorten syntax of run function removing map_err
- *(pdb)* expose row fields and add RowVariant for ext rows
- *(device)* split into layout, settings and playlist modules
- move anlz path algorithm to device/layout

### Testing

- *(pdb)* add genres_page test
- *(pdb)* add artists_page test
- *(pdb)* move tests to sepparate file
- *(pdb)* fix mistake in artists_page test
- *(pdb)* corrections after moving tests
- *(pdb)* WIP added albums_page test
- *(pdb)* add labels_page test
- *(pdb)* add keys_page test
- *(pdb)* add colors_page test and fix colors padding to pass test
- *(pdb)* add playlist entry row and page tests
- *(pdb)* add playlist tree row and page tests
- *(pdb)* add artwork page test
- *(pdb)* add tag and track_tag page tests
- *(pdb)* add history playlists and entries page tests
- *(pdb)* add `index_page` unit test
- *(pdb)* add tests for Menu row and page
- *(pdb)* add tests for History row
- *(anlz)* add roundtrip test for ExtendedCue with empty comment
- *(xml)* add empty playlist case to XML test data
- add sweep ANLZ fixtures
- split sweep fixture test into one test per file

## [0.3.0] - 2025-01-23

### Bug Fixes

- Always read all 16 rows potential from each row group

### Documentation

- changelog: Fix typo

### Features

- xml: Add support for Rekordbox XML format

### Refactor

- Avoid temporary Vec allocation in assert_pdb_row_count
- Use div_ceil instead of handrolled checked arithmatic
- Improve `BinRead` impl of `RowGroup`

### Testing

- Add regression tests to ensure all rows are read

## [0.2.1] - 2023-11-30

### Bug Fixes

- pdb: Skip reading rows of invalid pages
- pdb: Adhere to rows alignment to type alignment when writing

### Features

- setting: Add method to construct default setting objects
- setting: Derive `Clone` and `Copy` traits for all setting values
- setting: Derive `Clone` for all setting data structs
- setting: Add `Display` implementation for setting values
- pdb: Add Columns table
- pdb: Mark table rows as serializable
- pdb: Implement support for serialization of table pages

### Refactor

- cli: Return `Result` from main method instead of unwrapping

### Testing

- util: Add helper function for passing args to roundtrip tests
- util: Add additional length checks to roundtrip tests
- util: Print useful diffs when `assert_eq!` fails on large blobs

## [0.2.0] - 2022-10-09

- Switch from `nom` to `binrw` to pave the way for serialization support in the future
- Improve documentation and add contribution guide
- Add new command-line interface, which now also offers a way list the playlist tree
- Add support for reading and serializing `*SETTING.DAT` files
- Add more tests
- Various small bug fixes and improvements (e.g., using 8-bit color indices consistently)

## [0.1.0] - 2022-02-10

Initial release.
