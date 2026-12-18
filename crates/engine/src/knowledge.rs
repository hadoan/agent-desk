use super::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
pub(crate) fn regular(path: &Path) -> Answer<()> {
    let m = fs::symlink_metadata(path).map_err(err)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("reparse point rejected".into());
        }
    }
    if m.is_symlink() || !(m.is_dir() || m.is_file()) {
        return Err("only ordinary files supported".into());
    }
    Ok(())
}
fn scan(root: &Path, dir: &Path, total: &mut usize, hash: &mut Sha256) -> Answer<()> {
    let mut entries = vec![];
    for entry in fs::read_dir(dir).map_err(err)? {
        entries.push(entry.map_err(err)?.path());
        if entries.len() > 256 {
            return Err("too many files".into());
        }
    }
    entries.sort();
    for p in entries {
        regular(&p)?;
        let name = p
            .strip_prefix(root)
            .map_err(err)?
            .to_str()
            .ok_or("invalid path")?;
        if name.len() > 512 || *total > 4194304 {
            return Err("package too large".into());
        }
        *total += 4096;
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name);
        if p.is_dir() {
            scan(root, &p, total, hash)?
        } else {
            use std::io::Read;
            let mut data = vec![];
            fs::File::open(&p)
                .map_err(err)?
                .take(4194305)
                .read_to_end(&mut data)
                .map_err(err)?;
            *total += data.len();
            if *total > 4194304 {
                return Err("package too large".into());
            }
            hash.update(Sha256::digest(data));
        }
    }
    Ok(())
}
pub fn read(a: &Args) -> Answer<Skill> {
    let path = get(a, "path");
    let mut text = get(a, "text").to_owned();
    let mut hash = Sha256::new();
    if !path.is_empty() {
        let root = Path::new(path);
        if !root.is_absolute()
            || root.parent().is_none()
            || path.starts_with("\\\\")
            || path.starts_with("//")
            || root
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err("choose a local skill folder".into());
        }
        for p in root.ancestors() {
            regular(p)?
        }
        scan(root, root, &mut 0, &mut hash)?;
        let source = root.join("SKILL.md");
        regular(&source)?;
        text = fs::read_to_string(source).map_err(err)?;
    }
    if text.len() > 49152 {
        return Err("skill too large".into());
    }
    hash.update(text.as_bytes());
    let normalized = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let (head, body) = normalized
        .strip_prefix("---\n")
        .and_then(|x| x.split_once("\n---\n"))
        .ok_or("expected YAML front matter")?;
    let meta: Value = serde_yaml_ng::from_str(head).map_err(|_| "invalid skill metadata")?;
    let name = meta["name"].as_str().unwrap_or_default();
    let description = meta["description"].as_str().unwrap_or_default();
    if body.trim().is_empty()
        || name.is_empty()
        || name.chars().count() > 64
        || name.starts_with('-')
        || name.ends_with('-')
        || name.contains("--")
        || matches!(
            name,
            "con"
                | "prn"
                | "aux"
                | "nul"
                | "com1"
                | "com2"
                | "com3"
                | "com4"
                | "com5"
                | "com6"
                | "com7"
                | "com8"
                | "com9"
                | "lpt1"
                | "lpt2"
                | "lpt3"
                | "lpt4"
                | "lpt5"
                | "lpt6"
                | "lpt7"
                | "lpt8"
                | "lpt9"
        )
        || !name
            .chars()
            .all(|c| c == '-' || c.is_numeric() || c.is_lowercase())
        || description.trim().is_empty()
        || description.chars().count() > 1024
        || (!path.is_empty() && Path::new(path).file_name().and_then(|s| s.to_str()) != Some(name))
        || meta.get("allowed-tools").is_some()
    {
        return Err(
            "invalid skill name, description, folder or unsupported tool requirement".into(),
        );
    }
    Ok(Skill {
        id: required(a, "id")?.into(),
        name: name.into(),
        description: description.into(),
        text,
        path: path.into(),
        digest: format!("{:x}", hash.finalize()),
        reviewed: false,
    })
}
// Package bytes are content-addressed. Import provenance belongs to a
// particular skill ID as well as that digest. A shared manifest must not
// advertise one alias's path or trust level as a property of the package.
fn source_for(skill: &Skill, value: &Value) -> Option<Value> {
    let origin = &value["origin"];
    match value["trust"].as_str()? {
        "built-in" => {
            let bundled = planning::bundled_skill(&skill.id)?;
            if origin != &json!({"preset":skill.id,"version":1})
                || !skill.path.is_empty()
                || skill.text != bundled
                || adapters::skills::author(bundled).ok()?.digest != skill.digest
            {
                return None;
            }
        }
        "unreviewed" if origin.get("preset").is_none() && origin["folder"] == skill.path => {}
        _ => return None,
    }
    Some(json!({"trust": value["trust"], "origin": origin}))
}

fn shared_manifest(manifest: &mut Value, sources: Value) {
    manifest["trust"] = json!("unreviewed");
    manifest["origin"] = json!({"git":"","revision":"","subdir":"","archive":"","folder":""});
    manifest["sources"] = sources;
}

impl Company {
    fn record_manifest(&mut self, id: &str, digest: &str, manifest: Value) {
        let Some(stored) = self.manifests.get_mut(digest) else {
            self.manifests.insert(digest.to_owned(), manifest);
            return;
        };
        if !stored["sources"].is_object() {
            let mut owners = self
                .data
                .skills
                .iter()
                .filter(|s| s.digest == digest && s.id != id);
            let mut sources = json!({});
            // Older versions remembered one source per digest, irrespective
            // of how many IDs imported it. Never guess which ID it described.
            if let (Some(only), None) = (owners.next(), owners.next())
                && let Some(source) = source_for(only, stored)
            {
                sources[&only.id] = source;
            }
            shared_manifest(stored, sources);
        }
        stored["sources"][id] = json!({"trust":manifest["trust"], "origin":manifest["origin"]});
    }

    pub(crate) fn manifest_view(&self) -> Value {
        if self.manifests.is_empty() {
            return json!({});
        }
        let mut owners = BTreeMap::<&str, Vec<&Skill>>::new();
        for skill in &self.data.skills {
            owners.entry(&skill.digest).or_default().push(skill);
        }
        let mut result = json!({});
        for (digest, stored) in &self.manifests {
            let mut manifest = stored.clone();
            let skills = owners.get(digest.as_str()).map_or(&[][..], Vec::as_slice);
            let bound = stored.get("sources");
            if bound.is_some() || skills.len() != 1 || source_for(skills[0], stored).is_none() {
                let mut sources = json!({});
                for skill in skills {
                    if let Some(value) = bound.and_then(|m| m.get(&skill.id))
                        && let Some(source) = source_for(skill, value)
                    {
                        sources[&skill.id] = source;
                    }
                }
                shared_manifest(&mut manifest, sources);
            }
            result[digest] = manifest;
        }
        result
    }

    /// Only packaged methods selected by the sealed registry use this path.
    /// Template JSON cannot provide text, a digest or a trust decision.
    pub(crate) fn install_builtin_skills(&mut self, names: &[String]) -> Answer<()> {
        for name in names {
            let text = planning::bundled_skill(name).ok_or("unknown preset method")?;
            let package = adapters::skills::author(text)?;
            let mut manifest = package.manifest();
            if package.name != *name || manifest["mode"] != "adapted" || package.files.len() != 1 {
                return Err("invalid built-in method".into());
            }
            manifest["origin"] = json!({"preset":name,"version":1});
            manifest["trust"] = json!("built-in");
            self.add_skill(Skill {
                id: name.clone(),
                name: name.clone(),
                text: text.into(),
                description: manifest["description"]
                    .as_str()
                    .ok_or("missing preset description")?
                    .into(),
                digest: package.digest.clone(),
                reviewed: true,
                path: String::new(),
            })?;
            self.record_manifest(name, &package.digest, manifest);
            self.pending_packages.push(package);
        }
        Ok(())
    }

    pub fn import_package(&mut self, a: &Args, p: adapters::skills::Package) -> Answer<()> {
        let mut manifest = p.manifest();
        let path = get(a, "path");
        manifest["origin"] = json!({"git":get(a,"repo"),"revision":get(a,"revision"),"subdir":get(a,"subdir"),"archive":get(a,"archive"),"folder":path});
        let skill = Skill {
            id: required(a, "id")?.into(),
            name: p.name.clone(),
            description: manifest["description"]
                .as_str()
                .ok_or("invalid package")?
                .into(),
            text: p.text.clone(),
            digest: p.digest.clone(),
            path: path.into(),
            reviewed: false,
        };
        self.capture_check(a, &skill)?;
        self.add_skill(skill)?;
        self.record_manifest(required(a, "id")?, &p.digest, manifest);
        self.pending_packages.push(p);
        Ok(())
    }
    pub fn verify_source(&self, a: &Args) -> Answer<()> {
        for method in self.methods(a)? {
            self.verify_method(method)?;
        }
        Ok(())
    }
    pub(crate) fn verify_method(&self, skill: &Skill) -> Answer<()> {
        if let Some(meta) = self.manifests.get(&skill.digest) {
            if meta["mode"] != "adapted" {
                return Err("unsupported tool requirement".into());
            }
            if !skill.path.is_empty()
                && self.snapshot_pins.get(&skill.id) != Some(&skill.digest)
                && adapters::skills::snapshot(Path::new(&skill.path))?.digest != skill.digest
            {
                return Err("source changed, import and review again".into());
            }
            return Ok(());
        }
        if !skill.path.is_empty()
            && read(&Args::from([
                ("id".into(), skill.id.clone()),
                ("path".into(), skill.path.clone()),
            ]))?
            .digest
                != skill.digest
        {
            return Err("source changed, import and review again".into());
        }
        Ok(())
    }
}
pub fn package(a: &Args) -> Answer<adapters::skills::Package> {
    use adapters::skills;
    let sources = ["path", "repo", "archive", "text"]
        .into_iter()
        .filter(|x| !get(a, x).is_empty())
        .collect::<Vec<_>>();
    let package = match sources.as_slice() {
        ["path"] => skills::snapshot(Path::new(get(a, "path"))),
        ["repo"] => skills::from_git(
            Path::new(get(a, "repo")),
            required(a, "revision")?,
            required(a, "subdir")?,
        ),
        ["archive"] => skills::from_archive(Path::new(get(a, "archive"))),
        ["text"] => skills::author(required(a, "text")?),
        _ => return Err("choose one skill source".into()),
    }?;
    // Check the bytes actually imported, without reopening the verified
    // path between comparison and persistence. A pin grants no approval.
    if let Some(expected) = a.get("expected_digest")
        && (sources.as_slice() != ["archive"] || expected != &package.digest)
    {
        return Err("archive changed after verification".into());
    }
    Ok(package)
}
