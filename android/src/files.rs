//! A document descriptor is duplicated before JNI returns. No file contents cross JSON.
use mrx_ssh::{ExecError, ExecOutput, SessionHandle};
use russh_sftp::{client::SftpSession, protocol::OpenFlags};
use serde_json::{Value, json};
use std::os::fd::BorrowedFd;
use tokio::io::AsyncWriteExt;

pub fn run(handle: &SessionHandle, args: &Value) -> Option<Value> {
    let op = args[2].as_str()?.to_owned();
    let path = args[3].as_str()?.to_owned();
    let target = args[4].as_str()?.to_owned();
    let file = if matches!(op.as_str(), "get" | "put") {
        let fd = i32::try_from(args[5].as_u64()?).ok()?;
        // The Java worker holds the descriptor across this blocking call.
        let copy = unsafe { BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .ok()?;
        Some(tokio::fs::File::from_std(copy.into()))
    } else {
        None
    };
    let rx = handle.sftp(move |stream| async move {
        let s = SftpSession::new(stream)
            .await
            .map_err(|_| ExecError::NoChannel)?;
        s.set_timeout(30);
        let result = operation(&s, &op, path, target, file).await;
        let _ = s.close().await;
        let stdout =
            serde_json::to_vec(&result.ok_or(ExecError::Lost)?).map_err(|_| ExecError::Lost)?;
        Ok(ExecOutput {
            stdout,
            ..Default::default()
        })
    });
    let out = rx.blocking_recv().ok()?.ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

async fn operation(
    s: &SftpSession,
    op: &str,
    path: String,
    target: String,
    file: Option<tokio::fs::File>,
) -> Option<Value> {
    match op {
        "list" => {
            let dir = s.canonicalize(path).await.ok()?;
            let mut rows = Vec::new();
            for entry in s.read_dir(dir.clone()).await.ok()? {
                let name = entry.file_name();
                if name == "." || name == ".." || name.contains(['/', '\0']) {
                    continue;
                }
                if rows.len() >= 5000 {
                    return None;
                }
                let meta = entry.metadata();
                rows.push((!meta.is_dir(), name, meta.len(), meta.is_symlink()));
            }
            rows.sort();
            return Some(json!({"dir":dir,"rows":rows}));
        }
        "mkdir" => s.create_dir(path).await.ok()?,
        "rename" => s.rename(path, target).await.ok()?,
        "rmdir" => s.remove_dir(path).await.ok()?,
        "remove" => s.remove_file(path).await.ok()?,
        "get" => {
            let mut dest = file?;
            let mut src = s.open(path).await.ok()?;
            tokio::io::copy(&mut src, &mut dest).await.ok()?;
            dest.flush().await.ok()?;
        }
        "put" => {
            let mut dest = s
                .open_with_flags(
                    path,
                    OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
                )
                .await
                .ok()?;
            tokio::io::copy(&mut file?, &mut dest).await.ok()?;
            dest.shutdown().await.ok()?;
        }
        _ => return None,
    }
    Some(json!({}))
}
