use std::{
    fs,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::AtomicBool,
    time::Duration,
};

use reqwest::blocking::{Client, Response};
use sha2::{Digest, Sha256};

use super::{InstallError, InstallPhase, InstallProgress, check_cancelled};

const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

pub(super) fn download_archive<F>(
    url: &str,
    destination: &Path,
    timeout_seconds: u64,
    cancelled: &AtomicBool,
    report: &mut F,
) -> Result<(), InstallError>
where
    F: FnMut(InstallProgress),
{
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(timeout_seconds.min(20)))
        .timeout(Duration::from_secs(timeout_seconds))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.url().scheme() == "https" {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()?;

    let mut offset = fs::metadata(destination)
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    if offset > MAX_ARCHIVE_BYTES {
        return Err(InstallError::DownloadTooLarge);
    }

    let mut request = client.get(url);
    if offset > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
    }
    let response = request.send()?;
    let status = response.status();
    if !status.is_success() {
        return Err(InstallError::HttpStatus {
            status: status.as_u16(),
        });
    }

    if status == reqwest::StatusCode::PARTIAL_CONTENT {
        validate_content_range(response.headers(), offset)?;
    } else {
        offset = 0;
    }
    stream_response(response, destination, offset, cancelled, report)
}

fn validate_content_range(
    headers: &reqwest::header::HeaderMap,
    expected_start: u64,
) -> Result<(), InstallError> {
    let Some(value) = headers.get(reqwest::header::CONTENT_RANGE) else {
        return Err(InstallError::IncompleteDownload {
            received: expected_start,
            expected: expected_start,
        });
    };
    let value = value.to_str().unwrap_or_default();
    let Some((range, _)) = value.split_once('/') else {
        return Err(InstallError::IncompleteDownload {
            received: expected_start,
            expected: expected_start,
        });
    };
    let Some((start, _)) = range.trim_start_matches("bytes ").split_once('-') else {
        return Err(InstallError::IncompleteDownload {
            received: expected_start,
            expected: expected_start,
        });
    };
    if start.trim().parse::<u64>().unwrap_or(u64::MAX) != expected_start {
        return Err(InstallError::IncompleteDownload {
            received: expected_start,
            expected: expected_start,
        });
    }
    Ok(())
}

fn stream_response<F>(
    mut response: Response,
    destination: &Path,
    start_offset: u64,
    cancelled: &AtomicBool,
    report: &mut F,
) -> Result<(), InstallError>
where
    F: FnMut(InstallProgress),
{
    let total_bytes = response_total_bytes(&response, start_offset);
    if total_bytes.is_some_and(|total| total > MAX_ARCHIVE_BYTES) {
        return Err(InstallError::DownloadTooLarge);
    }

    let mut output = if start_offset > 0 {
        OpenOptions::new().append(true).open(destination)?
    } else {
        File::create(destination)?
    };
    let mut downloaded_bytes = start_offset;
    let mut buffer = [0_u8; 64 * 1024];

    loop {
        check_cancelled(cancelled)?;
        let read = response.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        output.write_all(&buffer[..read])?;
        downloaded_bytes = downloaded_bytes.saturating_add(read as u64);
        if downloaded_bytes > MAX_ARCHIVE_BYTES {
            return Err(InstallError::DownloadTooLarge);
        }
        report(InstallProgress {
            phase: InstallPhase::Downloading,
            downloaded_bytes,
            total_bytes,
            message: "Téléchargement en cours…".to_owned(),
        });
    }
    output.sync_all()?;

    if let Some(expected) = total_bytes
        && downloaded_bytes != expected
    {
        return Err(InstallError::IncompleteDownload {
            received: downloaded_bytes,
            expected,
        });
    }
    Ok(())
}

fn response_total_bytes(response: &Response, start_offset: u64) -> Option<u64> {
    if let Some(value) = response.headers().get(reqwest::header::CONTENT_RANGE) {
        let value = value.to_str().ok()?;
        let total = value.split('/').nth(1)?;
        if total == "*" {
            return None;
        }
        return total.parse().ok();
    }
    response
        .content_length()
        .map(|length| start_offset.saturating_add(length))
}

pub(super) fn verify_sha256(path: &Path, expected: &str) -> Result<(), InstallError> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected.trim()) {
        return Err(InstallError::ChecksumMismatch {
            expected: expected.trim().to_owned(),
            actual,
        });
    }
    Ok(())
}
