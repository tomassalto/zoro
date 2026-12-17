// SPDX-License-Identifier: MPL-2.0
use std::{io, path::Path};
use zoro_runtime::ipc::MockAgent;

#[cfg(windows)]
#[test]
fn interrupted_operations_close_the_tree_while_owner_is_retained() -> io::Result<()> {
    use std::time::Duration;
    use tokio::time::{sleep, timeout};
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let program = Path::new(env!("CARGO_BIN_EXE_zoro-mock"));
            let mut sibling = MockAgent::start(program).await?;
            for stop in [true, false] {
                let mut agent = MockAgent::start(program).await?;
                agent.stall_with_leaf().await?;
                assert_eq!(agent.active_processes()?, 2);
                let interrupt = Duration::from_millis(20);
                if stop {
                    assert!(
                        timeout(interrupt, agent.stop_group(Duration::from_secs(5)))
                            .await
                            .is_err()
                    );
                } else {
                    assert!(timeout(interrupt, agent.next()).await.is_err());
                }
                assert!(agent.pid().is_none());
                timeout(Duration::from_secs(3), async {
                    while agent.active_processes()? != 0 {
                        sleep(Duration::from_millis(10)).await;
                    }
                    Ok::<_, io::Error>(())
                })
                .await??;
                assert_eq!(
                    agent.next().await.unwrap_err().kind(),
                    io::ErrorKind::NotConnected
                );
                assert_eq!(sibling.active_processes()?, 1);
                assert!(sibling.next().await?.is_some());
            }
            sibling.cancel().await
        })
}

#[cfg(windows)]
#[test]
fn forced_cleanup_includes_the_leaf_and_preserves_a_sibling() -> io::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let program = Path::new(env!("CARGO_BIN_EXE_zoro-mock"));
            let mut stalled = MockAgent::start(program).await?;
            let mut sibling = MockAgent::start(program).await?;
            stalled.stall_with_leaf().await?;
            assert_eq!(stalled.usage()?.active, 2);
            let stop = stalled
                .stop_group(std::time::Duration::from_millis(50))
                .await?;
            assert!(stop.acknowledgement.is_none());
            assert!(stop.grace_expired);
            assert_eq!(sibling.usage()?.active, 1);
            assert!(sibling.next().await?.is_some());
            sibling.cancel().await
        })
}

#[test]
fn cancelling_one_process_preserves_the_other_stream() -> io::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let program = Path::new(env!("CARGO_BIN_EXE_zoro-mock"));
            let mut first = MockAgent::start(program).await?;
            let mut second = MockAgent::start(program).await?;
            let a = first.pid().unwrap();
            let b = second.pid().unwrap();
            assert_ne!(a, b);
            println!("Simulated planners ready: {a} and {b}");
            assert_eq!(first.next().await?.as_deref(), Some("Proposal: "));
            let mut text = second.next().await?.unwrap();
            first.cancel().await?;
            println!("Planner {a} acknowledged cancellation and exited");
            assert_eq!(second.pid(), Some(b));
            while let Some(part) = second.next().await? {
                text.push_str(&part);
            }
            assert_eq!(
                text,
                "Proposal: check for an existing record before inserting.\n"
            );
            assert_eq!(second.pid(), None);
            assert_eq!(
                second.next().await.unwrap_err().kind(),
                io::ErrorKind::NotConnected
            );
            println!("Planner {b} completed and exited");
            Ok(())
        })
}
