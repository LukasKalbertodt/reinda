# Changelog

All notable changes to this project will be documented in this file.


## [Unreleased]


## [0.3.1] - 2026-12-14
- Add `EmbeddedFile::load` to get a file's contents in both dev and prod mode.
- Panic when adding a single file with an empty HTTP path or one ending in `/` (`add_file`, `add_embedded_file` and `add_embedded`).
  Such assets were unreachable, usually caused by passing a prefix (like for globs) instead of the full path.
- Fix path traversal in dev mode: requests with `..` segments or absolute paths could load files outside the base path via glob entries.
- Fix glob matching in dev mode being inconsistent with prod mode: `*`, `?` and `[...]` no longer match `/` (e.g. `icons/*.svg` matched `icons/sub/a.svg` only in dev mode).
- Fix dev mode trying globs in insertion order instead of most specific (longest) HTTP prefix first.
- Fix `with_path_fixup` corrupting paths that are a prefix of another path (e.g. `foo.js` inside `foo.js.map`).
- `Debug` impls no longer print entire file contents, only their length.
- Remove unused dependency `thiserror` and tokio feature `io-util`.
- Update `litrs` to v1.0 (internal dependency of the proc macro).
- Fix various typos and errors in docs.


## [0.3.0] - 2024-05-15
In this release, most of the crate was rewritten to be more flexible and allow wildcard embeds.
You probably can best learn the API completely anew. Here are just some changes:

- Assets are configured at runtime via `Builder` now, not inside the macro.
- Rename `assets!` to `embed!`
- You only have to mention files in proc macro that you actually need to embed. You can specify additional ones later.
- Remove template feature: use "modifier" for that, which gives you more control, not having to use reinda's (old) weird template syntax.
- Add `print_stats` to show information about embedded files at compile time
- Rename `debug-is-prod` feature to `always-prod`
- Switch from `flate2` to `brotli` for compression.
- Remove ability to include assets in other assets.
- Internal: remove `reinda-core` crate


## [0.2.1] - 2023-04-17
- Update dependencies (none of these are exposed in the API, so a minor version bump is sufficient).

## [0.2.0] - 2021-01-27
### Added
- Add Cargo-feature `debug-is-prod` which enables prod mode (embedding, hashes,
  ...) when compiling in debug mode, too.
- `Info::is_filename_hashed`
- `Assets::lookup`
- Add Cargo-feature `compress` (enabled by default) to compress embedded data to
  shrink binary size. Compression via `flate2`.

### Changed
- **Breaking**: Make field of `AssetId` private
- **Breaking**: Change `Assets::asset_info` to panic instead of returning `None`
- Potentially breaking: Make filename hashing optional with Cargo-feature `hash` which is enabled by default
- **Breaking**: `prepend` and `append` now take byte string literals instead of normal string literal
- Potentially breaking: Check template syntax and includes at compile time in prod mode.

### Fixed
- Fix bug in filename hashing (forgot to add `/` between parents and file)
- Fix bug in include resolution

## 0.1.0 - 2021-01-22
### Added
- Everything


[Unreleased]: https://github.com/LukasKalbertodt/reinda/compare/v0.3.1...HEAD
[0.3.1]: https://github.com/LukasKalbertodt/reinda/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/LukasKalbertodt/reinda/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/LukasKalbertodt/reinda/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/LukasKalbertodt/reinda/compare/v0.1.0...v0.2.0
