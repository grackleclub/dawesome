use super::*;

/// What `edit` did to the `.luarc.json` at `path` so the
/// language server loads dawesome's definitions.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Luarc {
    /// it already does
    Loads { path: PathBuf },
    /// there was none
    Wrote { path: PathBuf },
    /// `folder` was added to the user's file
    Added { path: PathBuf, folder: PathBuf },
    /// left to the user, who adds `line`
    ByHand { path: PathBuf, line: String },
}

impl Pretty for Luarc {
    fn pretty(&self, _color: bool) -> String {
        match self {
            Self::Loads { .. } => String::new(),
            Self::Wrote { path } => format!("wrote {}\n", path.display()),
            Self::Added { path, folder } => {
                format!("added {} to {}\n", folder.display(), path.display())
            }
            Self::ByHand { path, line } => format!(
                "to load dawesome's definitions, add to {}:\n  {line}\n",
                path.display()
            ),
        }
    }
}

/// `dawesome edit`: what it changed in the home folder at `path`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub path: PathBuf,
    /// each file written or left behind, by its path in the folder
    pub files: Vec<FileChange>,
    pub luarc: Option<Luarc>,
    /// `dawesome edit settings`: the settings the saved file gives
    pub settings: Option<ConfigReport>,
    /// `path` as the user would type it
    pub location: String,
}

/// One file in the home folder and what `dawesome edit` did to it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct FileChange {
    /// relative to the home folder, `/`-separated
    pub path: String,
    pub action: FileAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    /// a new file
    Added,
    /// a file rewritten, as settings.lua with newer options
    Updated,
    /// a stock file written again with its stock version
    Replaced,
    /// a stock file deleted, as stock no longer has it
    Removed,
    /// a file left as it was, as one `--restore` was told not to replace
    Kept,
}

impl FileAction {
    pub(super) fn verb(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Updated => "updated",
            Self::Replaced => "replaced",
            Self::Removed => "removed",
            Self::Kept => "kept",
        }
    }
}

impl FileChange {
    pub fn added(path: String) -> Self {
        Self {
            path,
            action: FileAction::Added,
        }
    }

    pub fn updated(path: String) -> Self {
        Self {
            path,
            action: FileAction::Updated,
        }
    }

    pub fn replaced(path: String) -> Self {
        Self {
            path,
            action: FileAction::Replaced,
        }
    }

    pub fn removed(path: String) -> Self {
        Self {
            path,
            action: FileAction::Removed,
        }
    }

    pub fn kept(path: String) -> Self {
        Self {
            path,
            action: FileAction::Kept,
        }
    }
}

/// One file's line under the home folder's header, verbs aligned.
pub(super) fn file_line(verb: &str, path: &str) -> String {
    format!("  {verb:<8}  {path}\n")
}

impl Luarc {
    /// The home folder's `.luarc.json` as one of its file lines, or the
    /// line to add by hand.
    pub fn file_line(&self) -> String {
        match self {
            Self::Loads { .. } => String::new(),
            Self::Wrote { .. } => file_line(FileAction::Added.verb(), ".luarc.json"),
            Self::Added { .. } => file_line(FileAction::Updated.verb(), ".luarc.json"),
            by_hand @ Self::ByHand { .. } => by_hand.pretty(false),
        }
    }
}

impl Pretty for Custom {
    fn pretty(&self, _color: bool) -> String {
        let mut out = format!("{}\n", self.location);
        for file in &self.files {
            out += &file_line(file.action.verb(), &file.path);
        }
        if let Some(luarc) = &self.luarc {
            out += &luarc.file_line();
        }
        out
    }
}

/// `dawesome edit --sync --dry-run`, or `--restore --dry-run`: what it
/// would change in the home folder at `path`, which it leaves as it is.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncPlan {
    pub path: PathBuf,
    /// `path` as the user would type it
    pub location: String,
    /// each file it would add, write again, or delete, by its path in the
    /// folder
    pub files: Vec<FileChange>,
    /// the options settings.lua would gain, by path
    pub options: Vec<String>,
}

impl Pretty for SyncPlan {
    fn pretty(&self, _color: bool) -> String {
        let mut out = format!("{} (dry run: nothing written)\n", self.location);
        if self.files.is_empty() {
            out += "  up to date\n";
        }
        for file in &self.files {
            let verb = match file.action {
                FileAction::Added => "add",
                FileAction::Updated => "rewrite",
                FileAction::Replaced => "replace",
                FileAction::Removed => "remove",
                FileAction::Kept => "keep",
            };
            out += &file_line(verb, &file.path);
        }
        for option in &self.options {
            out += &format!("  {:<8}    + {option}\n", "");
        }
        out
    }
}

/// `dawesome edit --path`: the home folder, or the file named.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct EditPath {
    pub path: PathBuf,
}

impl Pretty for EditPath {
    fn pretty(&self, _color: bool) -> String {
        format!("{}\n", self.path.display())
    }
}
