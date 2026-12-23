use super::model::UndoRequest;
use filepilot_history::UndoPrecheck;
use filepilot_safe_file_ops::{
    snapshot_file, ConflictPolicy, LocalSafeFileOperations, MovePlan, MoveRequest,
    SafeFileOperations,
};
use filepilot_storage::{Database, NewOperation};
use std::{fs, path::PathBuf};

pub fn undo(database: &Database, request: UndoRequest) -> Result<(), String> {
    let history = database
        .get_history(&request.history_id)
        .map_err(|error| error.to_string())?;
    if history.status != "completed"
        || history.operation_kind != "move"
        || history.undone_at.is_some()
    {
        return Err("这条记录当前不能撤销。".into());
    }
    let original_path = PathBuf::from(history.source_path.ok_or("历史记录缺少原路径。")?);
    let output_path = PathBuf::from(history.target_path.ok_or("历史记录缺少目标路径。")?);
    let expected_output = history
        .target_snapshot
        .ok_or("历史记录缺少文件快照，无法安全撤销。")?;
    let check = UndoPrecheck {
        expected_output,
        current_output: snapshot_file(&output_path).ok(),
        original_location_occupied: original_path.exists(),
        backup_verified: true,
        active_task_conflict: false,
    };
    let blockers = check.blockers();
    if !blockers.is_empty() {
        return Err(format!("撤销已阻止，避免覆盖或丢失文件：{blockers:?}"));
    }
    if let Some(parent) = original_path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let task_id = database
        .create_task("restore")
        .map_err(|error| error.to_string())?;
    let result = (|| -> Result<filepilot_safe_file_ops::OperationReceipt, String> {
        let plan = MovePlan::prepare(MoveRequest {
            source: output_path.clone(),
            destination: original_path.clone(),
            conflict_policy: ConflictPolicy::Fail,
        })
        .map_err(|error| error.to_string())?;
        LocalSafeFileOperations
            .execute_move(plan)
            .map_err(|error| error.to_string())
    })();
    match result {
        Ok(receipt) => {
            let status = if receipt.source_removed {
                "completed"
            } else {
                "partially_completed"
            };
            database
                .record_operation(NewOperation {
                    task_id: task_id.clone(),
                    operation_kind: "restore".into(),
                    source_path: output_path.to_string_lossy().into_owned(),
                    target_path: original_path.to_string_lossy().into_owned(),
                    status: status.into(),
                    error_message: None,
                    source_snapshot: snapshot_file(&output_path).ok(),
                    target_snapshot: Some(receipt.snapshot),
                })
                .map_err(|error| error.to_string())?;
            database
                .finish_task(&task_id, status, None)
                .map_err(|error| error.to_string())?;
            if !receipt.source_removed {
                return Err("文件已恢复到原位置，但旧输出仍保留，请查看任务记录。".into());
            }
            database
                .mark_history_undone(&request.history_id)
                .map_err(|error| error.to_string())?;
            log::info!(target: "filepilot::history", "operation {} was undone", request.history_id);
            Ok(())
        }
        Err(error) => {
            database
                .record_operation(NewOperation {
                    task_id: task_id.clone(),
                    operation_kind: "restore".into(),
                    source_path: output_path.to_string_lossy().into_owned(),
                    target_path: original_path.to_string_lossy().into_owned(),
                    status: "failed".into(),
                    error_message: Some(error.clone()),
                    source_snapshot: None,
                    target_snapshot: None,
                })
                .map_err(|storage_error| storage_error.to_string())?;
            database
                .finish_task(&task_id, "failed", Some(&error))
                .map_err(|storage_error| storage_error.to_string())?;
            Err(error)
        }
    }
}
