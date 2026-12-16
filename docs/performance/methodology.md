# Benchmark protocol · draft

The desktop scenarios below are proposed test parameters. The [offline context comparison](../architecture/context.md#reproduce-the-comparison) is a separate CPU microbenchmark. Use release builds and synthetic data. Disable live providers for baseline runs.

## Reproduction

Record commit, binary hash, lockfile, compiler, flags, OS build, CPU, RAM, GPU driver, display scale and refresh rate, power mode and capture tool version. Save a fixture manifest with seed, message count, byte sizes, emission rate and content hash. Start each sample from a clean copy of the same database.

Use seed 42. Start with 1, 4 and 16 scripted agents, each emitting 64 UTF-8 bytes every 50 ms for 60 seconds. Include a separate mixed Markdown fixture with code, tables and multiline text. Replay the same schedule across variants. Keep the driver outside measured process groups.

| Scenario | Procedure and output |
| --- | --- |
| Startup | Measure launch to first painted frame and first acknowledged input separately. Record five first launches after reboot and 30 warm launches. Preserve all cold samples. |
| Idle | Settle for 60 seconds. Sample private bytes, working set and CPU once per second for five minutes. Report CPU as a fraction of total machine capacity. |
| Streaming | Record the same metrics during each agent load, peak memory, queue depth and memory after a minute of recovery. Repeat five times. |
| Responsiveness | Capture presented frame intervals during scrolling and input-to-visible-update latency. Report median, p95, p99 and missed refresh intervals. Exclude intentional idle frames. |
| History | Open 1,000, 10,000 and 100,000 messages. Measure first visible page, jump to oldest, search and return to latest. Track rendered rows and scroll position during updates. |
| Cancellation | Run 100 trials with a cooperative fixture and 100 with an unresponsive child and descendant. Time request to acknowledgment and verified exit separately. Count timeouts and survivors. |
| Endurance | Repeat scripted turns for an hour. Track memory trend, handles, queue depth and surviving children after shutdown. |

## Windows process benchmark

From the workspace root after the locked dependency fetch, use PowerShell with the default Cargo target directory.

```powershell
cargo build --release --frozen -p zoro-runtime --bins
cargo test --release --frozen -p zoro-runtime --test ipc
& .\target\release\process-bench.exe > target/process-samples.csv
```

The deterministic driver alternates scenario order across 100 pairs. Keep every row including the first launch. Each new child completes the version handshake and one proposal fragment. Readiness includes creation and job assignment. First fragment time starts after readiness. The stalled scenario then starts a leaf and confirms two active members. Memory samples record the direct child and driver separately before cancellation. They exclude leaf memory. Tree CPU is cumulative kernel plus user time from Windows job accounting. Short jobs can round to zero. Prefer aggregate CPU time across trials. For separate driver CPU use the immediate process handle's TotalProcessorTime after exit.

Both scenarios allow 50 ms for cooperative exit. Time acknowledgement and verified zero-member exit from the same cancellation request. A blank acknowledgement is expected for the stalled pair. Forced exit includes the grace period. A successful row requires the expected member count, expected acknowledgement and deadline outcome, and verified cleanup. Retain stderr and check the exit code and 100 rows per scenario before reporting success. For 100 successes use the average of sorted observations 50 and 51 as the median and observation 95 as p95. These are short offline fixture measurements, not desktop startup, provider latency or steady-state CPU percentages.

## Attribution and reporting

Separate the desktop process tree from each external mock or provider tree using process identity and creation time. Evaluate one Windows Job Object per owned group. Track escaped or shared processes as unattributed. Count internal mocks as application work. Do not sum shared working sets as unique memory. Remote CPU and RAM are unknown.

Store raw samples and a run manifest alongside each report. Include failures and sample sizes. Report medians and ranges for small samples. Compare only matched configurations. Keep targets, actual results and provider-reported usage in separate columns.
