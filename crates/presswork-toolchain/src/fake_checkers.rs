use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::checkers::Checkers;

const JAVA: &str = "#!/bin/sh\ncat \"$(dirname \"$0\")/output\"\n";

/// Puts a program in the place of Java that writes `output`. So each checker is
/// on the computer, and gives this report for each file.
pub fn install_fake_checkers(root: &Path, output: &str) -> io::Result<Checkers> {
    let checkers = Checkers::new(root).map_err(io::Error::other)?;
    let missing = || io::Error::other("this computer has no checkers");
    let (java, programs) = checkers.places().ok_or_else(missing)?;
    let bin = java.join("bin");
    fs::create_dir_all(&bin)?;
    fs::write(bin.join("output"), output)?;
    let java = bin.join("java");
    fs::write(&java, JAVA)?;
    fs::set_permissions(&java, fs::Permissions::from_mode(0o755))?;
    for program in programs {
        fs::create_dir_all(program.parent().unwrap_or(root))?;
        fs::write(program, "jar")?;
    }
    Ok(checkers)
}
