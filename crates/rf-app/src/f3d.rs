//! F3D (f3d.app), a free viewer of 3D models, when the user has it installed: with the setting `look_f3d` it shows a model in DirectLook
//! (`look/viewers/f3d.rs`), and with `tile_flip` it draws a model turned once around for its tile (`flip_tiles`).
//!
//! WHY A PROGRAM OF ITS OWN. It reads formats that take a whole CAD or scene library, STEP and USD among them. A damaged model can end only
//! that process, never the file manager. Nothing of it comes with us: without it installed the models keep the pictures and previews they had.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// Pictures in one turn: 15 degrees apart.
pub const TURN: usize = 24;
/// A model that takes longer is left with its thumbnail.
const LIMIT: Duration = Duration::from_secs(12);
/// A larger file is not opened only because the pointer rests on it.
const LARGEST: u64 = 300 * 1024 * 1024;

/// The types left to F3D: models and nothing else (it reads some pictures and medical scans too), and not those of the built-in preview
/// (PR 3131: obj, stl, ply, fbx, gltf, glb, usda, abc). A usd is most often the binary kind, which that one does not read.
pub const EXTENSIONS: &[&str] = &["step", "stp", "iges", "igs", "brep", "dae", "3ds", "3mf", "off", "usd", "usdc", "usdz", "wrl", "vrml", "drc", "splat", "spz"];

/// Whether a file with this extension (lower case) is a model F3D opens.
pub fn is_model(ext: &str) -> bool {
    EXTENSIONS.contains(&ext)
}

/// The models the built-in preview draws. F3D reads them too, so they turn in their tiles like the others.
const BUILT_IN: &[&str] = &["obj", "stl", "ply", "fbx", "gltf", "glb", "usda", "abc"];

/// Whether a file with this extension (lower case) can be turned in its tile.
pub fn turns(ext: &str) -> bool {
    is_model(ext) || BUILT_IN.contains(&ext)
}

/// The folder F3D's programs are in. The first call looks for it on the disk, so `look_for` makes it on a worker.
fn folder() -> Option<&'static Path> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let usual = std::env::var_os("ProgramFiles").map(|d| PathBuf::from(d).join(r"F3D\bin"));
            usual
                .filter(|d| d.join("f3d.exe").is_file())
                .or_else(|| rf_win::editors::registered_program("F3D", r"bin\f3d.exe").and_then(|exe| exe.parent().map(Path::to_path_buf)))
        })
        .as_deref()
}

/// Finds F3D ahead of the first model. Blocking.
pub fn look_for() {
    folder();
}

pub fn installed() -> bool {
    folder().is_some()
}

/// The program that opens a window.
pub fn viewer() -> Option<PathBuf> {
    folder().map(|d| d.join("f3d.exe"))
}

/// A folder for one turn's pictures, removed with what is in it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Scratch> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("rustyfiles-turn-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir)?;
        Ok(Scratch(dir))
    }

    fn picture(&self, i: usize) -> PathBuf {
        self.0.join(format!("{i}.png"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Drawn this many times larger and made small again: F3D's own edges are steps.
const FINER: u32 = 2;

/// The model from all around, `side` pixels wide and high, the background transparent. `None` when F3D is not there, cannot read it
/// or takes too long, and once `cancel` is set. Blocking, about a second.
pub fn turn(model: &Path, side: u32, cancel: &AtomicBool) -> Option<Vec<image::RgbaImage>> {
    let exe = folder()?.join("f3d-console.exe");
    if std::fs::metadata(model).ok()?.len() > LARGEST {
        return None;
    }
    let scratch = Scratch::new().ok()?;
    let script = scratch.0.join("turn.txt");
    std::fs::write(&script, turn_script(&scratch)).ok()?;
    let mut child = quiet(&exe)
        .arg(model)
        // (the look of its thumbnails, which is what the tile shows until then)
        .arg("--config=thumbnail")
        .arg("--no-background")
        .arg("--verbose=quiet")
        .arg(format!("--resolution={0},{0}", side * FINER))
        .arg(joined("--command-script=", &script))
        // (without an output file it would open its window)
        .arg(joined("--output=", &scratch.0.join("last.png")))
        .spawn()
        .map_err(|e| log::info!("f3d: {e}"))
        .ok()?;
    if !finished(&mut child, cancel) {
        return None;
    }
    (0..TURN).map(|i| image::open(scratch.picture(i)).ok().map(|p| p.thumbnail_exact(side, side).to_rgba8())).collect()
}

fn joined(option: &str, path: &Path) -> std::ffi::OsString {
    let mut arg = std::ffi::OsString::from(option);
    arg.push(path);
    arg
}

fn turn_script(scratch: &Scratch) -> String {
    let mut script = String::new();
    for i in 0..TURN {
        let picture = scratch.picture(i).to_string_lossy().replace('\\', "/");
        script.push_str(&format!("take_screenshot \"{picture}\"\nazimuth_camera {}\n", 360 / TURN));
    }
    script.push_str("exit\n");
    script
}

fn quiet(exe: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    let mut c = Command::new(exe);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    c
}

/// Waits for the program; `false` when it was stopped or failed.
fn finished(child: &mut Child, cancel: &AtomicBool) -> bool {
    let until = Instant::now() + LIMIT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if !cancel.load(Ordering::Relaxed) && Instant::now() < until => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_told_from_what_f3d_also_reads() {
        assert!(is_model("step") && is_model("usdz"));
        assert!(!is_model("glb") && !is_model("obj"), "the built-in preview's own");
        assert!(!is_model("png") && !is_model("dcm"), "a picture and a scan keep their own viewers");
    }

    #[test]
    fn a_turn_is_once_around() {
        let script = turn_script(&Scratch(PathBuf::from(r"C:\Temp dir\t")));
        assert_eq!(script.lines().filter(|l| l.starts_with("take_screenshot \"C:/Temp dir/t/")).count(), TURN);
        assert_eq!(360 % TURN, 0);
    }

    /// Manual: `RF_MODEL` is turned with the F3D installed here. `cargo test -p rf-app --lib f3d -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn turns_a_model() {
        let model = PathBuf::from(std::env::var("RF_MODEL").expect("RF_MODEL names a model"));
        let start = Instant::now();
        let pictures = turn(&model, 320, &AtomicBool::new(false)).expect("no pictures");
        println!("{} pictures in {:?}", pictures.len(), start.elapsed());
        assert_eq!(pictures.len(), TURN);
        assert_ne!(pictures[0], pictures[TURN / 4]);
        assert!(turn(&model, 320, &AtomicBool::new(true)).is_none());
    }
}
