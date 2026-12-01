use crate::disk_space::{write_error, TransferSpace};
use std::path::Path;
use tokio::io::AsyncWriteExt;

/// Only publish a complete file. A unique sibling is removed on every failure,
/// including cancellation and write errors on Windows.
pub async fn save(
    mut response: reqwest::Response,
    target: &Path,
    mut progress: impl FnMut(u64) -> Result<(), String>,
) -> Result<u64, String> {
    let directory = target.parent().ok_or("Не найдена папка модели.")?;
    let total = response.content_length();
    let mut space = TransferSpace::new(directory, total)?;
    let (file, pending) = tempfile::NamedTempFile::new_in(directory)
        .map_err(write_error)?
        .into_parts();
    let mut file = tokio::fs::File::from_std(file);
    let mut written = 0u64;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Не удалось получить файл модели: {e}"))?
    {
        space.before_write(written, chunk.len())?;
        file.write_all(&chunk).await.map_err(write_error)?;
        written += chunk.len() as u64;
        progress(written)?;
    }
    if total.is_some_and(|expected| written != expected) || written == 0 {
        return Err("Модель скачана не полностью. Повторите попытку.".into());
    }
    file.flush().await.map_err(write_error)?;
    file.sync_all().await.map_err(write_error)?;
    drop(file);
    pending.persist(target).map_err(|e| write_error(e.error))?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{io::AsyncReadExt, net::TcpListener};

    async fn response(headers: &str, body: &str) -> reqwest::Response {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let reply = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n{headers}\r\n{body}");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            socket.read(&mut request).await.unwrap();
            socket.write_all(reply.as_bytes()).await.unwrap();
        });
        reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("http://{address}"))
            .send()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn rejects_oversized_response_before_creating_a_partial_file() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("model");
        let response = response("Content-Length: 9000000000000000000\r\n", "").await;
        let error = save(response, &target, |_| panic!("unexpected model data"))
            .await
            .unwrap_err();
        assert!(error.contains("Недостаточно места"));
        assert_eq!(directory.path().read_dir().unwrap().count(), 0);
    }

    #[tokio::test]
    async fn interrupted_unknown_size_download_preserves_target_and_can_be_retried() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("model");
        std::fs::write(&target, b"old").unwrap();
        let error = save(response("", "partial").await, &target, |_| {
            Err("stopped".into())
        })
        .await;
        assert_eq!(error.unwrap_err(), "stopped");
        assert_eq!(std::fs::read(&target).unwrap(), b"old");
        assert_eq!(directory.path().read_dir().unwrap().count(), 1);
        save(response("", "complete").await, &target, |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"complete");
    }
}
