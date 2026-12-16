// SPDX-License-Identifier: MPL-2.0
use super::{Child, DEADLINE, MockAgent, invalid, read_frame};
use std::{
    io,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};
use win32job::{ExtendedLimitInfo, Job, utils::get_process_memory_info};

/// The outer job remains queryable after closing the inner kill-on-close job.
pub struct ProcessGroup {
    accounting: Job,
    pub(super) guard: Option<Job>,
}

#[derive(Debug)]
pub struct Usage {
    pub active: u32,
    pub cpu: Duration,
    pub private_bytes: usize,
    pub working_set: usize,
}

#[derive(Debug)]
pub struct Cancellation {
    pub acknowledgement: Option<Duration>,
    pub grace_expired: bool,
    pub verified_exit: Duration,
    pub cpu: Duration,
}

fn handle(child: &Child) -> io::Result<isize> {
    child.raw_handle().map(|h| h as isize).ok_or_else(invalid)
}

impl ProcessGroup {
    pub(super) fn attach(child: &Child) -> io::Result<Self> {
        let process = handle(child)?;
        let accounting = Job::create().map_err(io::Error::other)?;
        let guard = Job::create_with_limit_info(ExtendedLimitInfo::new().limit_kill_on_job_close())
            .map_err(io::Error::other)?;
        accounting
            .assign_process(process)
            .map_err(io::Error::other)?;
        guard.assign_process(process).map_err(io::Error::other)?;
        Ok(Self {
            accounting,
            guard: Some(guard),
        })
    }

    fn counters(&self) -> io::Result<(u32, Duration)> {
        let info = self
            .accounting
            .query_basic_and_io_accounting_info()
            .map_err(io::Error::other)?;
        Ok((
            info.active_processes,
            info.total_user_time + info.total_kernel_time,
        ))
    }
}

impl MockAgent {
    /// Remains available after an interrupted exchange invalidates the pipe.
    pub fn active_processes(&self) -> io::Result<u32> {
        self.group.counters().map(|(active, _)| active)
    }

    /// Memory is for the direct child. CPU and active count cover the job tree.
    pub fn usage(&self) -> io::Result<Usage> {
        let child = self.child.as_ref().ok_or_else(invalid)?;
        let mem = get_process_memory_info(handle(child)?)?;
        let (active, cpu) = self.group.counters()?;
        Ok(Usage {
            active,
            cpu,
            private_bytes: mem.private_usage,
            working_set: mem.working_set_size,
        })
    }

    /// Synthetic fault injection only. Ask the trusted mock to wait on its own leaf.
    pub async fn stall_with_leaf(&mut self) -> io::Result<()> {
        let mut child = self.child.take().ok_or_else(invalid)?;
        let guard = self.group.guard.take().ok_or_else(invalid)?;
        timeout(DEADLINE, async {
            child.stdin.as_mut().unwrap().write_u8(b'S').await?;
            if child.stdout.as_mut().unwrap().read_u8().await? != b'S'
                || self.group.counters()?.0 != 2
            {
                return Err(invalid());
            }
            Ok(())
        })
        .await??;
        self.group.guard = Some(guard);
        self.child = Some(child);
        Ok(())
    }

    /// Expiry closes only this agent's inner job. A forced exit is not an acknowledgement.
    pub async fn stop_group(&mut self, grace: Duration) -> io::Result<Cancellation> {
        let mut child = self.child.take().ok_or_else(invalid)?;
        // The future must own both resources before the first suspension point.
        let guard = self.group.guard.take().ok_or_else(invalid)?;
        let start = Instant::now();
        let mut acknowledgement = None;
        let response = timeout(grace, async {
            child.stdin.as_mut().unwrap().write_u8(b'C').await?;
            read_frame(child.stdout.as_mut().unwrap(), b'C').await?;
            acknowledgement = Some(start.elapsed());
            child.stdin.take();
            if child.stdout.as_mut().unwrap().read(&mut [0]).await? != 0
                || !child.wait().await?.success()
            {
                return Err(invalid());
            }
            Ok(())
        })
        .await;
        drop(guard);
        let cpu = timeout(DEADLINE, async {
            child.wait().await?;
            loop {
                let (active, cpu) = self.group.counters()?;
                if active == 0 {
                    return Ok::<_, io::Error>(cpu);
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await??;
        let grace_expired = match response {
            Ok(result) => {
                result?;
                false
            }
            Err(_) => true,
        };
        Ok(Cancellation {
            acknowledgement,
            grace_expired,
            verified_exit: start.elapsed(),
            cpu,
        })
    }
}
