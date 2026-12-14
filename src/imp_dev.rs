use std::{io, marker::PhantomData, path::{Component, Path, PathBuf}, sync::Arc};

use ahash::{HashMap, HashMapExt};
use bytes::Bytes;

use crate::{
    builder::EntryBuilderKind,
    Asset, BuildError, Builder, DataSource, Modifier, ModifierContext, SplitGlob,
};


#[derive(Debug, Clone)]
pub(crate) struct AssetsInner(Arc<AssetsEvenMoreInner>);

#[derive(Debug, Clone)]
pub(crate) struct AssetsEvenMoreInner {
    /// All specified assets, but not yet loaded.
    assets: HashMap<String, (DataSource, Modifier)>,

    /// List of glob patterns that were added. This is only relevant for the dev
    /// mode where we want to be able to load files dynamically in `get` that
    /// were not present during build or prepare-time.
    ///
    /// Sorted by the length of `http_prefix`, starting with the longest.
    globs: Vec<DevGlobEntry>,
}

#[derive(Debug, Clone)]
struct DevGlobEntry {
    http_prefix: String,
    glob: SplitGlob,
    modifier: Modifier,
    base_path: &'static Path,
}

impl AssetsInner {
    pub(crate) async fn build(builder: Builder<'_>) -> Result<Self, BuildError> {
        // Collect all glob entries we have.
        let mut globs: Vec<_> = builder.assets.iter().filter_map(|ab| {
            if let EntryBuilderKind::Glob { http_prefix, glob, base_path, .. } = &ab.kind {
                Some(DevGlobEntry {
                    http_prefix: http_prefix.clone().into_owned(),
                    glob: glob.clone(),
                    modifier: ab.modifier.clone(),
                    base_path: Path::new(*base_path),
                })
            } else {
                None
            }
        }).collect();

        // The most specific (longest) prefix should be tried first.
        globs.sort_by_key(|g| std::cmp::Reverse(g.http_prefix.len()));

        // Collect all files we know about.
        let mut assets = HashMap::with_capacity(builder.assets.len());
        for ab in builder.assets {
            match ab.kind {
                EntryBuilderKind::Single { http_path, source } => {
                    assets.insert(http_path.into_owned(), (source, ab.modifier));
                }
                EntryBuilderKind::Glob { http_prefix, files, .. } => {
                    for file in files {
                        assets.insert(
                            file.http_path(&http_prefix),
                            (file.source, ab.modifier.clone()),
                        );
                    }
                }
            }
        }

        Ok(Self(Arc::new(AssetsEvenMoreInner { assets, globs })))
    }

    pub(crate) fn get(&self, http_path: &str) -> Option<Asset> {
        self.0.assets.get(http_path)
            .cloned()
            // In dev mode, we also check if the requested file matches a glob
            // and if so, we check the file system.
            .or_else(|| {
                self.0.match_globs(http_path)
                    .filter(|(path, _)| path.exists())
                    .map(|(path, modifier)| (DataSource::File(path), modifier))
            })
            .map(|(source, modifier)| Asset(AssetInner {
                source,
                modifier,
                assets: self.0.clone(),
            }))
    }

    pub(crate) fn len(&self) -> usize {
        self.0.assets.len()
    }

    pub(crate) fn iter(&self) -> impl '_ + Iterator<Item = (&str, Asset)> {
        self.0.assets.keys().flat_map(move |key| self.get(key).map(|a| (&**key, a)))
    }
}

impl AssetsEvenMoreInner {
    fn match_globs(&self, http_path: &str) -> Option<(PathBuf, Modifier)> {
        // Match like the glob walk at compile time: `*`, `?` and `[...]` do not
        // match `/`.
        let options = glob::MatchOptions {
            require_literal_separator: true,
            ..glob::MatchOptions::new()
        };

        self.globs.iter().find_map(|item| {
            http_path.strip_prefix(&item.http_prefix)
                // Only allow normal path segments to prevent path traversal
                // (e.g. via `..` or absolute paths) outside of the base path.
                .filter(|suffix| {
                    Path::new(suffix).components().all(|c| matches!(c, Component::Normal(_)))
                })
                .filter(|suffix| item.glob.suffix.matches_with(suffix, options))
                .map(|suffix| (
                    item.base_path.join(item.glob.prefix).join(suffix),
                    item.modifier.clone(),
                ))
        })
    }
}


/// An asset.
///
/// Very cheap to clone (in prod mode anyway, which is the only thing that
/// matters).
#[derive(Debug, Clone)]
pub(crate) struct AssetInner {
    source: DataSource,
    modifier: Modifier,
    assets: Arc<AssetsEvenMoreInner>,
}

impl AssetInner {
    /// Returns the contents of this asset. Will be loaded from the file system
    /// in dev mode, potentially returning IO errors. In prod mode, the file
    /// contents are already loaded and this method always returns `Ok(_)`.
    pub(crate) async fn content(&self) -> Result<Bytes, io::Error> {
        let bytes = self.source.load().await.map_err(|(e, _)| e)?;

        // Apply modifications, if specified.
        let modified =  match &self.modifier {
            Modifier::None => bytes,

            // Since in dev mode, hashed paths are not used, no
            // modifications are necessary.
            Modifier::PathFixup(_) => bytes,

            // The `PathMap::empty()` might allocate but we are in dev mode,
            // we don't care.
            Modifier::Custom { f, deps } => f(bytes, ModifierContext {
                declared_deps: &deps,
                inner: ModifierContextInner {
                    assets: self.assets.clone(),
                    _dummy: PhantomData,
                },
            }),
        };

        Ok(modified)
    }

    pub(crate) fn is_filename_hashed(&self) -> bool {
        false
    }
}


#[derive(Debug)]
pub(crate) struct ModifierContextInner<'a> {
    assets: Arc<AssetsEvenMoreInner>,
    _dummy: PhantomData<&'a ()>,
}

impl<'a> ModifierContextInner<'a> {
    pub(crate) fn resolve_path<'b>(&'b self, path: &'b str) -> Option<&'b str> {
        if self.assets.assets.contains_key(path) || self.assets.match_globs(path).is_some() {
            Some(path)
        } else {
            None
        }
    }
}


#[cfg(test)]
mod tests {
    use std::path::Path;
    use crate::{Assets, EmbeddedGlob};

    #[tokio::test]
    async fn glob_longest_prefix_first() {
        static OUTER: EmbeddedGlob = EmbeddedGlob {
            pattern: "**/*.svg",
            files: &[],
            base_path: "/outer",
        };
        static INNER: EmbeddedGlob = EmbeddedGlob {
            pattern: "*.svg",
            files: &[],
            base_path: "/inner",
        };

        let mut builder = Assets::builder();
        builder.add_embedded_glob("static/", &OUTER);
        builder.add_embedded_glob("static/icons/", &INNER);
        let assets = builder.build().await.unwrap();

        let (path, _) = assets.0.0.match_globs("static/icons/a.svg").unwrap();
        assert_eq!(path, Path::new("/inner/a.svg"));

        let (path, _) = assets.0.0.match_globs("static/foo/a.svg").unwrap();
        assert_eq!(path, Path::new("/outer/foo/a.svg"));
    }
}
