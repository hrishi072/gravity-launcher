//! Unpacks verified packages as root.
//!
//! The content has already matched Google's checksum, but it is still handled
//! as hostile: files are created with O_EXCL inside a fresh folder, symlinks
//! are written last and never below another symlink, and setuid bits, device
//! nodes and escaping paths are never reproduced.

use crate::{
    error::{Error, IoContext, Result},
    release::Format,
};
use backhand::{FilesystemReader, InnerNode};
use std::{
    collections::HashSet,
    fs::{self, File, Permissions},
    io::{self, BufReader, Read, Seek, SeekFrom},
    os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink},
    path::{Component, Path, PathBuf},
};

const MAX_UNPACKED_BYTES: u64 = 6 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 300_000;

/// Unpacks into `dest`, which must not exist yet.
pub fn unpack(package: &mut File, format: Format, dest: &Path) -> Result<()> {
    package.seek(SeekFrom::Start(0)).ctx(|| "could not read the package".into())?;
    let mut tree = Tree::new(dest)?;
    match format {
        Format::TarGzFlat => untar(package, 0, &mut tree)?,
        Format::TarGzFolder => untar(package, 1, &mut tree)?,
        Format::AppImage => unsquash(package, &mut tree)?,
    }
    tree.finish()
}

fn broken(e: impl ToString) -> Error {
    Error::Archive(e.to_string())
}

fn untar(package: &mut File, strip: usize, tree: &mut Tree) -> Result<()> {
    use tar::EntryType;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(BufReader::new(package)));
    for entry in archive.entries().map_err(broken)? {
        let mut entry = entry.map_err(broken)?;
        let path = safe_path(&entry.path().map_err(broken)?)?;
        let path: PathBuf = path.components().skip(strip).collect();
        let mode = entry.header().mode().map_err(broken)?;
        match entry.header().entry_type() {
            EntryType::Directory => tree.dir(&path)?,
            EntryType::Regular | EntryType::Continuous => tree.file(&path, mode, &mut entry)?,
            EntryType::Symlink => {
                let target = entry.link_name().map_err(broken)?.ok_or_else(|| broken("link without a target"))?;
                tree.link(&path, &target)?;
            }
            EntryType::XGlobalHeader => {}
            other => return Err(broken(format!("unsupported entry {} ({other:?})", path.display()))),
        }
    }
    Ok(())
}

fn unsquash(package: &mut File, tree: &mut Tree) -> Result<()> {
    let offset = elf_end(package).map_err(|_| broken("not an AppImage"))?;
    let fs = FilesystemReader::from_reader_with_offset(BufReader::new(package), offset).map_err(broken)?;
    for node in fs.files() {
        let path = safe_path(node.fullpath.strip_prefix("/").unwrap_or(&node.fullpath))?;
        match &node.inner {
            InnerNode::Dir(_) => tree.dir(&path)?,
            InnerNode::File(f) => {
                tree.file(&path, node.header.permissions.into(), &mut fs.file(f).reader())?;
            }
            InnerNode::Symlink(l) => tree.link(&path, &l.link)?,
            _ => return Err(broken(format!("unsupported entry {}", path.display()))),
        }
    }
    Ok(())
}

/// An AppImage is an ELF program with a squashfs image appended. The image
/// starts where the ELF section header table ends.
fn elf_end(file: &mut File) -> io::Result<u64> {
    let mut h = [0u8; 64];
    file.seek(SeekFrom::Start(0))?;
    file.read_exact(&mut h)?;
    if &h[..6] != b"\x7fELF\x02\x01" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let table = u64::from_le_bytes([h[40], h[41], h[42], h[43], h[44], h[45], h[46], h[47]]);
    let entry_size = u64::from(u16::from_le_bytes([h[58], h[59]]));
    let entries = u64::from(u16::from_le_bytes([h[60], h[61]]));
    table.checked_add(entry_size * entries).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

/// Accepts only plain relative paths.
fn safe_path(path: &Path) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return Err(broken(format!("unsafe path {}", path.display()))),
        }
    }
    Ok(out)
}

struct Tree<'a> {
    root: &'a Path,
    links: Vec<(PathBuf, PathBuf)>,
    entries: usize,
    bytes: u64,
}

impl<'a> Tree<'a> {
    fn new(root: &'a Path) -> Result<Self> {
        fs::create_dir(root).ctx(|| format!("could not create {}", root.display()))?;
        set_mode(root, 0o755)?;
        Ok(Tree { root, links: Vec::new(), entries: 0, bytes: 0 })
    }

    fn count(&mut self) -> Result<()> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(broken("too many files"));
        }
        Ok(())
    }

    fn dir(&mut self, path: &Path) -> Result<()> {
        self.count()?;
        let mut full = self.root.to_owned();
        for part in path.components() {
            full.push(part);
            match fs::create_dir(&full) {
                // Explicit mode, because root's umask may be 077.
                Ok(()) => set_mode(&full, 0o755)?,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && full.is_dir() => {}
                Err(e) => return Err(e).ctx(|| format!("could not create {}", full.display())),
            }
        }
        Ok(())
    }

    fn file(&mut self, path: &Path, mode: u32, content: &mut dyn Read) -> Result<()> {
        if let Some(parent) = path.parent() {
            self.dir(parent)?;
        }
        let full = self.root.join(path);
        let context = || format!("could not write {}", full.display());
        let mut out = File::options().write(true).create_new(true).mode(0o600).open(&full).ctx(context)?;
        let left = MAX_UNPACKED_BYTES - self.bytes;
        let written = io::copy(&mut content.take(left + 1), &mut out).ctx(context)?;
        if written > left {
            return Err(broken("the unpacked size is larger than expected"));
        }
        self.bytes += written;
        // Only the executable bit survives. This drops setuid on purpose.
        set_mode(&full, if mode & 0o111 != 0 { 0o755 } else { 0o644 })
    }

    fn link(&mut self, path: &Path, target: &Path) -> Result<()> {
        self.count()?;
        // `..` is allowed only at the start and only up to the root. After a
        // name it could follow another link and climb from there, which cannot
        // be judged from the text. `finish` guarantees that the folder holding
        // the link is a real one, so counting its depth is exact.
        let mut depth = path.components().count().saturating_sub(1);
        let mut descending = false;
        for c in target.components() {
            match c {
                Component::Normal(_) => descending = true,
                Component::CurDir => {}
                Component::ParentDir if depth > 0 && !descending => depth -= 1,
                _ => return Err(broken(format!("link {} may point outside the package", path.display()))),
            }
        }
        self.links.push((path.to_owned(), target.to_owned()));
        Ok(())
    }

    fn finish(mut self) -> Result<()> {
        let links = std::mem::take(&mut self.links);
        let names: HashSet<PathBuf> = links.iter().map(|(path, _)| path.clone()).collect();
        for (path, target) in links {
            if path.ancestors().skip(1).any(|folder| names.contains(folder)) {
                return Err(broken(format!("{} is placed below a link", path.display())));
            }
            if let Some(parent) = path.parent() {
                self.dir(parent)?;
            }
            let full = self.root.join(&path);
            symlink(&target, &full).ctx(|| format!("could not create {}", full.display()))?;
        }
        Ok(())
    }
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    fs::set_permissions(path, Permissions::from_mode(mode))
        .ctx(|| format!("could not set permissions on {}", path.display()))
}
