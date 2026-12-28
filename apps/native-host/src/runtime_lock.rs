//! Optional local host ownership only. This does not report service readiness.
#[cfg(unix)]
mod local {
    use fs2::FileExt;
    use std::{
        fs::{self, File, Metadata, OpenOptions},
        io,
        os::unix::fs::{MetadataExt, OpenOptionsExt},
        path::{Path, PathBuf},
    };

    const LOCK_NAME: &str = "dof100-native-host.lock";
    const DIRECTORY_ERROR: &str = "native runtime lock: invalid private runtime directory";
    const FILE_ERROR: &str = "native runtime lock: invalid lock file";

    fn directory(path: &Path) -> Result<Metadata, &'static str> {
        if !path.is_absolute() {
            return Err(DIRECTORY_ERROR);
        }
        let metadata = fs::symlink_metadata(path).map_err(|_| DIRECTORY_ERROR)?;
        if !metadata.is_dir()
            || metadata.mode() & 0o077 != 0
            || fs::canonicalize(path).map_err(|_| DIRECTORY_ERROR)? != path
        {
            return Err(DIRECTORY_ERROR);
        }
        Ok(metadata)
    }

    fn check_file(metadata: &Metadata, owner: &Metadata) -> Result<(), &'static str> {
        if !metadata.is_file()
            || metadata.len() != 0
            || metadata.nlink() != 1
            || metadata.uid() != owner.uid()
            || metadata.mode() & 0o077 != 0
        {
            return Err(FILE_ERROR);
        }
        Ok(())
    }

    // The configured directory must be private and trusted by the operator.
    // Never read the file contents, truncate it, or remove its directory entry.
    fn open_lock(path: &Path, create: bool) -> Result<Option<File>, &'static str> {
        let owner = directory(path)?;
        let lock_path: PathBuf = path.join(LOCK_NAME);
        let mut options = OpenOptions::new();
        options.read(true).write(create);
        let before = match fs::symlink_metadata(&lock_path) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err(FILE_ERROR),
        };
        let file = match before {
            Some(metadata) => {
                check_file(&metadata, &owner)?;
                let file = options.open(&lock_path).map_err(|_| FILE_ERROR)?;
                let opened = file.metadata().map_err(|_| FILE_ERROR)?;
                if metadata.dev() != opened.dev() || metadata.ino() != opened.ino() {
                    return Err(FILE_ERROR);
                }
                file
            }
            None if !create => return Ok(None),
            None => options
                .create_new(true)
                .mode(0o600)
                .open(&lock_path)
                .map_err(|_| FILE_ERROR)?,
        };
        check_file(&file.metadata().map_err(|_| FILE_ERROR)?, &owner)?;
        Ok(Some(file))
    }

    pub(super) fn acquire(path: &Path) -> Result<File, &'static str> {
        let file = open_lock(path, true)?.ok_or(FILE_ERROR)?;
        FileExt::try_lock_exclusive(&file).map_err(|error| {
            if error.kind() == fs2::lock_contended_error().kind() {
                "native runtime lock: already held"
            } else {
                "native runtime lock: unavailable"
            }
        })?;
        Ok(file)
    }

    pub(super) fn status(path: &Path) -> Result<&'static str, &'static str> {
        let Some(file) = open_lock(path, false)? else {
            return Ok("not held (no lock file)");
        };
        match FileExt::try_lock_shared(&file) {
            Ok(()) => Ok("not held"),
            Err(error) if error.kind() == fs2::lock_contended_error().kind() => {
                Ok("held (not a readiness check)")
            }
            Err(_) => Err("native runtime lock: unavailable"),
        }
    }
}

pub(crate) fn acquire_configured() -> Result<Option<std::fs::File>, &'static str> {
    let Some(path) = std::env::var_os("DNF100_RUNTIME_DIR") else {
        return Ok(None);
    };
    #[cfg(unix)]
    {
        local::acquire(std::path::Path::new(&path)).map(Some)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err("native runtime lock: unsupported platform")
    }
}

pub(crate) fn configured_status() -> Result<&'static str, &'static str> {
    let Some(path) = std::env::var_os("DNF100_RUNTIME_DIR") else {
        return Ok("not configured (unknown)");
    };
    #[cfg(unix)]
    {
        local::status(std::path::Path::new(&path))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Err("native runtime lock: unsupported platform")
    }
}

// The managed local controller uses the identical ownership boundary without
// changing the existing configured status command or reading the lock contents.
#[cfg(target_os = "linux")]
pub(crate) fn acquire_at(path: &std::path::Path) -> Result<std::fs::File, &'static str> {
    local::acquire(path)
}
#[cfg(target_os = "linux")]
pub(crate) fn is_held_at(path: &std::path::Path) -> Result<bool, &'static str> {
    local::status(path).map(|status| status == "held (not a readiness check)")
}
