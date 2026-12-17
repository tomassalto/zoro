// SPDX-License-Identifier: MPL-2.0
//! Windows-only offline process benchmark. Build both binaries together.
#![forbid(unsafe_code)]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows Job Objects are required.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::{
        io,
        time::{Duration, Instant},
    };
    use win32job::utils::{get_current_process, get_process_memory_info};
    use zoro_runtime::ipc::MockAgent;

    let exe = std::env::current_exe()?.with_file_name("zoro-mock.exe");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    println!(
        "trial,scenario,pid,ready_us,first_chunk_us,active_before,agent_private_bytes,agent_working_set_bytes,coordinator_private_bytes,grace_ms,ack_us,verified_exit_us,tree_cpu_us,result"
    );
    let mut failures = 0;
    for trial in 1..=100 {
        for stalled in [trial % 2 == 0, trial % 2 != 0] {
            let scenario = if stalled {
                "stalled_pair"
            } else {
                "cooperative"
            };
            let result: io::Result<()> = runtime.block_on(async {
                let start = Instant::now();
                let mut agent = MockAgent::start(&exe).await?;
                let ready = start.elapsed().as_micros();
                let pid = agent.pid().unwrap();
                let sent = Instant::now();
                let chunk = agent.next().await?;
                let first = sent.elapsed().as_micros();
                if chunk.as_deref() != Some("Proposal: ") {
                    return Err(io::Error::other("unexpected fragment"));
                }
                if stalled {
                    agent.stall_with_leaf().await?;
                }
                let usage = agent.usage()?;
                let coordinator = get_process_memory_info(get_current_process())?;
                let grace = Duration::from_millis(50);
                let stop = agent.stop_group(grace).await?;
                let ack = stop
                    .acknowledgement
                    .map(|t| t.as_micros().to_string())
                    .unwrap_or_default();
                let ok = stop.grace_expired == stalled
                    && usage.active == if stalled { 2 } else { 1 }
                    && stop.acknowledgement.is_some() != stalled;
                let status = if ok { "ok" } else { "unexpected" };
                println!(
                    "{trial},{scenario},{pid},{ready},{first},{},{},{},{},{},{ack},{},{},{status}",
                    usage.active,
                    usage.private_bytes,
                    usage.working_set,
                    coordinator.private_usage,
                    grace.as_millis(),
                    stop.verified_exit.as_micros(),
                    stop.cpu.as_micros()
                );
                if !ok {
                    failures += 1;
                }
                Ok(())
            });
            if let Err(error) = result {
                println!("{trial},{scenario},,,,,,,,,,,,error");
                eprintln!("Trial {trial} ({scenario}): {error}");
                failures += 1;
                if error.raw_os_error() == Some(4551) {
                    return Err(error);
                }
            }
        }
    }
    if failures > 0 {
        return Err(io::Error::other(format!("{failures} failed trials")));
    }
    Ok(())
}
