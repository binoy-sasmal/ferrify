use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::evidence::{read_json, write_json};

const EVIDENCE_VERSION: u32 = 1;

struct HashWriter(Sha256);

impl Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn hash_file(path: &Path) -> Result<String> {
    let metadata = path
        .metadata()
        .with_context(|| format!("locating {} to hash it", path.display()))?;
    ensure!(metadata.is_file(), "not a regular file: {}", path.display());
    let mut file =
        File::open(path).with_context(|| format!("opening {} to hash it", path.display()))?;
    ensure!(
        file.metadata()?.is_file(),
        "not a regular file: {}",
        path.display()
    );
    let mut writer = HashWriter(Sha256::new());
    io::copy(&mut file, &mut writer).with_context(|| format!("hashing {}", path.display()))?;
    Ok(format!("{:x}", writer.0.finalize()))
}

pub(crate) fn require_executable(path: &Path) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{Access, AtFlags, CWD, accessat};

        accessat(CWD, path, Access::EXEC_OK, AtFlags::EACCESS)
            .with_context(|| format!("cannot execute {}", path.display()))?;
    }
    #[cfg(not(target_os = "linux"))]
    let _ = path;
    Ok(())
}

pub fn digest(value: &impl Serialize) -> Result<String> {
    let mut writer = HashWriter(Sha256::new());
    serde_json::to_writer(&mut writer, value).context("serializing data to hash it")?;
    Ok(format!("{:x}", writer.0.finalize()))
}

pub fn config_sha256(config: &Config) -> Result<String> {
    let config_dir = config
        .path
        .parent()
        .context("config has no parent directory")?;
    let mut files = config
        .fingerprint_inputs()?
        .into_iter()
        .map(|path| {
            let (role, relative) = if let Ok(relative) = path.strip_prefix(&config.fixtures_dir) {
                ("fixture", relative)
            } else if let Ok(relative) = path.strip_prefix(config_dir) {
                ("config", relative)
            } else {
                ("external", path.as_path())
            };
            Ok((
                role,
                relative.as_os_str().as_encoded_bytes().to_vec(),
                hash_file(&path)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    files.sort_unstable();
    let environment: Vec<_> = config
        .environment
        .iter()
        .map(|(key, value)| (key.as_encoded_bytes(), value.as_encoded_bytes()))
        .collect();
    digest(&(files, environment))
}

pub fn identity_sha256(argv: &[OsString], inputs: &[PathBuf]) -> Result<String> {
    let (executable, args) = argv
        .split_first()
        .context("missing executable for identity hash")?;
    let executable_sha256 = hash_file(Path::new(executable))?;
    let input_sha256 = inputs
        .iter()
        .map(|path| hash_file(path))
        .collect::<Result<Vec<_>>>()?;
    let args: Vec<_> = args.iter().map(|arg| arg.as_encoded_bytes()).collect();
    digest(&(executable_sha256, args, input_sha256))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<T> {
    schema_version: u32,
    sha256: String,
    content: T,
}

pub fn write_checked(path: &Path, content: &impl Serialize, overwrite: bool) -> Result<()> {
    let envelope = Envelope {
        schema_version: EVIDENCE_VERSION,
        sha256: digest(content)?,
        content,
    };
    write_json(path, &envelope, overwrite)
}

pub fn read_checked<T: DeserializeOwned + Serialize>(path: &Path) -> Result<T> {
    let envelope: Envelope<T> = read_json(path)?;
    ensure!(
        envelope.schema_version == EVIDENCE_VERSION,
        "unsupported evidence schema version {} in {}",
        envelope.schema_version,
        path.display()
    );
    ensure!(
        envelope.sha256 == digest(&envelope.content)?,
        "evidence digest mismatch in {}",
        path.display()
    );
    Ok(envelope.content)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn hashes_raw_file_contents() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), b"abc").unwrap();
        assert_eq!(
            hash_file(file.path()).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn rejects_tampered_and_missing_evidence_and_respects_no_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("evidence.json");
        assert!(read_checked::<String>(&path).is_err());
        write_checked(&path, &"original", false).unwrap();
        assert!(write_checked(&path, &"second", false).is_err());
        assert_eq!(read_checked::<String>(&path).unwrap(), "original");
        let tampered = fs::read_to_string(&path)
            .unwrap()
            .replace("original", "tampered");
        fs::write(&path, tampered).unwrap();
        assert!(
            read_checked::<String>(&path)
                .unwrap_err()
                .to_string()
                .contains("digest")
        );
    }
}
