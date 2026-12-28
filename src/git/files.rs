//! Files wsx opens itself, in directories the user or git writes to. A FIFO
//! nothing writes to blocks a plain open for ever, and no time limit applies to
//! wsx's own reads as it does to a child's.

use std::fs::{File, OpenOptions};
use std::io::{Error, ErrorKind, Read, Result};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use rustix::fs::OFlags;

/// `path` opened for reading, whatever it is, without waiting: a FIFO opens at
/// once although nothing writes to it. A read of a regular file is the same as
/// after a plain open.
pub(crate) fn open_without_waiting(path: &Path) -> Result<File> {
    let flags = OFlags::NONBLOCK | OFlags::NOCTTY;
    OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits().cast_signed())
        .open(path)
}

/// The bytes of the regular file `path`, at most `limit` of them: more is an
/// error, and so is anything that is not a regular file, a FIFO or a device
/// say, whose bytes are never read. What the file is comes from the open
/// file, so nothing can be put in its place between the question and the read.
pub(super) fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = open_without_waiting(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::other("not a regular file, so wsx does not read it"));
    }
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).is_ok_and(|read| read > limit) {
        let problem = format!("it holds more than {limit} bytes");
        return Err(Error::new(ErrorKind::InvalidData, problem));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::super::testing::{self, Scratch, write};
    use super::*;

    /// How long a read may take before it counts as blocked.
    const BLOCKED_AFTER: Duration = Duration::from_secs(5);

    /// ER-07: a FIFO is refused at once, by itself and behind a symlink, and so
    /// are a directory and a device, while a regular file is read up to
    /// the limit. A FIFO that would block an open is no obstacle to
    /// `open_without_waiting` either.
    #[test]
    fn only_a_regular_file_within_the_limit_is_read() {
        let scratch = Scratch::new("read-regular").expect("create scratch");
        let path = |name: &str| scratch.root.join(name);
        write(&path("file"), b"12345").expect("write a file");
        let made = testing::command("mkfifo", &scratch.root, &scratch.env)
            .arg("fifo")
            .status()
            .expect("spawn mkfifo");
        assert!(made.success(), "{made}");
        std::os::unix::fs::symlink("fifo", path("link")).expect("link to the fifo");
        let read = |path: PathBuf, limit: u64| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send(read_regular(&path, limit));
                let _ = sender.send(open_without_waiting(&path).map(|_| Vec::new()));
            });
            let next = || {
                receiver
                    .recv_timeout(BLOCKED_AFTER)
                    .expect("the open blocked")
            };
            let answer = next();
            next().expect("the path opens");
            answer
        };
        assert_eq!(read(path("file"), 5).expect("within the limit"), b"12345");
        assert_eq!(read(path("file"), u64::MAX).expect("no limit"), b"12345");
        let long = read(path("file"), 4).expect_err("over the limit");
        assert_eq!(long.kind(), ErrorKind::InvalidData, "{long}");
        for special in [path("fifo"), path("link"), path("."), "/dev/zero".into()] {
            let refused = read(special.clone(), 5).expect_err("not a regular file");
            let text = refused.to_string();
            assert!(text.contains("not a regular file"), "{special:?}: {text}");
        }
        let absent = read_regular(&path("absent"), 5).expect_err("no such file");
        assert_eq!(absent.kind(), ErrorKind::NotFound);
    }
}
