//! Keep the filename in saved documents independent of Flutter's URI encoding.
use percent_encoding::percent_decode_str;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

const FLUTTER_FONTS: &str = "packages/handwriting_assets/font_assets";

#[derive(Clone, Debug)]
pub enum FontDirectory {
    Plain(PathBuf),
    Flutter(PathBuf),
}

impl FontDirectory {
    /// Resolve only an installed bundle. Explicit overrides and development paths are plain.
    pub fn installed(root: &Path) -> Option<Self> {
        let legacy = root.join("font_assets");
        if legacy.is_dir() {
            return Some(Self::Plain(legacy));
        }
        if !root.join("VERSION").is_file() {
            return None;
        }
        // Standalone services can be installed anywhere, including a directory named backend.
        let web = root.join("web/assets").join(FLUTTER_FONTS);
        if web.is_dir() {
            return Some(Self::Flutter(web));
        }
        if !root.ends_with("backend") {
            return None;
        }
        let bundle = root.parent()?;
        let data = bundle.join("data/flutter_assets").join(FLUTTER_FONTS);
        if data.is_dir() {
            return Some(Self::Flutter(data));
        }
        if !bundle.ends_with("Resources") {
            return None;
        }
        let fonts = bundle
            .parent()?
            .join("Frameworks/App.framework/Resources/flutter_assets")
            .join(FLUTTER_FONTS);
        fonts.is_dir().then_some(Self::Flutter(fonts))
    }

    pub fn path(&self) -> &Path {
        match self {
            Self::Plain(dir) | Self::Flutter(dir) => dir,
        }
    }

    /// Index actual directory entries. Never use a decoded label as a filesystem path.
    pub fn files(&self, accepts: impl Fn(&str) -> bool) -> io::Result<BTreeMap<String, PathBuf>> {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(fs::canonicalize(self.path())?)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let Ok(mut name) = entry.file_name().into_string() else {
                continue;
            };
            if matches!(self, Self::Flutter(_)) {
                name = percent_decode_str(&name)
                    .decode_utf8()
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
                    .into_owned();
                if name.contains(['/', '\\', '\0']) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Invalid Flutter font name",
                    ));
                }
            }
            if accepts(&name) && files.insert(name, entry.path()).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Ambiguous Flutter font name",
                ));
            }
        }
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn installed_layouts_preserve_names_order_and_file_contents() {
        for (binary, assets) in [
            ("Panache/backend", "Panache/data/flutter_assets"),
            ("Resources/backend", "Resources/data/flutter_assets"),
            (
                "versions/1.0-1/backend",
                "versions/1.0-1/data/flutter_assets",
            ),
            (
                "Contents/Resources/backend",
                "Contents/Frameworks/App.framework/Resources/flutter_assets",
            ),
            ("service", "service/web/assets"),
            ("backend", "backend/web/assets"),
        ] {
            let tmp = tempdir().unwrap();
            let root = tmp.path().join(binary);
            let fonts = tmp.path().join(assets).join(FLUTTER_FONTS);
            fs::create_dir_all(&root).unwrap();
            fs::create_dir_all(&fonts).unwrap();
            fs::write(root.join("VERSION"), "1.0.0").unwrap();
            fs::write(fonts.join("%E4%BA%91.ttf"), b"cloud").unwrap();
            fs::write(fonts.join("100%25.ttf"), b"percent").unwrap();
            fs::write(fonts.join(".gitkeep"), []).unwrap();
            let files = FontDirectory::installed(&root)
                .unwrap()
                .files(|n| n.ends_with(".ttf"))
                .unwrap();
            assert_eq!(
                files.keys().map(String::as_str).collect::<Vec<_>>(),
                ["100%.ttf", "云.ttf"]
            );
            assert_eq!(fs::read(&files["云.ttf"]).unwrap(), b"cloud");
            assert_eq!(fs::read(&files["100%.ttf"]).unwrap(), b"percent");
        }
    }

    #[test]
    fn explicit_and_legacy_directories_use_literal_names() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("font_assets");
        fs::create_dir_all(root.join("web/assets").join(FLUTTER_FONTS)).unwrap();
        assert!(FontDirectory::installed(root).is_none());
        fs::write(root.join("VERSION"), "1.0.0").unwrap();
        assert!(FontDirectory::Plain(dir.clone()).files(|_| true).is_err());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("%41.ttf"), b"literal").unwrap();
        let files = FontDirectory::installed(root)
            .unwrap()
            .files(|_| true)
            .unwrap();
        assert!(files.contains_key("%41.ttf"));
    }

    #[test]
    fn encoded_separators_invalid_utf8_and_duplicate_logical_names_are_rejected() {
        for name in ["..%2Foutside.ttf", "..%5Coutside.ttf", "%FF.ttf", "%41.ttf"] {
            let tmp = tempdir().unwrap();
            fs::write(tmp.path().join("A.ttf"), []).unwrap();
            fs::write(tmp.path().join(name), []).unwrap();
            let err = FontDirectory::Flutter(tmp.path().into())
                .files(|_| true)
                .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        }
    }
}
