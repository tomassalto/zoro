# Provider integration research · 16 December 2026

These are documented integration paths. No account entitlement, charge, local executable or end-to-end integration has been verified.

| Route | Evidence | Validate before enabling |
| --- | --- | --- |
| Codex App Server | [Official protocol](https://developers.openai.com/codex/app-server/) covers ChatGPT login, threads, streaming, approvals, interruption and usage events. | Check account, quota, approval behavior and session recovery. This route provides Codex. General ChatGPT access is a separate question. |
| Devin CLI | [Windows CLI](https://docs.devin.ai/cli) and [Zed integration](https://docs.devin.ai/cli/acp/zed) document browser login and a local ACP subprocess using JSON-RPC over stdio. | Verify Pro quota attribution, available permission modes and cancellation. Local CLI support does not establish cloud API entitlement. |
| Other ACP agents | [ACP turn lifecycle](https://agentclientprotocol.com/protocol/prompt-turn) specifies updates, optional permission requests and cancellation. | Negotiate capabilities per implementation. Do not promise universal interception. |
| DeepSeek or local models | [DeepSeek pricing](https://api-docs.deepseek.com/quick_start/pricing/) is usage-based. | Optional later route. Assess cost, data disclosure and hardware first. |

Check [ChatGPT billing](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform), [plan credits](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-plus-and-pro-plans) and [Devin pricing](https://devin.ai/pricing) before live trials. Stop before inference if automatic extra spending cannot be ruled out under the user's budget. Never silently fall back to an API key.

## OpenBot as a reference

The [OpenBot repository](https://github.com/openbot-hub/openbot) already describes independent sessions, queues, context monitoring, agent messages and Devin CLI through ACP. Its [provider notes](https://github.com/openbot-hub/openbot/blob/main/docs/architecture/providers.md) discuss acknowledgement loops and instruction retention. [Troubleshooting](https://github.com/openbot-hub/openbot/blob/main/docs/TROUBLESHOOTING.md) describes pauses during compaction.

Test explicit turn limits, visible compaction state and pinned decisions after session changes. Build an independent implementation. [OpenBot's site](https://openbot.run/) describes a noncommercial license. Public availability does not grant permission to relicense its code.

The proposed contribution is an inspectable handoff and reproducible offline comparison of context policies. Comparative performance remains unknown.
