// SPDX-License-Identifier: MPL-2.0
//! One trusted local fixture, one pair of pipes. Never dispatch real tools.
use std::{io, path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::{Child, Command},
    time::timeout,
};

const DEADLINE: Duration = Duration::from_secs(5);

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::ProcessGroup;
#[cfg(windows)]
pub use windows::{Cancellation, Usage};

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid mock agent response")
}

/// The executable path must come from the trusted build, never a chat message.
pub struct MockAgent {
    child: Option<Child>,
    #[cfg(windows)]
    group: ProcessGroup,
}

impl MockAgent {
    pub async fn start(executable: &Path) -> io::Result<Self> {
        if !executable.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected absolute fixture path",
            ));
        }
        let mut child = Command::new(executable)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        #[cfg(windows)]
        let group = ProcessGroup::attach(&child)?;
        let handshake = async {
            let mut header = [0; 5];
            child
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut header)
                .await?;
            if &header != b"ZORO1" {
                return Err(invalid());
            }
            Ok(())
        };
        let result = timeout(DEADLINE, handshake).await;
        checked(&mut child, result).await?;
        Ok(Self {
            child: Some(child),
            #[cfg(windows)]
            group,
        })
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(Child::id)
    }

    /// None requires both the completion frame and a successful process exit.
    pub async fn next(&mut self) -> io::Result<Option<String>> {
        self.exchange(b'N').await
    }

    /// Report cancellation only after acknowledgement and verified exit.
    pub async fn cancel(mut self) -> io::Result<()> {
        #[cfg(windows)]
        {
            let report = self.stop_group(DEADLINE).await?;
            if report.grace_expired || report.acknowledgement.is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "cooperative cancellation did not finish in time",
                ));
            }
            Ok(())
        }
        #[cfg(not(windows))]
        self.exchange(b'C').await.map(|_| ())
    }

    async fn exchange(&mut self, command: u8) -> io::Result<Option<String>> {
        // A dropped exchange must never leave a partially read pipe reusable.
        let mut child = self
            .child
            .take()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "agent closed"))?;
        // Keep cleanup tied to the in-flight child, even if the caller drops this future.
        #[cfg(windows)]
        let guard = self.group.guard.take().ok_or_else(invalid)?;
        let step = async {
            child.stdin.as_mut().unwrap().write_u8(command).await?;
            let frame = read_frame(child.stdout.as_mut().unwrap(), command).await?;
            if frame.is_none() {
                child.stdin.take();
                if child.stdout.as_mut().unwrap().read(&mut [0]).await? != 0 {
                    return Err(invalid());
                }
                if !child.wait().await?.success() {
                    return Err(io::Error::other("mock agent failed"));
                }
            }
            Ok(frame)
        };
        let result = timeout(DEADLINE, step).await;
        let frame = checked(&mut child, result).await?;
        if frame.is_some() {
            #[cfg(windows)]
            {
                self.group.guard = Some(guard);
            }
            self.child = Some(child);
        }
        Ok(frame)
    }
}

async fn read_frame(
    reader: &mut (impl AsyncRead + Unpin),
    command: u8,
) -> io::Result<Option<String>> {
    match (command, reader.read_u8().await?) {
        (b'N', b'T') => {
            let len = reader.read_u8().await?;
            if len == 0 {
                return Err(invalid());
            }
            let mut payload = vec![0; usize::from(len)];
            reader.read_exact(&mut payload).await?;
            Ok(Some(String::from_utf8(payload).map_err(|_| invalid())?))
        }
        (b'N', b'D') | (b'C', b'X') => Ok(None),
        _ => Err(invalid()),
    }
}

async fn checked<T>(
    child: &mut Child,
    result: Result<io::Result<T>, tokio::time::error::Elapsed>,
) -> io::Result<T> {
    let error = match result {
        Ok(Ok(value)) => return Ok(value),
        Ok(Err(error)) => error,
        Err(_) => io::Error::new(io::ErrorKind::TimedOut, "mock agent deadline expired"),
    };
    if child.try_wait()?.is_none() {
        child.kill().await?;
    }
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_wrong_terminal_frames_and_malformed_payloads() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                for mut bytes in [b"X".as_slice(), b"T\0", b"T\x01\xff", b"T\x02x", b"?"] {
                    assert!(read_frame(&mut bytes, b'N').await.is_err());
                }
                assert!(read_frame(&mut b"D".as_slice(), b'C').await.is_err());
            });
    }
}
