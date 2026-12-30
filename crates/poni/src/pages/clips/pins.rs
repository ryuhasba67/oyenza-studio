//! One atomic, user-encrypted file per pin. Only previews stay in the open page.
use crate::services::{media, secret};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use windows::core::{Interface, GUID};
use windows::ApplicationModel::DataTransfer::{ClipboardHistoryItem, DataPackage, DataPackageView, StandardDataFormats};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};

// media's existing stream limit is 16 MiB. Leave room for text and DPAPI.
const MAX_FILE: u64 = 24 << 20;

pub(super) struct Content {
    pub text: String,
    pub bitmap: Vec<u8>,
}

impl Content {
    pub fn read(item: &ClipboardHistoryItem) -> Option<Self> {
        Self::from_view(&item.Content().ok()?)
    }

    fn from_view(data: &DataPackageView) -> Option<Self> {
        // A provider can advertise a second format and then fail to supply it.
        // Keep the usable representation, as in the Windows history preview.
        let text = data.Contains(&StandardDataFormats::Text().ok()?).unwrap_or(false).then(|| {
            Some(media::clipboard_result(&data.GetTextAsync().ok()?).ok()?.to_string())
        }).flatten().unwrap_or_default();
        let bitmap = data.Contains(&StandardDataFormats::Bitmap().ok()?).unwrap_or(false).then(|| {
            let stream = media::clipboard_result(&data.GetBitmapAsync().ok()?).ok()?;
            media::clipboard_bitmap(&stream.cast().ok()?)
        }).flatten().unwrap_or_default();
        (!text.is_empty() || !bitmap.is_empty()).then_some(Self { text, bitmap })
    }

    // Version, UTF-8 length, UTF-8 text, original encoded image stream.
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(8 + self.text.len() + self.bitmap.len());
        bytes.extend_from_slice(b"OPC1");
        bytes.extend_from_slice(&(self.text.len() as u32).to_le_bytes());
        bytes.extend_from_slice(self.text.as_bytes());
        bytes.extend_from_slice(&self.bitmap);
        bytes
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let body = bytes.strip_prefix(b"OPC1")?;
        let len = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
        let (text, bitmap) = body.get(4..)?.split_at_checked(len)?;
        if text.is_empty() && bitmap.is_empty() { return None; }
        Some(Self { text: std::str::from_utf8(text).ok()?.to_owned(), bitmap: bitmap.to_vec() })
    }

    pub fn key(&self) -> [u8; 32] {
        // Avoid copying an entire bitmap just to identify duplicate history rows.
        let mut hash = poni_core::sha256::Sha256::new();
        hash.update(&(self.text.len() as u64).to_le_bytes());
        hash.update(self.text.as_bytes());
        hash.update(&self.bitmap);
        hash.finish()
    }

    pub fn package(&self) -> windows::core::Result<DataPackage> {
        let data = DataPackage::new()?;
        if !self.text.is_empty() {
            data.SetText(&self.text.as_str().into())?;
        }
        if !self.bitmap.is_empty() {
            let stream = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&stream)?;
            writer.WriteBytes(&self.bitmap)?;
            if writer.StoreAsync()?.get()? as usize != self.bitmap.len() {
                return Err(windows::Win32::Foundation::E_FAIL.into());
            }
            writer.DetachStream()?;
            stream.Seek(0)?;
            data.SetBitmap(&RandomAccessStreamReference::CreateFromStream(&stream)?)?;
        }
        Ok(data)
    }
}

pub(super) fn dir() -> PathBuf {
    crate::paths::cache_dir().join("clipboard-pins")
}

pub(super) fn paths(root: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        result => result?,
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "pin") && entry.file_type()?.is_file() {
            files.push(path);
        }
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    Ok(files)
}

pub(super) fn save(root: &Path, content: &Content) -> io::Result<PathBuf> {
    write_pin(root, &secret::protect(&content.encode())?)
}

fn write_pin(root: &Path, sealed: &[u8]) -> io::Result<PathBuf> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let id = GUID::new().map_err(io::Error::other)?;
    let path = root.join(format!("{stamp:032}-{id:?}.pin"));
    if sealed.len() as u64 > MAX_FILE { return Err(io::ErrorKind::InvalidData.into()); }
    poni_core::store::write_bytes_atomic(&path, sealed)?;
    Ok(path)
}

pub(super) fn load(path: &Path) -> Option<Content> {
    Content::decode(&secret::unprotect(&read_pin(path)?).ok()?)
}

fn read_pin(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_FILE { return None; }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Content {
        Content {
            text: "Ghim 😀\r\n".repeat(900),
            bitmap: crate::png::encode_rgba(2, 1, &[10, 20, 30, 255, 50, 60, 70, 255]),
        }
    }

    #[test]
    fn pin_format_and_atomic_files_survive_a_fresh_listing() {
        let root = std::env::temp_dir().join(format!("oyenza-test-{:?}", GUID::new().unwrap()));
        assert!(paths(&root).unwrap().is_empty());
        let mut data = sample();
        let original = data.key();
        // Exercise the disk and codec layers independently of the OS key store.
        let a = write_pin(&root, &data.encode()).unwrap();
        data.text.push('!');
        assert_ne!(original, data.key());
        let b = write_pin(&root, &data.encode()).unwrap();
        fs::write(root.join("ignored.pin.tmp"), b"interrupted").unwrap();
        assert_eq!(paths(&root).unwrap().len(), 2);
        secret::delete(&b).unwrap();
        let files = paths(&root).unwrap();
        assert_eq!(files, [a]);
        let restored = Content::decode(&read_pin(&files[0]).unwrap()).unwrap();
        assert_eq!(restored.text, sample().text);
        assert_eq!(restored.bitmap, data.bitmap);
        for bytes in [b"".as_slice(), b"OPC1", b"OPC1\0\0\0\0", b"OPC1\xff\xff\xff\xff", b"OPC1\x01\0\0\0\xff"] {
            assert!(Content::decode(bytes).is_none());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn windows_data_package_preserves_full_text_and_bitmap_without_copying_to_clipboard() {
        let _com = crate::services::http::MtaGuard::new();
        for data in [sample(), Content { bitmap: vec![], ..sample() }, Content { text: String::new(), ..sample() }] {
            let package = data.package().unwrap();
            let restored = Content::from_view(&package.GetView().unwrap()).unwrap();
            assert_eq!(restored.text, data.text);
            assert_eq!(restored.bitmap, data.bitmap);
        }
        assert!(Content::from_view(&DataPackage::new().unwrap().GetView().unwrap()).is_none());
    }

    #[test]
    fn unreadable_pin_is_reported_and_left_in_place() {
        let root = std::env::temp_dir().join(format!("oyenza-test-{:?}", GUID::new().unwrap()));
        let path = write_pin(&root, b"damaged").unwrap();
        let (items, failed) = super::super::read_pins(&root);
        assert!(failed && items.is_empty());
        assert_eq!(fs::read(&path).unwrap(), b"damaged");
        secret::delete(&path).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn encrypted_pin_reopens_without_windows_history() {
        let root = std::env::temp_dir().join(format!("oyenza-test-{:?}", GUID::new().unwrap()));
        let data = sample();
        let path = save(&root, &data).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(!bytes.windows(data.text.len()).any(|b| b == data.text.as_bytes()));
        let (items, failed) = super::super::read_pins(&root);
        assert!(!failed);
        assert_eq!(items.len(), 1);
        assert!(items[0].pinned());
        assert_eq!(items[0].key, data.key());
        assert!(items[0].toggle());
        assert!(paths(&root).unwrap().is_empty());
        fs::remove_dir(root).unwrap();
    }
}
