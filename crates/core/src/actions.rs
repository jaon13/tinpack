//! Standard Milestone 1 file and receipt actions supporting rollback and uninstall.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, TinPackError};
use crate::journal::{Action, ActionOutcome, ExecutionContext};
use crate::receipt::{InstallReceipt, RECEIPT_FILENAME};

/// Deploys a single staged file into `install_dir/<rel_path>`, backing up any overwritten file.
pub struct DeployFileAction {
    id: String,
    rel_path: String,
    staged_path: PathBuf,
    verb: String,
    backup_path: Option<PathBuf>,
    created_new: bool,
}

impl DeployFileAction {
    #[must_use]
    pub fn new(rel_path: impl Into<String>, staged_path: PathBuf, verb: impl Into<String>) -> Self {
        let rel = rel_path.into();
        Self {
            id: format!("deploy:{rel}"),
            rel_path: rel,
            staged_path,
            verb: verb.into(),
            backup_path: None,
            created_new: false,
        }
    }
}

impl Action for DeployFileAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("{} {}", self.verb, self.rel_path)
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        if !self.staged_path.exists() {
            return Err(TinPackError::ActionFailed {
                action_id: self.id.clone(),
                message: format!("staged file missing: {}", self.staged_path.display()),
            });
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let dest = ctx.install_dir.join(&self.rel_path);
        if dest.exists() {
            let bak = backup_slot(&ctx.backup_dir, &self.rel_path);
            copy_with_parents(&dest, &bak)?;
            self.backup_path = Some(bak);
        } else {
            self.created_new = true;
        }
        copy_with_parents(&self.staged_path, &dest)?;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let dest = ctx.install_dir.join(&self.rel_path);
        if let Some(bak) = self.backup_path.take() {
            copy_with_parents(&bak, &dest)?;
        } else if self.created_new && dest.exists() {
            fs::remove_file(&dest).map_err(|e| TinPackError::io(&dest, e))?;
        }
        Ok(())
    }
}

/// Writes `<rel_path>.new` alongside a user-modified `preserve_if_modified` configuration file.
pub struct WriteNewSidecarAction {
    id: String,
    rel_path: String,
    staged_path: PathBuf,
    written_path: Option<PathBuf>,
}

impl WriteNewSidecarAction {
    #[must_use]
    pub fn new(rel_path: impl Into<String>, staged_path: PathBuf) -> Self {
        let rel = rel_path.into();
        Self {
            id: format!("sidecar:{rel}"),
            rel_path: rel,
            staged_path,
            written_path: None,
        }
    }
}

impl Action for WriteNewSidecarAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("preserve {} (write {}.new)", self.rel_path, self.rel_path)
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let dest = ctx.install_dir.join(format!("{}.new", self.rel_path));
        copy_with_parents(&self.staged_path, &dest)?;
        self.written_path = Some(dest);
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if let Some(path) = self.written_path.take()
            && path.exists()
        {
            fs::remove_file(&path).map_err(|e| TinPackError::io(&path, e))?;
        }
        Ok(())
    }
}

/// Removes an obsolete or uninstalled file, preserving a rollback backup during upgrades.
pub struct RemoveFileAction {
    id: String,
    rel_path: String,
    backup_path: Option<PathBuf>,
}

impl RemoveFileAction {
    #[must_use]
    pub fn new(rel_path: impl Into<String>) -> Self {
        let rel = rel_path.into();
        Self {
            id: format!("remove:{rel}"),
            rel_path: rel,
            backup_path: None,
        }
    }
}

impl Action for RemoveFileAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("remove {}", self.rel_path)
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let target = ctx.install_dir.join(&self.rel_path);
        if target.exists() {
            let bak = backup_slot(&ctx.backup_dir, &self.rel_path);
            copy_with_parents(&target, &bak)?;
            self.backup_path = Some(bak);
            fs::remove_file(&target).map_err(|e| TinPackError::io(&target, e))?;
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if let Some(bak) = self.backup_path.take() {
            let target = ctx.install_dir.join(&self.rel_path);
            copy_with_parents(&bak, &target)?;
        }
        Ok(())
    }

    fn uninstall(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let target = ctx.install_dir.join(&self.rel_path);
        if target.exists() {
            fs::remove_file(&target).map_err(|e| TinPackError::io(&target, e))?;
        }
        Ok(())
    }
}

/// Atomically writes `install-receipt.json` with rollback restoration of the previous receipt.
pub struct CommitReceiptAction {
    receipt: InstallReceipt,
    backup_path: Option<PathBuf>,
}

impl CommitReceiptAction {
    #[must_use]
    pub fn new(receipt: InstallReceipt) -> Self {
        Self {
            receipt,
            backup_path: None,
        }
    }
}

impl Action for CommitReceiptAction {
    fn id(&self) -> &str {
        "commit-receipt"
    }

    fn describe(&self) -> String {
        format!("commit {RECEIPT_FILENAME} ({})", self.receipt.version)
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let target = ctx.install_dir.join(RECEIPT_FILENAME);
        if target.exists() {
            let bak = backup_slot(&ctx.backup_dir, RECEIPT_FILENAME);
            copy_with_parents(&target, &bak)?;
            self.backup_path = Some(bak);
        }
        self.receipt.save_atomic(&ctx.install_dir)?;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let target = ctx.install_dir.join(RECEIPT_FILENAME);
        if let Some(bak) = self.backup_path.take() {
            copy_with_parents(&bak, &target)?;
        } else if target.exists() {
            fs::remove_file(&target).map_err(|e| TinPackError::io(&target, e))?;
        }
        Ok(())
    }
}

/// Removes `install-receipt.json` during uninstall.
pub struct RemoveReceiptAction;

impl Action for RemoveReceiptAction {
    fn id(&self) -> &str {
        "remove-receipt"
    }

    fn describe(&self) -> String {
        format!("remove {RECEIPT_FILENAME}")
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }

    fn uninstall(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let target = ctx.install_dir.join(RECEIPT_FILENAME);
        if target.exists() {
            fs::remove_file(&target).map_err(|e| TinPackError::io(&target, e))?;
        }
        Ok(())
    }
}

fn backup_slot(backup_dir: &Path, rel_path: &str) -> PathBuf {
    let safe_name = rel_path.replace(['/', '\\', ':'], "_");
    backup_dir.join(safe_name)
}

fn copy_with_parents(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    fs::copy(src, dest).map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}
