//! `viprs plot-defaults` (libviprs-cli#162, step 7 of the plan on libviprs#1670): write the built-in plot style
//! table and plotter config out as real files, store the user's own pair for later plots, show what a plot
//! would use and where each file comes from, and clear the stored pair. The same walk decides what
//! `viprs plot` uses.
//!
//! ```text
//! viprs plot-defaults write DIR [--force]         the built-in .ctb and .pc3, as files, in DIR
//! viprs plot-defaults set [--ctb F] [--pc3 F] [--images DIR] [--xrefs DIR] [--underlays DIR] [--fonts DIR]   store copies (a directory by its path) as the default
//! viprs plot-defaults show [--json]               the directory, and per file the level it comes from
//! viprs plot-defaults clear [--ctb] [--pc3] [--images] [--xrefs] [--underlays] [--fonts]   remove the stored default (all of them without a flag)
//! ```
//!
//! The precedence is walked per file and independently: the flag (`--ctb`, `--pc3`), then the variable
//! (`LIBVIPRS_PLOT_CTB`, `LIBVIPRS_PLOT_PC3`), then the stored default, then the built-in. The image files a DWG names
//! walk the same levels (`--images`, `LIBVIPRS_PLOT_IMAGES`, the stored directory, none), libviprs-cli#166, and so do the xrefs and
//! underlays directories (`--xrefs`, `LIBVIPRS_PLOT_XREFS`, `--underlays`, `LIBVIPRS_PLOT_UNDERLAYS`, libviprs-cli#167; `--xrefs none` and
//! `--underlays none` switch a stored one off for one run), and the fonts directory too (`--fonts`, `LIBVIPRS_PLOT_FONTS`, libviprs-cli#176). `--no-defaults`
//! skips the variable and the stored default and never the flag; `--ctb none` is its own answer for the
//! table (the objects' own colours and widths). The core has two levels of its own (what the caller set,
//! else the built-in); this is the caller that walks the other two (libviprs#1670, decisions 5 to 8).
//!
//! The config directory is the core's: `LIBVIPRS_CONFIG_DIR` when absolute, else `$XDG_CONFIG_HOME/libviprs`
//! or `~/.config/libviprs` (Linux), `~/Library/Application Support/libviprs` (macOS) or
//! `%APPDATA%\libviprs` (Windows), a relative value ignored. Nothing here creates it unless `set` is asked
//! to, and a plot never does.
//!
//! # Exit codes
//!
//! 0 when it did what it was asked, 1 when a file was refused (with the core's code), a variable names a
//! file that is not there, a stored default no longer loads (`plot-default-unreadable`), the config directory
//! is not usable or the build lacks `pvec-convert`, and 2 for a usage mistake.

use std::path::PathBuf;

use clap::{Args, Subcommand};

use crate::usage_error;

/// `viprs plot-defaults`.
#[derive(Args)]
pub(crate) struct PlotDefaultsArgs {
    #[command(subcommand)]
    verb: Verb,
}

#[derive(Subcommand)]
enum Verb {
    /// Write the built-in plot style table and PDF plotter config into DIR as libviprs-monochrome.ctb and
    /// libviprs-pdf.pc3, real files AutoCAD can open. DIR is created when it does not exist. A file
    /// already there is kept unless --force, and a symlink is never written through.
    Write {
        /// The directory the two files go into.
        dir: PathBuf,
        /// Replace a regular file that is already there.
        #[arg(long)]
        force: bool,
    },
    /// Store copies of a .ctb and a .pc3 as the default for later plots, under the config directory
    /// (plot/default.ctb and plot/default.pc3, private to the user). Each is checked the way a plot
    /// reads it, and nothing is stored when either is refused.
    Set {
        /// The plot style table (a .ctb) to store.
        #[arg(long, value_name = "FILE")]
        ctb: Option<PathBuf>,
        /// The plotter config (a .pc3, JSON) to store.
        #[arg(long, value_name = "FILE")]
        pc3: Option<PathBuf>,
        /// The directory the image files of a DWG are read from. It is stored as its absolute path, after every
        /// image file in it has been checked the way a plot reads it.
        #[arg(long, value_name = "DIR")]
        images: Option<PathBuf>,
        /// The directory the xrefs of a DWG are looked up in, stored as its absolute path.
        #[arg(long, value_name = "DIR")]
        xrefs: Option<PathBuf>,
        /// The directory the underlays of a DWG are looked up in, stored as its absolute path.
        #[arg(long, value_name = "DIR")]
        underlays: Option<PathBuf>,
        /// The directory the fonts a DWG's text styles name are read from, stored as its absolute path.
        #[arg(long, value_name = "DIR")]
        fonts: Option<PathBuf>,
    },
    /// Print the config directory and, per file, where a plot would take it from: the flag, the
    /// variable, the stored default or the built-in. The flags are the ones viprs plot has.
    Show {
        /// One JSON object instead of text.
        #[arg(long)]
        json: bool,
        /// Show the walk as if plotted with this table (none for the objects' own colours).
        #[arg(long, value_name = "FILE")]
        ctb: Option<PathBuf>,
        /// Show the walk as if plotted with this plotter config.
        #[arg(long, value_name = "FILE")]
        pc3: Option<PathBuf>,
        /// Show the walk as if plotted with this images directory.
        #[arg(long, value_name = "DIR")]
        images: Option<PathBuf>,
        /// Show the walk as if plotted with this xrefs directory (none for no directory).
        #[arg(long, value_name = "DIR")]
        xrefs: Option<PathBuf>,
        /// Show the walk as if plotted with this underlays directory (none for no directory).
        #[arg(long, value_name = "DIR")]
        underlays: Option<PathBuf>,
        /// Show the walk as if plotted with this fonts directory (none for no directory).
        #[arg(long, value_name = "DIR")]
        fonts: Option<PathBuf>,
        /// Skip the variables and the stored default.
        #[arg(long)]
        no_defaults: bool,
    },
    /// Remove the stored default: both files, or only the one named.
    Clear {
        /// Only the stored plot style table.
        #[arg(long)]
        ctb: bool,
        /// Only the stored plotter config.
        #[arg(long)]
        pc3: bool,
        /// Only the stored images directory.
        #[arg(long)]
        images: bool,
        /// Only the stored xrefs directory.
        #[arg(long)]
        xrefs: bool,
        /// Only the stored underlays directory.
        #[arg(long)]
        underlays: bool,
        /// Only the stored fonts directory.
        #[arg(long)]
        fonts: bool,
    },
}

pub(crate) fn run(args: PlotDefaultsArgs) {
    if let Verb::Set {
        ctb: None,
        pc3: None,
        images: None,
        xrefs: None,
        underlays: None,
        fonts: None,
    } = &args.verb
    {
        usage_error(
            "set needs a file to store",
            "give --ctb FILE, --pc3 FILE, --images DIR, --xrefs DIR, --underlays DIR, --fonts DIR or any of them",
        );
    }
    #[cfg(feature = "pvec-convert")]
    imp::run(args.verb);
    #[cfg(not(feature = "pvec-convert"))]
    {
        let _ = args;
        crate::operational_error(
            "`viprs plot-defaults` is not in this build; rebuild with `--features pvec-convert`",
        );
    }
}

/// Where a plot file comes from, in the order the walk tries them.
#[cfg(feature = "pvec-convert")]
pub(crate) enum Source {
    /// `--ctb FILE` or `--pc3 FILE`.
    Flag(PathBuf),
    /// `LIBVIPRS_PLOT_CTB` or `LIBVIPRS_PLOT_PC3`: the variable's name and the file it names.
    Env(&'static str, PathBuf),
    /// The stored default.
    Stored(PathBuf),
    /// The built-in file the core carries.
    BuiltIn,
    /// `--ctb none`: no table, the objects' own colours and widths.
    None,
}

/// A file the walk settled on, and its bytes (none for the built-in and `none`).
#[cfg(feature = "pvec-convert")]
pub(crate) struct Pick {
    pub(crate) source: Source,
    bytes: Vec<u8>,
}

#[cfg(feature = "pvec-convert")]
pub(crate) use imp::{describe, describe_dir, device, pick_dir, stage_images, table, walk};

#[cfg(feature = "pvec-convert")]
mod imp {
    use super::*;

    use std::fs;
    use std::io::{ErrorKind, Read, Write};
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    use libviprs::cad::plot_defaults::{self, PlotDefaultFile};
    use libviprs::cad::plot_files::{
        MAX_PLOT_FILE_BYTES, Pc3File, PlotDevice, PlotStyleTable, default_pc3, default_plot_style,
        load_pc3, load_plot_style,
    };
    use libviprs::cad::plot_files::{MAX_PLOT_IMAGE_BYTES, PlotImageBudget};

    use crate::operational_error;

    /// The usual place for the defaults, from the real environment: `None` when no absolute directory
    /// can be worked out.
    fn config_dir() -> Option<PathBuf> {
        plot_defaults::config_dir(std::env::consts::OS, |name| std::env::var(name).ok())
    }

    /// The config directory, or the exit that says how to name one.
    fn config_dir_or_exit() -> PathBuf {
        config_dir().unwrap_or_else(|| {
            operational_error(
                "no usable config directory: set LIBVIPRS_CONFIG_DIR to an absolute path",
            )
        })
    }

    /// The name the core stores a default under, inside `plot/`.
    fn stored_name(which: PlotDefaultFile) -> &'static str {
        match which {
            PlotDefaultFile::Ctb => "default.ctb",
            PlotDefaultFile::Pc3 => "default.pc3",
            PlotDefaultFile::Images => "images.dir",
            PlotDefaultFile::Xrefs => "xrefs.dir",
            PlotDefaultFile::Underlays => "underlays.dir",
            PlotDefaultFile::Fonts => "fonts.dir",
            _ => unreachable!("the CLI only asks for the .ctb, .pc3 and directory defaults"),
        }
    }

    fn variable(which: PlotDefaultFile) -> &'static str {
        match which {
            PlotDefaultFile::Ctb => "LIBVIPRS_PLOT_CTB",
            PlotDefaultFile::Pc3 => "LIBVIPRS_PLOT_PC3",
            PlotDefaultFile::Images => "LIBVIPRS_PLOT_IMAGES",
            PlotDefaultFile::Xrefs => "LIBVIPRS_PLOT_XREFS",
            PlotDefaultFile::Underlays => "LIBVIPRS_PLOT_UNDERLAYS",
            PlotDefaultFile::Fonts => "LIBVIPRS_PLOT_FONTS",
            _ => unreachable!("the CLI only asks for the .ctb, .pc3 and directory defaults"),
        }
    }

    /// One line for a source, as `show` and `plot` both print it.
    pub(crate) fn describe(which: PlotDefaultFile, source: &Source) -> String {
        match (source, which) {
            (Source::Flag(p), PlotDefaultFile::Ctb) => format!("--ctb {}", p.display()),
            (Source::Flag(p), PlotDefaultFile::Pc3) => format!("--pc3 {}", p.display()),
            (Source::Flag(p), PlotDefaultFile::Images) => format!("--images {}", p.display()),
            (Source::Flag(p), PlotDefaultFile::Xrefs) => format!("--xrefs {}", p.display()),
            (Source::Flag(p), PlotDefaultFile::Underlays) => format!("--underlays {}", p.display()),
            (Source::Flag(p), PlotDefaultFile::Fonts) => format!("--fonts {}", p.display()),
            (Source::Env(var, p), _) => format!("{var} {}", p.display()),
            (Source::Stored(p), _) => format!("stored default {}", p.display()),
            (Source::BuiltIn, PlotDefaultFile::Ctb) => "built-in monochrome".to_owned(),
            (Source::BuiltIn, PlotDefaultFile::Pc3) => "built-in PDF".to_owned(),
            (
                Source::BuiltIn | Source::None,
                PlotDefaultFile::Images
                | PlotDefaultFile::Xrefs
                | PlotDefaultFile::Underlays
                | PlotDefaultFile::Fonts,
            ) => "none".to_owned(),
            (Source::None, _) => "none, the objects' own colours and widths".to_owned(),
            (Source::Flag(p), _) => p.display().to_string(),
            (Source::BuiltIn, _) => "none".to_owned(),
        }
    }

    /// A plot file's bytes, read through a cap one byte past the core's, so the loader refuses an
    /// oversize file by its own rule and a huge one is never read whole.
    fn read_plot_file(path: &Path, label: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        let read = fs::File::open(path).and_then(|f| {
            f.take(MAX_PLOT_FILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
        });
        if let Err(e) = read {
            operational_error(&format!("{label}: cannot read {}: {e}", path.display()));
        }
        bytes
    }

    /// The level one file comes from. The flag first, then (unless `no_defaults`) the variable, then the
    /// stored default, then the built-in. A file a level names that cannot be read is an error and the
    /// walk does not go on, so a typo never falls back to something else.
    fn pick(which: PlotDefaultFile, flag: Option<&Path>, no_defaults: bool) -> Pick {
        let read = |source: Source| {
            let path = match &source {
                Source::Flag(p) | Source::Env(_, p) | Source::Stored(p) => p.clone(),
                Source::BuiltIn | Source::None => unreachable!("only a file is read"),
            };
            let bytes = read_plot_file(&path, &describe(which, &source));
            Pick { source, bytes }
        };
        if let Some(path) = flag {
            if which == PlotDefaultFile::Ctb && path == Path::new("none") {
                return Pick {
                    source: Source::None,
                    bytes: Vec::new(),
                };
            }
            return read(Source::Flag(path.to_owned()));
        }
        if !no_defaults {
            let var = variable(which);
            if let Some(value) = std::env::var_os(var).filter(|v| !v.is_empty()) {
                return read(Source::Env(var, PathBuf::from(value)));
            }
            if let Some(dir) = config_dir() {
                match plot_defaults::load(&dir, which) {
                    Ok(Some(bytes)) => {
                        let path = dir.join("plot").join(stored_name(which));
                        return Pick {
                            source: Source::Stored(path),
                            bytes,
                        };
                    }
                    Ok(None) => {}
                    Err(e) => operational_error(&format!("{e} ({})", e.code())),
                }
            }
        }
        Pick {
            source: Source::BuiltIn,
            bytes: Vec::new(),
        }
    }

    /// One line for a directory pick (images, xrefs, underlays or fonts), as `show` and `plot` both print it.
    pub(crate) fn describe_dir(which: PlotDefaultFile, pick: &Option<(Source, PathBuf)>) -> String {
        match pick {
            Some((Source::Stored(file), dir)) => {
                format!("stored default {} ({})", file.display(), dir.display())
            }
            Some((source, _)) => describe(which, source),
            None => "none".to_owned(),
        }
    }

    /// A directory kind (images, xrefs, underlays or fonts): the flag, then (unless `no_defaults`) its variable, then the
    /// stored default, then none. A directory a level names that is not there is an error and the walk does not go
    /// on, as for the files (libviprs-cli#166). `none` as the flag of the xrefs, underlays or fonts is no directory for
    /// the run, whatever is stored (libviprs-cli#167).
    pub(crate) fn pick_dir(
        which: PlotDefaultFile,
        flag: Option<&Path>,
        no_defaults: bool,
    ) -> Option<(Source, PathBuf)> {
        let checked = |source: Source, dir: PathBuf| {
            if !dir.is_dir() {
                operational_error(&format!(
                    "{}: {} is not a directory",
                    describe(which, &source),
                    dir.display()
                ));
            }
            Some((source, dir))
        };
        if let Some(dir) = flag {
            if which != PlotDefaultFile::Images && dir == Path::new("none") {
                return None;
            }
            return checked(Source::Flag(dir.to_owned()), dir.to_owned());
        }
        if no_defaults {
            return None;
        }
        let var = variable(which);
        if let Some(value) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            let dir = PathBuf::from(value);
            return checked(Source::Env(var, dir.clone()), dir);
        }
        let config = config_dir()?;
        match plot_defaults::load(&config, which) {
            Ok(Some(bytes)) => {
                let file = config.join("plot").join(stored_name(which));
                let dir = PathBuf::from(String::from_utf8_lossy(&bytes).into_owned());
                checked(Source::Stored(file), dir)
            }
            Ok(None) => None,
            Err(e) => operational_error(&format!("{e} ({})", e.code())),
        }
    }

    /// The most files that are looked at in one images directory.
    const MAX_IMAGE_FILES: usize = 4096;

    /// A private scratch directory holding the image files of a plot, each read through the core's bounded
    /// loader: every image file of `dir` (by extension), then each `NAME=FILE` of `files` under its NAME,
    /// replacing a file of `dir` of that name with the case ignored. A file the loader refuses ends the run
    /// with exit 1 and the core's code, and the scratch directory is gone before it does.
    pub(crate) fn stage_images(dir: Option<&Path>, files: &[(String, PathBuf)]) -> PathBuf {
        let scratch = scratch_dir();
        let refuse = |message: String| -> ! {
            let _ = fs::remove_dir_all(&scratch);
            operational_error(&message)
        };
        let mut budget = PlotImageBudget::new();
        let mut put = |name: &str, path: &Path| {
            let label = path.display();
            let mut bytes = Vec::new();
            let read = fs::File::open(path).and_then(|f| {
                f.take(MAX_PLOT_IMAGE_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
            });
            if let Err(e) = read {
                refuse(format!("cannot read {label}: {e}"));
            }
            if let Err(e) = budget.load(&bytes) {
                refuse(format!("{label}: {e} ({})", e.code()));
            }
            // A name that is already staged under another case goes, so the later file wins.
            if let Ok(staged) = fs::read_dir(&scratch) {
                for e in staged.filter_map(Result::ok) {
                    if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
                        let _ = fs::remove_file(e.path());
                    }
                }
            }
            if let Err(e) = fs::write(scratch.join(name), &bytes) {
                refuse(format!("cannot stage {label}: {e}"));
            }
        };
        if let Some(dir) = dir {
            let mut found: Vec<(String, PathBuf)> = fs::read_dir(dir)
                .unwrap_or_else(|e| {
                    refuse(format!("cannot read {}: {e}", dir.display()));
                })
                .filter_map(Result::ok)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let ext = Path::new(&name)
                        .extension()?
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"]
                        .contains(&ext.as_str())
                        .then(|| (name, e.path()))
                })
                .collect();
            found.sort();
            if found.len() > MAX_IMAGE_FILES {
                refuse(format!(
                    "{} holds {} image files, over the {MAX_IMAGE_FILES} a plot reads",
                    dir.display(),
                    found.len()
                ));
            }
            for (name, path) in &found {
                put(name, path);
            }
        }
        for (name, path) in files {
            put(name, path);
        }
        scratch
    }

    /// Walks both files: the table, then the plotter config.
    pub(crate) fn walk(ctb: Option<&Path>, pc3: Option<&Path>, no_defaults: bool) -> (Pick, Pick) {
        (
            pick(PlotDefaultFile::Ctb, ctb, no_defaults),
            pick(PlotDefaultFile::Pc3, pc3, no_defaults),
        )
    }

    /// The table the pick stands for, through the core's loader. `None` is the built-in, which the core
    /// applies itself when it is handed no table; `--ctb none` is the identity table.
    pub(crate) fn table(pick: &Pick) -> Option<PlotStyleTable> {
        let label = describe(PlotDefaultFile::Ctb, &pick.source);
        match &pick.source {
            Source::BuiltIn => None,
            Source::None => Some(PlotStyleTable::identity("none.ctb")),
            Source::Flag(p) | Source::Env(_, p) | Source::Stored(p) => {
                let name = p
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                Some(
                    load_plot_style(&name, &pick.bytes).unwrap_or_else(|e| {
                        operational_error(&format!("{label}: {e} ({})", e.code()))
                    }),
                )
            }
        }
    }

    /// The device facts the pick stands for, through the core's loader: the built-in PDF device for the
    /// built-in file. A binary PC3 is read and kept whole by the core but has no media to read, so it
    /// fills nothing and says so.
    pub(crate) fn device(pick: &Pick) -> Option<PlotDevice> {
        let label = describe(PlotDefaultFile::Pc3, &pick.source);
        match &pick.source {
            Source::BuiltIn => {
                Some(PlotDevice::from_pc3(&default_pc3()).expect("the built-in PC3 names a device"))
            }
            Source::None => None,
            Source::Flag(_) | Source::Env(..) | Source::Stored(_) => match load_pc3(&pick.bytes) {
                Ok(Pc3File::Json(pc3)) => Some(PlotDevice::from_pc3(&pc3).unwrap_or_else(|e| {
                    operational_error(&format!("{label}: {e} ({})", e.code()))
                })),
                Ok(_) => {
                    eprintln!(
                        "note: {label} is a binary PC3, which the core keeps but does not read the paper from, so it fills nothing"
                    );
                    None
                }
                Err(e) => operational_error(&format!("{label}: {e} ({})", e.code())),
            },
        }
    }

    pub(super) fn run(verb: Verb) {
        match verb {
            Verb::Write { dir, force } => write(&dir, force),
            Verb::Set {
                ctb,
                pc3,
                images,
                xrefs,
                underlays,
                fonts,
            } => set(
                ctb.as_deref(),
                pc3.as_deref(),
                [
                    (PlotDefaultFile::Images, "--images", images.as_deref()),
                    (PlotDefaultFile::Xrefs, "--xrefs", xrefs.as_deref()),
                    (
                        PlotDefaultFile::Underlays,
                        "--underlays",
                        underlays.as_deref(),
                    ),
                    (PlotDefaultFile::Fonts, "--fonts", fonts.as_deref()),
                ],
            ),
            Verb::Show {
                json,
                ctb,
                pc3,
                images,
                xrefs,
                underlays,
                fonts,
                no_defaults,
            } => show(
                json,
                ctb.as_deref(),
                pc3.as_deref(),
                [
                    (PlotDefaultFile::Images, images.as_deref()),
                    (PlotDefaultFile::Xrefs, xrefs.as_deref()),
                    (PlotDefaultFile::Underlays, underlays.as_deref()),
                    (PlotDefaultFile::Fonts, fonts.as_deref()),
                ],
                no_defaults,
            ),
            Verb::Clear {
                ctb,
                pc3,
                images,
                xrefs,
                underlays,
                fonts,
            } => clear([
                (PlotDefaultFile::Ctb, ctb),
                (PlotDefaultFile::Pc3, pc3),
                (PlotDefaultFile::Images, images),
                (PlotDefaultFile::Xrefs, xrefs),
                (PlotDefaultFile::Underlays, underlays),
                (PlotDefaultFile::Fonts, fonts),
            ]),
        }
    }

    /// `write DIR`: both files are checked first, so a refusal writes neither, and each goes to a name of
    /// its own and is renamed into place.
    fn write(dir: &Path, force: bool) {
        let files = [
            (
                "libviprs-monochrome.ctb",
                default_plot_style().to_bytes().unwrap_or_else(|e| {
                    operational_error(&format!("cannot build the built-in table: {e:?}"))
                }),
            ),
            ("libviprs-pdf.pc3", default_pc3().to_bytes()),
        ];
        if let Err(e) = fs::create_dir_all(dir) {
            operational_error(&format!("cannot create {}: {e}", dir.display()));
        }
        for (name, _) in &files {
            let target = dir.join(name);
            match fs::symlink_metadata(&target) {
                Ok(m) if m.file_type().is_symlink() => operational_error(&format!(
                    "{} is a symlink, and a default is never written through one",
                    target.display()
                )),
                Ok(m) if !m.file_type().is_file() => {
                    operational_error(&format!("{} is not a regular file", target.display()))
                }
                Ok(_) if !force => operational_error(&format!(
                    "{} already exists; give --force to replace it",
                    target.display()
                )),
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => operational_error(&format!("{}: {e}", target.display())),
            }
        }
        for (name, bytes) in &files {
            let target = dir.join(name);
            let scratch = dir.join(format!(".{name}.{}.tmp", std::process::id()));
            // Without --force the file goes into place with a hard link, which fails when something
            // appeared at the target since the check above, instead of a rename that would replace it.
            let written = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&scratch)
                .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
                .and_then(|()| {
                    if force {
                        fs::rename(&scratch, &target)
                    } else {
                        fs::hard_link(&scratch, &target).and_then(|()| fs::remove_file(&scratch))
                    }
                });
            if let Err(e) = written {
                let _ = fs::remove_file(&scratch);
                operational_error(&format!("cannot write {}: {e}", target.display()));
            }
            eprintln!("written  {}", target.display());
        }
    }

    /// `set`: both files are read and run through the core's checks in a scratch directory first, so a
    /// refusal of either stores neither.
    fn set(
        ctb: Option<&Path>,
        pc3: Option<&Path>,
        dirs: [(PlotDefaultFile, &str, Option<&Path>); 4],
    ) {
        let dir = config_dir_or_exit();
        let mut items: Vec<(PlotDefaultFile, &Path, Vec<u8>)> = [
            (PlotDefaultFile::Ctb, ctb, "--ctb"),
            (PlotDefaultFile::Pc3, pc3, "--pc3"),
        ]
        .into_iter()
        .filter_map(|(which, path, flag)| {
            path.map(|p| {
                (
                    which,
                    p,
                    read_plot_file(p, &format!("{flag} {}", p.display())),
                )
            })
        })
        .collect();
        // A directory is stored by its absolute path. The images in it have been through the loader a plot
        // reads them with first; the xrefs, underlays and fonts are read (and bounded) by the core when a plot uses them.
        for (which, flag, dir) in dirs {
            let Some(d) = dir else { continue };
            let absolute = fs::canonicalize(d)
                .ok()
                .filter(|p| p.is_dir())
                .unwrap_or_else(|| {
                    operational_error(&format!("{flag} {}: not a directory", d.display()))
                });
            if which == PlotDefaultFile::Images {
                let _ = fs::remove_dir_all(stage_images(Some(&absolute), &[]));
            }
            items.push((
                which,
                d,
                absolute.to_string_lossy().into_owned().into_bytes(),
            ));
        }
        let check = scratch_dir();
        let refused = items.iter().find_map(|(which, path, bytes)| {
            plot_defaults::store(&check, *which, bytes)
                .err()
                .map(|e| format!("{}: {e} ({})", path.display(), e.code()))
        });
        let _ = fs::remove_dir_all(&check);
        if let Some(message) = refused {
            operational_error(&message);
        }
        for (which, path, bytes) in &items {
            if let Err(e) = plot_defaults::store(&dir, *which, bytes) {
                operational_error(&format!("{e} ({})", e.code()));
            }
            eprintln!(
                "stored  {}  as  {}",
                path.display(),
                dir.join("plot").join(stored_name(*which)).display()
            );
        }
    }

    /// A scratch directory of our own: a name no other process or earlier call has (process id, clock and
    /// a counter), made with `create_dir` so an existing one is never reused, and 0700 on unix.
    fn scratch_dir() -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        for _ in 0..16 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let path = std::env::temp_dir().join(format!(
                "viprs-plot-defaults-{}-{nanos:x}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            ));
            match builder.create(&path) {
                Ok(()) => return path,
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) => operational_error(&format!("cannot make {}: {e}", path.display())),
            }
        }
        operational_error("cannot find an unused scratch directory name")
    }

    /// The name a directory kind goes by in `show` and in the plot's notes.
    pub(crate) fn json_key(which: PlotDefaultFile) -> &'static str {
        match which {
            PlotDefaultFile::Images => "images",
            PlotDefaultFile::Xrefs => "xrefs",
            PlotDefaultFile::Underlays => "underlays",
            PlotDefaultFile::Fonts => "fonts",
            _ => unreachable!("only the directory kinds have a name"),
        }
    }

    /// `show`: the walk, with each file loaded the way a plot would load it.
    fn show(
        json: bool,
        ctb: Option<&Path>,
        pc3: Option<&Path>,
        dirs: [(PlotDefaultFile, Option<&Path>); 4],
        no_defaults: bool,
    ) {
        let (ctb_pick, pc3_pick) = walk(ctb, pc3, no_defaults);
        let dir_picks = dirs.map(|(which, flag)| (which, pick_dir(which, flag, no_defaults)));
        let _ = table(&ctb_pick);
        let _ = device(&pc3_pick);
        let dir = config_dir();
        let name = |s: &Source| match s {
            Source::Flag(_) => "flag",
            Source::Env(..) => "env",
            Source::Stored(_) => "stored",
            Source::BuiltIn => "built-in",
            Source::None => "none",
        };
        let path = |s: &Source| match s {
            Source::Flag(p) | Source::Env(_, p) | Source::Stored(p) => {
                serde_json::Value::from(p.to_string_lossy().into_owned())
            }
            Source::BuiltIn | Source::None => serde_json::Value::Null,
        };
        if json {
            let mut body = serde_json::json!({
                "config_dir": dir.as_ref().map(|d| d.to_string_lossy().into_owned()),
                "ctb": { "source": name(&ctb_pick.source), "path": path(&ctb_pick.source) },
                "pc3": { "source": name(&pc3_pick.source), "path": path(&pc3_pick.source) },
            });
            for (which, pick) in &dir_picks {
                body[json_key(*which)] = match pick {
                    Some((source, dir)) => serde_json::json!({
                        "source": name(source),
                        "path": dir.to_string_lossy(),
                    }),
                    None => serde_json::json!({ "source": "none", "path": null }),
                };
            }
            println!("{body:#}");
            return;
        }
        match dir {
            Some(d) => println!("config directory: {}", d.display()),
            None => println!(
                "config directory: none usable (set LIBVIPRS_CONFIG_DIR to an absolute path)"
            ),
        }
        println!(
            "plot style table: {}",
            describe(PlotDefaultFile::Ctb, &ctb_pick.source)
        );
        println!(
            "plotter config: {}",
            describe(PlotDefaultFile::Pc3, &pc3_pick.source)
        );
        for (which, pick) in &dir_picks {
            println!(
                "{} directory: {}",
                json_key(*which),
                describe_dir(*which, pick)
            );
        }
    }

    /// `clear`: what was stored goes, what the user gave to `set` stays.
    fn clear(asked: [(PlotDefaultFile, bool); 6]) {
        let dir = config_dir_or_exit();
        let all = !asked.iter().any(|(_, a)| *a);
        let which: Vec<PlotDefaultFile> = asked
            .into_iter()
            .filter_map(|(w, asked)| (all || asked).then_some(w))
            .collect();
        let mut removed = 0;
        for w in which {
            match plot_defaults::clear(&dir, w) {
                Ok(true) => {
                    removed += 1;
                    eprintln!(
                        "cleared  {}",
                        dir.join("plot").join(stored_name(w)).display()
                    );
                }
                Ok(false) => {}
                Err(e) => operational_error(&format!("{e} ({})", e.code())),
            }
        }
        if removed == 0 {
            eprintln!("nothing stored under {}", dir.display());
        }
    }
}
