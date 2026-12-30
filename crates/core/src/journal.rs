//! Transactional `Action` trait and reverse-rollback `ActionJournal`.

use std::path::PathBuf;

use crate::error::{Result, TinPackError};
use crate::logging::RunLogger;

/// Shared runtime state passed to every action during preflight, execute, rollback, or uninstall.
pub struct ExecutionContext<'a> {
    pub install_dir: PathBuf,
    pub backup_dir: PathBuf,
    pub dry_run: bool,
    pub logger: &'a RunLogger,
}

/// Result returned when an action succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ActionOutcome {
    pub reboot_required: bool,
}

/// Uniform contract implemented by every TinPack installer, updater, and restore step.
pub trait Action: Send + Sync {
    fn id(&self) -> &str;
    fn describe(&self) -> String;
    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }
    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome>;
    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()>;
    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }
}

/// Summary returned by [`ActionJournal::execute_plan`].
#[derive(Debug, Clone)]
pub struct ExecutionReport {
    pub planned_steps: Vec<String>,
    pub executed_count: usize,
    pub reboot_required: bool,
}

/// Runs a planned sequence of [`Action`] items with preflight validation and reverse rollback.
pub struct ActionJournal;

impl ActionJournal {
    /// Preflight all actions, optionally stop on `dry_run`, otherwise execute with rollback on error.
    pub fn execute_plan(
        mut actions: Vec<Box<dyn Action>>,
        ctx: &mut ExecutionContext<'_>,
    ) -> Result<ExecutionReport> {
        let planned_steps: Vec<String> = actions.iter().map(|a| a.describe()).collect();
        for action in &actions {
            action.preflight(ctx)?;
        }
        if ctx.dry_run {
            for step in &planned_steps {
                ctx.logger.info(&format!("[dry-run] {step}"));
            }
            return Ok(ExecutionReport {
                planned_steps,
                executed_count: 0,
                reboot_required: false,
            });
        }

        let total = actions.len();
        let mut completed_indices = Vec::with_capacity(total);
        let mut reboot_required = false;

        for (idx, action) in actions.iter_mut().enumerate() {
            let desc = action.describe();
            let pct = progress_percent(idx, total);
            ctx.logger.progress(&desc, pct);

            match action.execute(ctx) {
                Ok(outcome) => {
                    if outcome.reboot_required {
                        reboot_required = true;
                    }
                    completed_indices.push(idx);
                }
                Err(err) => {
                    ctx.logger.error(&format!(
                        "action '{}' failed ({err}); rolling back {} step(s)",
                        action.id(),
                        completed_indices.len()
                    ));
                    for done_idx in completed_indices.into_iter().rev() {
                        let rb_action = &mut actions[done_idx];
                        if let Err(rb_err) = rb_action.rollback(ctx) {
                            ctx.logger.warn(&format!(
                                "rollback failed for '{}': {rb_err}",
                                rb_action.id()
                            ));
                        }
                    }
                    return Err(err);
                }
            }
        }

        Ok(ExecutionReport {
            planned_steps,
            executed_count: total,
            reboot_required,
        })
    }

    /// Run `uninstall` across actions in reverse order.
    pub fn execute_uninstall(
        mut actions: Vec<Box<dyn Action>>,
        ctx: &mut ExecutionContext<'_>,
    ) -> Result<ExecutionReport> {
        let planned_steps: Vec<String> = actions.iter().rev().map(|a| a.describe()).collect();
        if ctx.dry_run {
            for step in &planned_steps {
                ctx.logger.info(&format!("[dry-run] {step}"));
            }
            return Ok(ExecutionReport {
                planned_steps,
                executed_count: 0,
                reboot_required: false,
            });
        }

        let total = actions.len();
        for (idx, action) in actions.iter_mut().rev().enumerate() {
            let pct = progress_percent(idx, total);
            ctx.logger.progress(&action.describe(), pct);
            if let Err(err) = action.uninstall(ctx) {
                return Err(TinPackError::ActionFailed {
                    action_id: action.id().to_owned(),
                    message: err.to_string(),
                });
            }
        }

        Ok(ExecutionReport {
            planned_steps,
            executed_count: total,
            reboot_required: false,
        })
    }
}

fn progress_percent(idx: usize, total: usize) -> u8 {
    ((idx + 1) * 100)
        .checked_div(total)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::DeployFileAction;
    use std::fs;

    struct FailingAction;

    impl Action for FailingAction {
        fn id(&self) -> &str {
            "inject-failure"
        }
        fn describe(&self) -> String {
            "Inject deterministic failure".to_owned()
        }
        fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
            Err(TinPackError::ActionFailed {
                action_id: self.id().to_owned(),
                message: "simulated boom".to_owned(),
            })
        }
        fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn rolls_back_created_and_overwritten_files_on_failure() {
        let temp = tempfile::tempdir().unwrap();
        let install_dir = temp.path().join("install");
        let staged_dir = temp.path().join("staged");
        let backup_dir = temp.path().join("backup");
        fs::create_dir_all(&install_dir).unwrap();
        fs::create_dir_all(&staged_dir).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let existing = install_dir.join("app.exe");
        fs::write(&existing, b"old-binary-v1").unwrap();
        let staged_app = staged_dir.join("app.exe");
        fs::write(&staged_app, b"new-binary-v2").unwrap();
        let staged_extra = staged_dir.join("extra.dll");
        fs::write(&staged_extra, b"extra-v2").unwrap();

        let actions: Vec<Box<dyn Action>> = vec![
            Box::new(DeployFileAction::new("app.exe", staged_app, "overwrite")),
            Box::new(DeployFileAction::new("extra.dll", staged_extra, "create")),
            Box::new(FailingAction),
        ];
        let logger = RunLogger::silent();
        let mut ctx = ExecutionContext {
            install_dir: install_dir.clone(),
            backup_dir,
            dry_run: false,
            logger: &logger,
        };

        assert!(ActionJournal::execute_plan(actions, &mut ctx).is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"old-binary-v1");
        assert!(!install_dir.join("extra.dll").exists());
    }
}
