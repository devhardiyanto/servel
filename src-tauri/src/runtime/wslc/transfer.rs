use super::*;

/// Salin file host ke `dest` di container.
///
/// Jalur 1 (terbukti di `servel.ps1`): `container cp <leaf> <name>:/tmp/` dengan
/// cwd = folder file, lalu rename. Path Windows utuh tidak dipakai karena `D:`
/// bisa terbaca sebagai `<container>:<path>`, dan tujuan berupa nama file baru
/// ditolak WSLC (ERROR_PATH_NOT_FOUND) — tujuan harus direktori.
/// Jalur 2: stream byte mentah lewat stdin (`exec -i … cat > dest`).
pub async fn copy_file_into(name: &str, host: &std::path::Path, dest: &str) -> Result<(), String> {
    let leaf = host
        .file_name()
        .and_then(|f| f.to_str())
        .ok_or("file name is not valid")?
        .to_string();
    let dir = host.parent().map(std::path::Path::to_path_buf).unwrap_or_default();

    let cp = {
        let _guard = LOCK.lock().await;
        let mut cmd = command(&owned(&["container", "cp", &leaf, &format!("{}:/tmp/", name)]));
        cmd.current_dir(&dir).stdout(Stdio::null()).stderr(Stdio::null());
        tokio::time::timeout(RUN_TIMEOUT, cmd.status()).await
    };
    if matches!(cp, Ok(Ok(s)) if s.success()) {
        let mv = owned(&[
            "exec", "-e", &format!("SRC={}", leaf), name, "sh", "-c",
            &format!(r#"mv -f "/tmp/$SRC" {}"#, dest),
        ]);
        if capture_ok(&mv, QUERY_TIMEOUT).await.is_ok() {
            return Ok(());
        }
    }

    // Fallback: stdin.
    use tokio::io::AsyncWriteExt;
    let _guard = LOCK.lock().await;
    let mut child = command(&owned(&["exec", "-i", name, "sh", "-c", &format!("cat > {}", dest)]))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run wslc: {}", e))?;
    let mut stdin = child.stdin.take().ok_or("wslc stdin not available")?;
    let mut file = tokio::fs::File::open(host)
        .await
        .map_err(|e| format!("could not open {}: {}", host.display(), e))?;
    tokio::io::copy(&mut file, &mut stdin)
        .await
        .map_err(|e| format!("could not send the file to the container: {}", e))?;
    stdin.shutdown().await.ok();
    drop(stdin);
    let out = tokio::time::timeout(RUN_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "sending the file to the container timed out".to_string())?
        .map_err(|e| format!("waiting for wslc failed: {}", e))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "container cp and stdin both failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
