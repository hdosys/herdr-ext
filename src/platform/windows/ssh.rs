//! Git for Windows' OpenSSH can proxy SSH channels, but MSYS cannot pass
//! the three file descriptors needed by an ordinary ControlMaster passenger.
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest as _, Sha256};
use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

#[derive(Clone)]
pub(crate) struct SavedSshProxy {
    program: PathBuf,
    socket: String,
    login_lock: PathBuf,
}

impl SavedSshProxy {
    /// Honor the selected client. In particular, never pass mux options to
    /// Windows inbox OpenSSH or switch clients behind the user's back.
    pub(crate) fn selected_program() -> Option<PathBuf> {
        let paths = std::env::var_os("PATH")?;
        let program = std::env::split_paths(&paths)
            .map(|dir| dir.join("ssh.exe"))
            .find(|path| path.is_file())?;
        (program.is_absolute() && program.with_file_name("msys-2.0.dll").is_file())
            .then_some(program)
    }

    pub(crate) fn new(program: PathBuf, target: &str, private_dir: &Path) -> io::Result<Self> {
        // Use the short MSYS spelling: OpenSSH expands %C to 40 bytes and
        // needs 17 more for its staging name. Verify the actual mount before
        // trusting a socket, without changing cwd for relative SSH settings.
        let tmp = Command::new(program.with_file_name("cygpath.exe"))
            .args(["-aw", "-C", "UTF8", "/tmp"])
            .output()?;
        let mount = std::str::from_utf8(&tmp.stdout).map_err(io::Error::other)?;
        let temp = std::env::temp_dir();
        if !tmp.status.success() || !temp.is_absolute() || Path::new(mount.trim_end()) != temp {
            return Err(io::Error::other(
                "could not verify the MSYS SSH temporary directory",
            ));
        }
        let dir = temp.join("herdr-ssh");
        ensure_private_directory(&dir, private_dir)?;
        let scope = socket_scope(
            &std::path::absolute(crate::config::config_path())?,
            &std::path::absolute(crate::config::state_dir())?,
            target,
        );
        Ok(Self {
            program,
            socket: format!("/tmp/herdr-ssh/{scope}-%C"),
            login_lock: dir.join(format!("{scope}.lock")),
        })
    }

    pub(crate) fn lock_login(&self) -> io::Result<fs::File> {
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&self.login_lock)?;
        lock.try_lock()
            .map_err(|error| io::Error::other(format!("cannot acquire SSH login lock: {error}")))?;
        Ok(lock)
    }

    pub(crate) fn command(&self, config: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command
            .arg("-C")
            .arg("-F")
            .arg(config)
            .arg("-S")
            .arg(&self.socket)
            .args(["-o", "ClearAllForwardings=yes", "-o", "UpdateHostKeys=no"]);
        command
    }
}

fn socket_scope(config: &Path, state: &Path, target: &str) -> String {
    // The literal target separates aliases. OpenSSH's %C additionally binds
    // the resolved user, hostname, port and jump host on every invocation.
    let mut hash = Sha256::new();
    for path in [config, state] {
        hash.update(path.as_os_str().as_encoded_bytes());
        hash.update([0]);
    }
    // MSYS resolves user configuration and known_hosts through HOME.
    hash.update(
        std::env::var_os("HOME")
            .unwrap_or_default()
            .as_encoded_bytes(),
    );
    hash.update([0]);
    hash.update(target.as_bytes());
    format!("{:x}", hash.finalize())[..24].to_owned()
}

fn ensure_private_directory(dir: &Path, private_dir: &Path) -> io::Result<()> {
    match super::create_remote_private_dir(dir) {
        Ok(()) => return Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    // Compare with this invocation's freshly created private SSH config
    // directory. Never adopt another account's directory or repair its ACL.
    let security = |path: &Path| {
        let flags = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
        let mut descriptor = super::config_security_descriptor(path, flags)?;
        super::config_security_sddl(&mut descriptor, flags)
    };
    let metadata = fs::symlink_metadata(dir)?;
    if !metadata.is_dir()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || security(dir)? != security(private_dir)?
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unsafe SSH control directory",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_ssh_rejects_an_inherited_acl_and_scopes_the_socket() {
        let root = super::super::create_remote_ssh_config_dir("test").unwrap();
        let control = root.join("control");
        ensure_private_directory(&control, &root).unwrap();
        ensure_private_directory(&control, &root).unwrap();
        let inherited = root.join("inherited");
        fs::create_dir(&inherited).unwrap();
        assert_eq!(
            ensure_private_directory(&inherited, &root)
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        let scope = socket_scope(&root, &control, "user@host");
        assert_ne!(scope, socket_scope(&root, &control, "other@host"));
        assert_ne!(scope, socket_scope(&inherited, &control, "user@host"));
        assert_ne!(scope, socket_scope(&root, &inherited, "user@host"));
        fs::remove_dir_all(root).unwrap();
    }
}
