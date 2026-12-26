use crate::{
    digest::Digest,
    error::{Error, IoContext, Result},
};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use ureq::Agent;

/// Larger than any current package (about 250 MB) with room to grow. Stops a
/// misbehaving server from filling the disk.
pub const MAX_PACKAGE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_FEED_BYTES: u64 = 1024 * 1024;

fn agent(total: Duration) -> Agent {
    Agent::config_builder()
        .https_only(true)
        // Redirects are off so the host check in `feed` cannot be sidestepped.
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(Some(total))
        .user_agent(concat!("gravity-launcher/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn host(url: &str) -> String {
    url.split('/').nth(2).unwrap_or(url).to_owned()
}

fn get(url: &str, total: Duration) -> Result<ureq::http::Response<ureq::Body>> {
    let fail = |reason: String| Error::Network { host: host(url), reason };
    let response = agent(total).get(url).call().map_err(|e| fail(e.to_string()))?;
    // With redirects off a 3xx is returned as a normal response.
    if response.status().as_u16() != 200 {
        return Err(fail(format!("unexpected response {}", response.status())));
    }
    Ok(response)
}

pub fn get_text(url: &str) -> Result<String> {
    get(url, Duration::from_secs(30))?
        .body_mut()
        .with_config()
        .limit(MAX_FEED_BYTES)
        .read_to_string()
        .map_err(|e| Error::Network { host: host(url), reason: e.to_string() })
}

/// Streams `url` into `dest`, checking the digest on the way. `dest` only
/// exists afterwards if the content was right.
pub fn download(
    url: &str,
    dest: &Path,
    expected: &Digest,
    progress: &dyn Fn(u64, Option<u64>),
    cancel: &AtomicBool,
) -> Result<()> {
    let mut part = dest.as_os_str().to_owned();
    part.push(".part");
    let part = std::path::PathBuf::from(part);
    // The lock stops the window and the CLI from writing the same file. It is
    // taken before truncating, so the loser cannot damage the winner's data.
    let mut file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&part)
        .ctx(|| format!("could not write {}", part.display()))?;
    file.try_lock().map_err(|_| Error::Busy)?;
    file.set_len(0).ctx(|| format!("could not write {}", part.display()))?;

    let result = (|| {
        let response = get(url, Duration::from_secs(60 * 60))?;
        let total = response.body().content_length();
        let mut reader = response.into_body().into_reader();
        let mut hasher = expected.hasher();
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = reader.read(&mut buf).map_err(|e| Error::Network { host: host(url), reason: e.to_string() })?;
            if n == 0 {
                break;
            }
            done += n as u64;
            if done > MAX_PACKAGE_BYTES {
                return Err(Error::Archive("the package is larger than expected".into()));
            }
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n]).ctx(|| "could not save the download".into())?;
            progress(done, total);
        }
        if hasher.finish() != *expected {
            return Err(Error::Checksum);
        }
        fs::rename(&part, dest).ctx(|| format!("could not write {}", dest.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    // Closing is not enough while a child process is being started; BUG-001.
    let _ = file.unlock();
    result
}
