use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::SystemTime;

use egui::{ColorImage, Context, TextureHandle, TextureOptions};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;

type Decoded = (String, Option<ColorImage>, [usize; 2], Option<SystemTime>);

struct Entry {
    handle: Option<TextureHandle>,
    size: [usize; 2],
    stamp: Option<SystemTime>,
}

struct BytesMemo {
    len: usize,
    head: u64,
    tail: u64,
    key: String,
}

pub struct Textures {
    root: PathBuf,
    entries: HashMap<String, Entry>,
    pending: HashSet<String>,
    bytes: HashMap<usize, BytesMemo>,
    sender: Sender<Decoded>,
    receiver: Receiver<Decoded>,
}

impl Textures {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let (sender, receiver) = mpsc::channel();

        Self {
            root: root.into(),
            entries: HashMap::new(),
            pending: HashSet::new(),
            bytes: HashMap::new(),
            sender,
            receiver,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        while let Ok((key, image, size, stamp)) = self.receiver.try_recv() {
            self.pending.remove(&key);

            let handle = image.map(|pixels| ctx.load_texture(&key, pixels, TextureOptions::LINEAR));
            let (handle, size) = match handle {
                Some(handle) => (Some(handle), size),
                None => (None, [0, 0]),
            };

            self.entries.insert(
                key,
                Entry {
                    handle,
                    size,
                    stamp,
                },
            );
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.pending.clear();
        self.bytes.clear();

        while self.receiver.try_recv().is_ok() {}
    }

    #[cfg(test)]
    pub fn loaded(&self, source: &str) -> bool {
        self.entry(source)
            .is_some_and(|entry| entry.handle.is_some())
    }

    #[cfg(test)]
    pub fn settled(&self, source: &str) -> bool {
        self.entry(source).is_some()
    }

    #[cfg(test)]
    fn entry(&self, source: &str) -> Option<&Entry> {
        let path = self.resolve(source)?;
        let key = path.to_string_lossy().into_owned();
        self.entries.get(&key)
    }

    pub fn get(&mut self, source: &str) -> Option<(TextureHandle, [usize; 2])> {
        let path = self.resolve(source)?;
        let key = path.to_string_lossy().into_owned();
        let stamp = fs::metadata(&path).and_then(|meta| meta.modified()).ok();

        if let Some(entry) = self.entries.get(&key)
            && entry.stamp == stamp
        {
            return entry.handle.clone().map(|handle| (handle, entry.size));
        }

        if self.pending.insert(key.clone()) {
            let sender = self.sender.clone();

            rayon::spawn(move || {
                let (image, size) = decode(&path);
                let _ = sender.send((key, image, size, stamp));
            });
        }

        None
    }

    pub fn get_bytes(&mut self, data: &[u8]) -> Option<(TextureHandle, [usize; 2])> {
        let key = self.bytes_memo(data);

        if let Some(entry) = self.entries.get(&key) {
            return entry.handle.clone().map(|handle| (handle, entry.size));
        }

        if self.pending.insert(key.clone()) {
            let sender = self.sender.clone();
            let data = data.to_vec();

            rayon::spawn(move || {
                let (image, size) = decode_bytes(&data);
                let _ = sender.send((key, image, size, None));
            });
        }

        None
    }

    fn bytes_memo(&mut self, data: &[u8]) -> String {
        let len = data.len();
        let start = sample(data, 0, (len / 1024).max(1));
        let end = sample(data, len.saturating_sub(8), 1);
        let slot = data.as_ptr() as usize;

        if let Some(memo) = self.bytes.get(&slot)
            && memo.len == len
            && memo.head == start
            && memo.tail == end
        {
            return memo.key.clone();
        }

        let key = bytes_key(data);

        if self.bytes.len() > 64 {
            self.bytes.clear();
        }

        self.bytes.insert(
            slot,
            BytesMemo {
                len,
                head: start,
                tail: end,
                key: key.clone(),
            },
        );

        key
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

fn bytes_key(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

    for byte in data {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    format!("bytes:{hash:016x}:{}", data.len())
}

fn sample(data: &[u8], start: usize, stride: usize) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut index = start;

    while index < data.len() {
        hash ^= data[index] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        index += stride;
    }

    hash
}

fn decode(path: &Path) -> (Option<ColorImage>, [usize; 2]) {
    let Some(meta) = fs::metadata(path).ok() else {
        return (None, [0, 0]);
    };

    if meta.len() > MAX_BYTES {
        return (None, [0, 0]);
    }

    let Some(bytes) = fs::read(path).ok() else {
        return (None, [0, 0]);
    };

    decode_bytes(&bytes)
}

fn decode_bytes(bytes: &[u8]) -> (Option<ColorImage>, [usize; 2]) {
    if bytes.len() as u64 > MAX_BYTES {
        return (None, [0, 0]);
    }

    let Some(decoded) = image::load_from_memory(bytes).ok().map(|image| image.to_rgba8()) else {
        return (None, [0, 0]);
    };

    let (width, height) = decoded.dimensions();

    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return (None, [0, 0]);
    }

    let size = [width as usize, height as usize];
    let pixels = ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());

    (Some(pixels), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(
        textures: &mut Textures,
        ctx: &Context,
        source: &str,
    ) -> Option<(TextureHandle, [usize; 2])> {
        for _ in 0..400 {
            textures.poll(ctx);

            if let Some(loaded) = textures.get(source) {
                return Some(loaded);
            }

            if textures.settled(source) {
                return None;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        None
    }

    #[test]
    fn a_missing_source_resolves_to_nothing() {
        let textures = Textures::new(".build/textures-root");

        assert!(textures.resolve("").is_none());
        assert!(textures.resolve("nowhere.png").is_none());
    }

    #[test]
    fn a_png_is_decoded_off_the_ui_thread_and_kept_in_the_cache() {
        let dir = PathBuf::from(".build").join("textures-tests");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");

        let pixels = image::RgbaImage::from_pixel(8, 4, image::Rgba([10, 20, 30, 255]));
        pixels.save(dir.join("dot.png")).expect("png");

        let ctx = Context::default();
        let mut textures = Textures::new(&dir);

        assert!(textures.get("dot.png").is_none());
        assert!(!textures.loaded("dot.png"));

        let (handle, size) = wait(&mut textures, &ctx, "dot.png").expect("texture");
        assert_eq!(size, [8, 4]);
        assert!(textures.loaded("dot.png"));

        let (again, _) = textures.get("dot.png").expect("cached");
        assert_eq!(again.id(), handle.id());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bytes_are_decoded_without_a_file() {
        let ctx = Context::default();
        let mut textures = Textures::new(".build/textures-bytes");
        let pixels = image::RgbaImage::from_pixel(6, 3, image::Rgba([10, 20, 30, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        pixels
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("encode");
        let data = png.into_inner();

        for _ in 0..400 {
            textures.poll(&ctx);

            if let Some((handle, size)) = textures.get_bytes(&data) {
                assert_eq!(size, [6, 3]);

                let (again, _) = textures.get_bytes(&data).expect("cached");
                assert_eq!(again.id(), handle.id());
                return;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        panic!("texture");
    }

    #[test]
    fn the_bytes_key_is_memoized_per_buffer() {
        let mut textures = Textures::new(".build/textures-bytes");
        let data = vec![3u8; 4096];

        assert_eq!(textures.bytes_memo(&data), textures.bytes_memo(&data));
    }

    #[test]
    fn a_changed_buffer_gets_a_new_key() {
        let mut textures = Textures::new(".build/textures-bytes");
        let mut data = vec![7u8; 4096];
        let before = textures.bytes_memo(&data);

        data[0] = 9;
        let after = textures.bytes_memo(&data);

        assert_ne!(before, after);
    }

    #[test]
    fn a_closed_project_forgets_the_bytes_keys() {
        let mut textures = Textures::new(".build/textures-bytes");
        let data = vec![5u8; 512];
        let key = textures.bytes_memo(&data);

        textures.clear();

        assert!(textures.bytes.is_empty(), "{key}");
    }

    #[test]
    #[ignore = "benchmark, run with --ignored --nocapture"]
    fn bytes_memo_cost() {
        let mut textures = Textures::new(".build/textures-bytes");
        let data = vec![42u8; 1_228_800];
        let mark = std::time::Instant::now();
        textures.bytes_memo(&data);
        let first = mark.elapsed().as_secs_f64() * 1000.0;
        let mark = std::time::Instant::now();

        for _ in 0..60 {
            textures.bytes_memo(&data);
        }

        println!(
            "bytes_memo_cost: first {first:.2} ms, 60 repeats {:.2} ms",
            mark.elapsed().as_secs_f64() * 1000.0
        );
    }

    #[test]
    fn broken_bytes_settle_as_unloadable() {
        let ctx = Context::default();
        let mut textures = Textures::new(".build/textures-bytes");
        let data = b"not an image";
        textures.get_bytes(data);

        for _ in 0..400 {
            textures.poll(&ctx);

            if textures
                .entries
                .get(&bytes_key(data))
                .is_some_and(|entry| entry.handle.is_none())
            {
                assert!(textures.get_bytes(data).is_none());
                assert_eq!(textures.entries.len(), 1);
                return;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        panic!("no entry");
    }

    #[test]
    fn a_broken_file_is_remembered_as_unloadable() {
        let dir = PathBuf::from(".build").join("textures-broken");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("bad.png"), b"not a png").expect("write");

        let ctx = Context::default();
        let mut textures = Textures::new(&dir);

        assert!(wait(&mut textures, &ctx, "bad.png").is_none());
        assert_eq!(textures.entries.len(), 1);
        assert!(!textures.loaded("bad.png"));

        let _ = fs::remove_dir_all(&dir);
    }
}
