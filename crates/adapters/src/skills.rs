//! Selected skill sources are data. Never load a plugin or run a script.
pub mod publisher;

use crate::{git, process::exchange};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::AtomicBool,
};
type Outcome<T> = Result<T, String>;
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ARCHIVE: usize = MAX_BYTES * 2 + 256 * 1024;
const MAX_FILES: usize = 256;
const MAX_MARKDOWN: usize = 49152;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub name: String,
    pub text: String,
    pub digest: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

#[derive(Deserialize)]
struct Header {
    name: String,
    description: String,
    #[serde(default)]
    license: Option<String>,
    #[serde(default)]
    compatibility: Option<String>,
    #[serde(default, rename = "allowed-tools")]
    tools: Option<String>,
    #[serde(default)]
    metadata: BTreeMap<String, String>,
}

fn invalid<T>(_: T) -> String {
    "skill source unavailable".into()
}

fn header(text: &str) -> Outcome<Header> {
    if text.len() > MAX_MARKDOWN || text.contains('\0') {
        return Err("invalid Markdown size or content".into());
    }
    let normalized = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (meta, body) = normalized
        .strip_prefix("---\n")
        .and_then(|s| s.split_once("\n---\n"))
        .ok_or("expected YAML front matter")?;
    if meta.len() > 8192 || body.trim().is_empty() {
        return Err("invalid front matter or empty instructions".into());
    }
    let h: Header = serde_yaml_ng::from_str(meta).map_err(|_| "invalid skill metadata")?;
    let name = &h.name;
    segment(name)?;
    if name.chars().count() > 64
        || name.starts_with('-')
        || name.ends_with('-')
        || name.contains("--")
        || !name
            .chars()
            .all(|c| c == '-' || c.is_numeric() || c.is_lowercase())
        || h.description.trim().is_empty()
        || h.description.chars().count() > 1024
        || h.compatibility
            .as_ref()
            .is_some_and(|v| v.trim().is_empty() || v.chars().count() > 500)
        || h.tools.as_ref().is_some_and(|v| v.trim().is_empty())
    {
        return Err("invalid skill name, description, tools or compatibility".into());
    }
    Ok(h)
}

fn segment(s: &str) -> Outcome<()> {
    let upper = s.to_uppercase();
    let stem = upper.split('.').next().unwrap_or_default().trim_end();
    let reserved = matches!(
        stem,
        "CON" | "AUX" | "PRN" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|v| {
            matches!(
                v,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        });
    if s.is_empty()
        || s.encode_utf16().count() > 240
        || s.starts_with('.')
        || s.ends_with(['.', ' '])
        || reserved
        || s.chars().any(|c| {
            c.is_control()
                || r#"<>:"/\|?*~"#.contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return Err("unsafe or nonportable path component".into());
    }
    Ok(())
}
fn relative(s: &str) -> Outcome<()> {
    if s.len() > 512 || s.split('/').count() > 12 {
        return Err("skill path too deep".into());
    }
    s.split('/').try_for_each(segment)
}

fn regular(path: &Path) -> Outcome<fs::Metadata> {
    let m = fs::symlink_metadata(path).map_err(invalid)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("reparse point rejected".into());
        }
    }
    if m.is_symlink() || !(m.is_dir() || m.is_file()) {
        return Err("links or special files rejected".into());
    }
    Ok(m)
}

fn directory(path: &Path) -> Outcome<()> {
    if !path.is_absolute()
        || path.parent().is_none()
        || path.to_string_lossy().starts_with("\\\\")
        || path.to_string_lossy().starts_with("//")
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err("select a local directory".into());
    }
    for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if !regular(ancestor)?.is_dir() {
            return Err("expected directory".into());
        }
    }
    Ok(())
}

fn read(path: &Path, limit: usize) -> Outcome<Vec<u8>> {
    let m = regular(path)?;
    if !m.is_file() || m.len() > limit as u64 {
        return Err("skill file exceeds limit".into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x00200000).share_mode(1);
    }
    let file = options.open(path).map_err(invalid)?;
    if !single_link(&file)? {
        return Err("linked file rejected".into());
    }
    limited(file, limit)
}

fn limited(reader: impl Read, limit: usize) -> Outcome<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(invalid)?;
    if bytes.len() > limit {
        return Err("skill content limit".into());
    }
    Ok(bytes)
}
#[cfg(unix)]
fn single_link(file: &File) -> Outcome<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(file.metadata().map_err(invalid)?.nlink() == 1)
}

fn check_files(files: &BTreeMap<String, Vec<u8>>) -> Outcome<(String, String, Header)> {
    if files.len() > MAX_FILES {
        return Err("too many files".into());
    }
    let mut paths = BTreeMap::new();
    let mut total = 0;
    let mut hash = Sha256::new();
    hash.update(b"agentdesk-skill-v1\0");
    for (name, data) in files {
        relative(name)?;
        total += data.len();
        if total > MAX_BYTES {
            return Err("skill package too large".into());
        }
        let mut prefix = String::new();
        for part in name.split('/') {
            if !prefix.is_empty() {
                prefix.push('/')
            }
            prefix.push_str(part);
            let is_file = prefix == *name;
            let key = prefix.to_uppercase();
            if let Some((old, file)) = paths.insert(key, (prefix.clone(), is_file))
                && (old != prefix || file || is_file)
            {
                return Err("case or directory collision".into());
            }
        }
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name);
        hash.update((data.len() as u64).to_le_bytes());
        hash.update(data);
    }
    let text = std::str::from_utf8(files.get("SKILL.md").ok_or("missing SKILL.md")?)
        .map_err(|_| "SKILL.md requires UTF-8")?;
    Ok((
        format!("{:x}", hash.finalize()),
        text.to_owned(),
        header(text)?,
    ))
}

fn package(name: &str, files: BTreeMap<String, Vec<u8>>) -> Outcome<Package> {
    let (digest, text, h) = check_files(&files)?;
    if h.name != name {
        return Err("folder must match skill name".into());
    }
    Ok(Package {
        name: h.name,
        digest,
        text,
        files,
    })
}

impl Package {
    pub fn validate(&self) -> Outcome<()> {
        let (digest, text, h) = check_files(&self.files)?;
        if digest != self.digest || text != self.text || h.name != self.name {
            return Err("skill snapshot mismatch".into());
        }
        Ok(())
    }
    pub fn manifest(&self) -> Value {
        let Ok(h) = header(&self.text) else {
            return json!({"error":"invalid skill"});
        };
        if self.validate().is_err() {
            return json!({"error":"invalid snapshot"});
        }
        let files:Vec<_>=self.files.iter().map(|(name,data)|json!({"path":name,"bytes":data.len(),"sha256":format!("{:x}",Sha256::digest(data))})).collect();
        json!({"schema":1,"name":h.name,"description":h.description,"digest":self.digest,"license":h.license,
            "compatibility":h.compatibility,"metadata":h.metadata,"tools":h.tools,"files":files,
            "mode":if h.tools.is_some(){"incompatible"}else{"adapted"},"trust":"unreviewed"})
    }
    pub fn export(&self, parent: &Path) -> Outcome<PathBuf> {
        self.validate()?;
        directory(parent)?;
        let root = parent.join(&self.name);
        fs::create_dir(&root).map_err(|_| "choose a new destination")?;
        for (name, bytes) in &self.files {
            let path = root.join(name);
            let dir = path.parent().ok_or("invalid path")?;
            let mut current = root.clone();
            for component in dir.strip_prefix(&root).map_err(invalid)?.components() {
                current.push(component);
                if !current.try_exists().map_err(invalid)? {
                    fs::create_dir(&current).map_err(invalid)?
                }
                if !regular(&current)?.is_dir() {
                    return Err("invalid output directory".into());
                }
            }
            directory(dir)?;
            let mut out = File::create_new(path).map_err(invalid)?;
            out.write_all(bytes)
                .and_then(|_| out.sync_all())
                .map_err(invalid)?;
        }
        Ok(root)
    }
}

#[cfg(windows)]
fn single_link(file: &File) -> Outcome<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
    // SAFETY: File owns the live handle throughout this call and info points
    // to correctly aligned storage for the entire Win32 output structure.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err("cannot check link count".into());
    }
    // SAFETY: Win32 initializes the output on success.
    let info = unsafe { info.assume_init() };
    Ok(info.nNumberOfLinks == 1 && info.dwFileAttributes & 0x400 == 0)
}

#[derive(Default)]
struct Scanner {
    files: BTreeMap<String, Vec<u8>>,
    count: usize,
    bytes: usize,
}
impl Scanner {
    fn walk(&mut self, root: &Path, dir: &Path) -> Outcome<()> {
        for entry in fs::read_dir(dir).map_err(invalid)? {
            self.count += 1;
            if self.count > MAX_FILES {
                return Err("too many package entries".into());
            }
            let entry = entry.map_err(invalid)?;
            let path = entry.path();
            let relative_path = path
                .strip_prefix(root)
                .map_err(invalid)?
                .to_str()
                .ok_or("non-UTF-8 path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            relative(&relative_path)?;
            if regular(&path)?.is_dir() {
                self.walk(root, &path)?;
            } else {
                let data = read(&path, MAX_BYTES - self.bytes)?;
                self.bytes += data.len();
                if self.files.insert(relative_path, data).is_some() {
                    return Err("duplicate entry".into());
                }
            }
        }
        Ok(())
    }
}

/// Construct an unpublished, unreviewed Markdown-only revision.
pub fn author(text: &str) -> Outcome<Package> {
    let h = header(text)?;
    package(
        &h.name,
        BTreeMap::from([("SKILL.md".to_owned(), text.as_bytes().to_vec())]),
    )
}

pub fn snapshot(root: &Path) -> Outcome<Package> {
    directory(root)?;
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("missing folder name")?;
    let mut scanner = Scanner::default();
    scanner.walk(root, root)?;
    package(name, scanner.files)
}

/// List immediate children only. Assets are intentionally read only after
/// selection. A listing does not establish a digest, trust or compatibility.
pub fn discover(parent: &Path) -> Outcome<Value> {
    directory(parent)?;
    let mut rows = vec![];
    for (index, entry) in fs::read_dir(parent).map_err(invalid)?.enumerate() {
        if index >= MAX_FILES {
            return Err("select a smaller library".into());
        }
        let path = entry.map_err(invalid)?.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let Ok(meta) = regular(&path) else {
            rows.push(json!({"path":path,"error":"unsupported entry"}));
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let source = path.join("SKILL.md");
        if fs::symlink_metadata(&source).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
            continue;
        }
        let inspect = || -> Outcome<Value> {
            let raw = read(&source, MAX_MARKDOWN)?;
            let h = header(std::str::from_utf8(&raw).map_err(|_| "invalid UTF-8")?)?;
            if h.name != name {
                return Err("folder must match skill name".into());
            }
            Ok(
                json!({"name":h.name,"description":h.description,"tools":h.tools,"license":h.license,
                "compatibility":h.compatibility,"metadata":h.metadata,"trust":"unreviewed"}),
            )
        };
        rows.push(match inspect() {
            Ok(meta) => json!({"path":path,"manifest":meta}),
            Err(reason) => json!({"path":path,"error":reason}),
        })
    }
    rows.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    Ok(Value::Array(rows))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: u8,
    name: String,
    digest: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveEntry {
    path: String,
    hex: String,
}

fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 2);
    let digits = b"0123456789abcdef";
    for &byte in data {
        out.push(digits[(byte >> 4) as usize] as char);
        out.push(digits[(byte & 15) as usize] as char)
    }
    out
}
fn decode(s: &str, remaining: usize) -> Outcome<Vec<u8>> {
    if s.len() > remaining * 2 || !s.len().is_multiple_of(2) {
        return Err("invalid length".into());
    }
    let digit = |b| match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err("invalid archive bytes"),
    };
    s.as_bytes()
        .chunks_exact(2)
        .map(|p| Ok(digit(p[0])? * 16 + digit(p[1])?))
        .collect()
}

impl Package {
    /// Write uncompressed JSON Lines to a new file beside the staging file.
    pub fn archive(&self, parent: &Path) -> Outcome<PathBuf> {
        self.validate()?;
        directory(parent)?;
        let path = parent.join(format!("{}-{}.adskill", self.name, self.digest));
        let mut out = tempfile::NamedTempFile::new_in(parent).map_err(invalid)?;
        let header = Envelope {
            schema: 1,
            name: self.name.clone(),
            digest: self.digest.clone(),
        };
        serde_json::to_writer(&mut out, &header).map_err(invalid)?;
        for (name, data) in &self.files {
            writeln!(out).map_err(invalid)?;
            serde_json::to_writer(
                &mut out,
                &ArchiveEntry {
                    path: name.clone(),
                    hex: encode(data),
                },
            )
            .map_err(invalid)?;
        }
        out.as_file().sync_all().map_err(invalid)?;
        out.persist_noclobber(&path)
            .map_err(|_| "archive destination exists or cannot be created")?;
        Ok(path)
    }
}

pub fn from_archive(path: &Path) -> Outcome<Package> {
    directory(path.parent().ok_or("missing archive folder")?)?;
    segment(
        path.file_name()
            .and_then(|s| s.to_str())
            .ok_or("invalid archive path")?,
    )?;
    let data = read(path, MAX_ARCHIVE)?;
    let mut lines = std::str::from_utf8(&data)
        .map_err(|_| "invalid archive encoding")?
        .lines();
    let first = lines
        .next()
        .filter(|s| s.len() <= 1024)
        .ok_or("invalid header length")?;
    let header: Envelope = serde_json::from_str(first).map_err(|_| "invalid package header")?;
    if header.schema != 1 {
        return Err("unsupported archive version".into());
    }
    let mut files = BTreeMap::new();
    let mut remaining = MAX_BYTES;
    for line in lines {
        if files.len() >= MAX_FILES || line.len() > remaining * 2 + 1024 {
            return Err("package limit".into());
        }
        let entry: ArchiveEntry = serde_json::from_str(line).map_err(|_| "invalid entry")?;
        relative(&entry.path)?;
        let bytes = decode(&entry.hex, remaining)?;
        remaining -= bytes.len();
        if files.insert(entry.path, bytes).is_some() {
            return Err("duplicate archive entry".into());
        }
    }
    let package = package(&header.name, files)?;
    if package.digest != header.digest {
        return Err("archive digest mismatch".into());
    }
    Ok(package)
}

fn git_data(repo: &Path, args: &[&str], limit: usize) -> Outcome<Vec<u8>> {
    let mut command = git::command(repo, args)?;
    command
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_REPLACE_OBJECTS", "1");
    exchange(
        &mut command,
        &AtomicBool::new(false),
        move |stdin, stdout| {
            drop(stdin);
            limited(stdout, limit)
        },
    )
}
fn oid(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn from_git(repo: &Path, revision: &str, subdir: &str) -> Outcome<Package> {
    if !oid(revision) {
        return Err("select a full commit object ID".into());
    }
    directory(repo)?;
    for segment_name in subdir.split('/') {
        if !matches!(segment_name, ".agents" | ".claude") {
            segment(segment_name)?
        }
    }
    if subdir.len() > 512 || subdir.split('/').count() > 12 {
        return Err("invalid subdirectory".into());
    }
    let name = subdir.rsplit('/').next().ok_or("missing subdirectory")?;
    git::check_root(repo)?;
    if git_data(repo, &["cat-file", "-t", revision], 64)? != b"commit\n" {
        return Err("expected commit".into());
    }
    let spec = format!("{revision}:{subdir}");
    let listing = git_data(repo, &["ls-tree", "-rzl", "--full-tree", &spec], 256 * 1024)?;
    let mut files = BTreeMap::new();
    let mut remaining = MAX_BYTES;
    let start = std::time::Instant::now();
    for row in std::str::from_utf8(&listing)
        .map_err(|_| "invalid UTF-8 path")?
        .split_terminator('\0')
    {
        if files.len() >= MAX_FILES || start.elapsed() > std::time::Duration::from_secs(30) {
            return Err("Git package limit".into());
        }
        let (info, path) = row.split_once('\t').ok_or("invalid tree")?;
        relative(path)?;
        let fields = info.split_whitespace().collect::<Vec<_>>();
        let [mode, "blob", id, len] = fields.as_slice() else {
            return Err("only ordinary files supported".into());
        };
        if !matches!(*mode, "100644" | "100755") || !oid(id) {
            return Err("unsupported Git entry".into());
        }
        let len = len.parse::<usize>().map_err(invalid)?;
        if len > remaining {
            return Err("package too large".into());
        }
        let data = git_data(repo, &["cat-file", "blob", id], len)?;
        if data.len() != len || files.insert(path.to_owned(), data).is_some() {
            return Err("invalid Git package".into());
        }
        remaining -= len;
    }
    package(name, files)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DOC: &str = "\u{feff}---\r\nname: check-list\r\ndescription: Check evidence.\r\nlicense: Apache-2.0\r\nmetadata:\r\n  author: Fixture\r\n---\r\nRead the attached notes.\r\n";
    fn setup(parent: &Path) -> PathBuf {
        let dir = parent.join("check-list");
        fs::create_dir_all(dir.join("assets")).unwrap();
        fs::create_dir_all(dir.join("scripts")).unwrap();
        fs::write(dir.join("SKILL.md"), DOC).unwrap();
        fs::write(dir.join("assets/đồ.bin"), [1, 2, 255, 0, 13, 10]).unwrap();
        fs::write(dir.join("scripts/check.ps1"), "throw 'must not run'").unwrap();
        dir
    }
    #[test]
    fn selected_folder_manifest_and_roundtrip() {
        let base = tempfile::Builder::new()
            .prefix("büro test ")
            .tempdir()
            .unwrap();
        let source = setup(base.path());
        let inventory = discover(base.path()).unwrap();
        assert_eq!(inventory[0]["manifest"]["name"], "check-list");
        let p = snapshot(&source).unwrap();
        assert_eq!(p.manifest()["license"], "Apache-2.0");
        assert_eq!(p.manifest()["metadata"]["author"], "Fixture");
        assert_eq!(p.manifest()["mode"], "adapted");
        assert_eq!(p.manifest()["files"].as_array().unwrap().len(), 3);
        assert_eq!(p.text, DOC);
        let path = p.archive(base.path()).unwrap();
        assert!(p.archive(base.path()).is_err());
        let imported = from_archive(&path).unwrap();
        assert_eq!(imported.files, p.files);
        let dst = base.path().join("export");
        fs::create_dir(&dst).unwrap();
        let copy = imported.export(&dst).unwrap();
        assert_eq!(snapshot(&copy).unwrap().digest, p.digest);
        assert!(imported.export(&dst).is_err());
        fs::write(source.join("scripts/check.ps1"), "edited").unwrap();
        assert_ne!(snapshot(&source).unwrap().digest, p.digest);
        let data = fs::read_to_string(&path).unwrap();
        fs::write(&path, data.replace("0102ff00", "0112ff00")).unwrap();
        assert!(from_archive(&path).is_err());
        fs::write(&path, format!("{}\n{}", data, data.lines().nth(1).unwrap())).unwrap();
        assert!(from_archive(&path).is_err());
        fs::write(&path, data.replace("assets/", "../")).unwrap();
        assert!(from_archive(&path).is_err());
    }
    #[test]
    fn path_and_metadata_boundaries() {
        let authored = author(DOC).unwrap();
        assert_eq!(authored.text, DOC);
        assert_eq!(authored.files.len(), 1);
        let requested = author(&DOC.replace("license:", "allowed-tools: Bash\nlicense:")).unwrap();
        assert_eq!(requested.manifest()["mode"], "incompatible");
        for name in [
            "C:/a",
            "/a",
            "..",
            "a/../b",
            "x\\y",
            "a//b",
            "x:y",
            "aux.md",
            "PRN",
            "COM9.xml",
            "Lpt².exe",
            "nul ",
            ".git",
            "a.",
            "~user",
            "a/\0",
        ] {
            assert!(relative(name).is_err(), "{name}")
        }
        let mut files = BTreeMap::from([
            ("SKILL.md".to_string(), DOC.as_bytes().to_vec()),
            ("A/b.txt".into(), vec![]),
        ]);
        for conflict in ["skill.MD", "a/c.txt", "A", "A/b.txt/f"] {
            files.insert(conflict.into(), vec![]);
            assert!(package("check-list", files.clone()).is_err());
            files.remove(conflict);
        }
        assert!(package("other", files).is_err());
        assert!(header(&DOC.replace("check-list", "a--b")).is_err());
        assert!(header(&DOC.replace("Check evidence.", " ")).is_err());
        assert!(header(&DOC.replace("Check evidence.", &"a".repeat(1025))).is_err());
        assert!(decode("ffff", 1).is_err());
        assert!(decode("f", 2).is_err());
        assert!(decode("x1", 1).is_err());
    }
    #[test]
    fn rejects_hardlinks_and_oversize_payloads() {
        let base = tempfile::tempdir().unwrap();
        let source = setup(base.path());
        let note = base.path().join("private");
        fs::write(&note, "outside").unwrap();
        fs::hard_link(&note, source.join("indirect")).unwrap();
        assert!(snapshot(&source).is_err());
        let large = base.path().join("large.adskill");
        File::create(&large)
            .unwrap()
            .set_len(MAX_ARCHIVE as u64 + 1)
            .unwrap();
        assert!(from_archive(&large).is_err());
        let mut bytes = BTreeMap::from([("SKILL.md".into(), DOC.as_bytes().to_vec())]);
        bytes.insert("assets/large".into(), vec![0; MAX_BYTES]);
        assert!(check_files(&bytes).is_err());
    }
    #[test]
    fn git_commit_is_pinned_and_read_only() {
        let base = tempfile::tempdir().unwrap();
        let repo = base.path();
        let parent = repo.join(".agents/skills");
        let dir = setup(&parent);
        let run = |args: &[&str]| {
            let result = git::command(repo, args).unwrap().output().unwrap();
            assert!(result.status.success(), "fixture {args:?}");
            String::from_utf8(result.stdout).unwrap().trim().to_owned()
        };
        run(&["init", "-b", "main"]);
        run(&["config", "user.name", "Test fixture"]);
        run(&["config", "user.email", "fixture@example.invalid"]);
        run(&["add", "--", ".agents/skills"]);
        run(&["commit", "-m", "fixture"]);
        let commit = run(&["rev-parse", "HEAD"]);
        let old = snapshot(&dir).unwrap();
        fs::write(dir.join("assets/đồ.bin"), b"dirty").unwrap();
        let expected = ".agents/skills/check-list";
        assert!(from_git(repo, "HEAD", expected).is_err());
        assert!(from_git(repo, &commit, "../other").is_err());
        let actual = from_git(repo, &commit, expected).unwrap();
        assert_eq!(actual.digest, old.digest);
        assert_eq!(fs::read(dir.join("assets/đồ.bin")).unwrap(), b"dirty");
    }
}
