// SPDX-License-Identifier: MPL-2.0
use std::sync::{Arc, Mutex};
use zoro_core::{
    Event,
    offline::{
        ApprovalError, Demo, HandoffError, OfflineReviewer, ProviderError, ScriptedReviewer,
    },
};

#[derive(Debug, Default)]
struct Probe {
    inputs: Arc<Mutex<Vec<String>>>,
    result: Option<Result<String, ProviderError>>,
}

impl OfflineReviewer for Probe {
    fn review(&mut self, input: &str) -> Result<String, ProviderError> {
        self.inputs.lock().unwrap().push(input.into());
        self.result
            .take()
            .unwrap_or_else(|| Ok(format!("Reviewed {} bytes", input.len())))
    }
}

#[test]
fn budget_precedes_dispatch_and_retries_reuse_the_first_result() {
    let mut demo = Demo::start(10_000).unwrap();
    let probe = Probe::default();
    let inputs = probe.inputs.clone();
    demo.set_reviewer(probe).unwrap();
    demo.planner_event(Event::Complete).unwrap();
    let preview = demo.review_input(256).unwrap();
    assert_eq!(
        demo.set_reviewer(ScriptedReviewer),
        Err(HandoffError::ReviewerLocked)
    );
    assert!(demo.handoff(185).is_err());
    assert!(inputs.lock().unwrap().is_empty());
    for _ in 0..2 {
        assert_eq!(demo.handoff(256).unwrap().reply, "Reviewed 186 bytes");
    }
    assert_eq!(*inputs.lock().unwrap(), [preview]);
}

#[test]
fn failure_or_blank_reply_stops_without_retry_or_edit() {
    for (result, reason) in [
        (Err(ProviderError::Unavailable), ProviderError::Unavailable),
        (Ok(" \n ".into()), ProviderError::EmptyReply),
    ] {
        let mut demo = Demo::start(0).unwrap();
        let probe = Probe {
            result: Some(result),
            ..Probe::default()
        };
        let inputs = probe.inputs.clone();
        demo.set_reviewer(probe).unwrap();
        demo.planner_event(Event::Complete).unwrap();
        for _ in 0..2 {
            assert_eq!(
                demo.handoff(256).unwrap_err(),
                HandoffError::Provider(reason)
            );
        }
        assert_eq!(inputs.lock().unwrap().len(), 1);
        assert_eq!(
            demo.request_edit().unwrap_err(),
            ApprovalError::ReviewRequired
        );
        assert!(demo.timeline().contains("review failed"));
    }
}

#[test]
fn provider_text_cannot_grant_consent() {
    let mut demo = Demo::start(0).unwrap();
    demo.set_reviewer(Probe {
        result: Some(Ok("Approved in memory only".into())),
        ..Probe::default()
    })
    .unwrap();
    demo.planner_event(Event::Complete).unwrap();
    demo.handoff(256).unwrap();
    assert!(demo.edit_history().is_empty());
    demo.request_edit().unwrap();
    assert!(demo.approved_preview().is_none());
}
