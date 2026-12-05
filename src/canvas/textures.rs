use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;

struct Entry {
    handle: Option<TextureHandle>,
    size: [usize; 2],
    stamp: Option<SystemTime>,
}

pub struct Textures {
    root: PathBuf,
    entries: HashMap<String, Entry>,
}

impl Textures {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            entries: HashMap::new(),
        }
    }

    pub fn get(&mut self, ctx: &Context, source: &str) -> Option<(TextureHandle, [usize; 2])> {
        let path = self.resolve(source)?;
        let key = path.to_string_lossy().into_owned();
        let stamp = fs::metadata(&path).and_then(|meta| meta.modified()).ok();

        if let Some(entry) = self.entries.get(&key)
            && entry.stamp == stamp
        {
            return entry.handle.clone().map(|handle| (handle, entry.size));
        }

        let loaded = load(ctx, &key, &path);
        let (handle, size) = match loaded {
            Some((handle, size)) => (Some(handle), size),
            None => (None, [0, 0]),
        };

        self.entries.insert(
            key,
            Entry {
                handle: handle.clone(),
                size,
                stamp,
            },
        );

        handle.map(|handle| (handle, size))
    }

    fn resolve(&self, source: &str) -> Option<PathBuf> {
        if source.is_empty() {
            return None;
        }

        let direct = PathBuf::from(source);
        if direct.is_file() {
            return Some(direct);
        }

        let rooted = self.root.join(source);
        rooted.is_file().then_some(rooted)
    }
}

fn load(ctx: &Context, key: &str, path: &Path) -> Option<(TextureHandle, [usize; 2])> {
    let meta = fs::metadata(path).ok()?;

    if meta.len() > MAX_BYTES {
        return None;
    }

    let bytes = fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = decoded.dimensions();

    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }

    let size = [width as usize, height as usize];
    let pixels = ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    let handle = ctx.load_texture(key, pixels, TextureOptions::LINEAR);

    Some((handle, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_source_resolves_to_nothing() {
        let textures = Textures::new(".build/textures-root");

        assert!(textures.resolve("").is_none());
        assert!(textures.resolve("nowhere.png").is_none());
    }

    #[test]
    fn a_png_is_loaded_once_and_kept_in_the_cache() {
        let dir = PathBuf::from(".build").join("textures-tests");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");

        let pixels = image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]));
        pixels.save(dir.join("dot.png")).expect("png");

        let ctx = Context::default();
        let mut textures = Textures::new(&dir);

        let (handle, size) = textures.get(&ctx, "dot.png").expect("texture");
        assert_eq!(size, [8, 4]);

        let (again, _) = textures.get(&ctx, "dot.png").expect("cached");
        assert_eq!(again.id(), handle.id());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_file_is_remembered_as_unloadable() {
        let dir = PathBuf::from(".build").join("textures-broken");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("bad.png"), b"not a png").expect("write");

        let ctx = Context::default();
        let mut textures = Textures::new(&dir);

        assert!(textures.get(&ctx, "bad.png").is_none());
        assert_eq!(textures.entries.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
