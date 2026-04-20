use crate::config::AxePaths;
use std::{
    error::Error,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Debug)]
struct AppImageAssets {
    pub desktop: Option<PathBuf>,
    pub icon: Option<PathBuf>,
}

fn create_desktop_file(
    name: &str,
    exec_path: &Path,
    paths: &AxePaths,
) -> Result<PathBuf, Box<dyn Error>> {
    let desktop_path = paths.applications_dir.join(format!("{}.desktop", name));

    let content = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={}\nIcon=utilities-terminal\nTerminal=false\nCategories=Utility;\n",
        name,
        exec_path.to_string_lossy(),
    );

    fs::write(&desktop_path, content)
        .map_err(|e| format!("Failed to write desktop file: {}", e))?;
    Ok(desktop_path)
}

fn find_appimage_assets(
    mount_path: &str,
) -> Result<(Option<PathBuf>, Option<PathBuf>), Box<dyn Error>> {
    let root = Path::new(mount_path);

    let mut desktop_file: Option<PathBuf> = None;
    let mut icon_file: Option<PathBuf> = None;

    for entry in fs::read_dir(root)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();

        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !metadata.is_file() && !metadata.file_type().is_symlink() {
            continue;
        }

        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        if icon_file.is_none() && file_name == ".DirIcon" {
            icon_file = Some(fs::canonicalize(&path).unwrap_or(path));
            continue;
        }

        match path.extension().and_then(|e| e.to_str()) {
            Some("desktop") if desktop_file.is_none() => {
                desktop_file = Some(path);
            }
            Some("png") if icon_file.is_none() => {
                icon_file = Some(path);
            }
            _ => {}
        }

        if desktop_file.is_some() && icon_file.is_some() {
            break;
        }
    }
    Ok((desktop_file, icon_file))
}

pub fn refresh_metadata(
    name: &str,
    dest: &Path,
    paths: &AxePaths,
) -> Result<AppImageAssets, Box<dyn Error>> {
    let mut child = Command::new(dest)
        .arg("--appimage-mount")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stdout = child.stdout.take().expect("Didn't work");
    let mut reader = BufReader::new(stdout);

    let mut mount_path = String::new();
    reader.read_line(&mut mount_path)?;

    let (desktop, icon) = find_appimage_assets(&mount_path)?;

    let desktop = desktop.unwrap_or(create_desktop_file(name, dest, paths)?);

    child.kill()?;
    child.wait()?;

    Ok(AppImageAssets {
        desktop: Some(desktop),
        icon,
    })
}
