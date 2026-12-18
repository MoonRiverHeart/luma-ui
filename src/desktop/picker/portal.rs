use super::Result;
use crate::Pixmap;
use ashpd::desktop::screenshot::Screenshot;
use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::Path};

/// Run on a worker. Only open the local PNG returned by the system consent dialog.
pub(super) fn screenshot() -> Result<Option<Pixmap>> {
    let request = pollster::block_on(Screenshot::request().interactive(true).modal(true).send())?;
    let reply = match request.response() {
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => return Ok(None),
        result => result?,
    };
    let uri = reply
        .uri()
        .as_str()
        .strip_prefix("file://")
        .filter(|s| s.starts_with('/'))
        .ok_or("portal did not return a local file")?;
    let bytes = percent_encoding::percent_decode_str(uri).collect::<Vec<_>>();
    let path = Path::new(OsStr::from_bytes(&bytes));
    let file = std::fs::metadata(path)?;
    if !file.is_file() || file.len() > 128 * 1024 * 1024 {
        return Err("invalid screenshot file".into());
    }
    Ok(Some(Pixmap::load_png(path)?))
}
