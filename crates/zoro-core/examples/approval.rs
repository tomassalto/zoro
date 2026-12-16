// SPDX-License-Identifier: MPL-2.0
use zoro_core::offline::{Decision, Demo};

fn main() {
    for decision in [Decision::Deny, Decision::Cancel, Decision::Approve] {
        let mut demo = Demo::start(1).expect("start fixture");
        while demo.advance().expect("advance fixture").is_some() {}
        demo.handoff(256).expect("review fixture");
        let request = demo.request_edit().expect("request preview");
        demo.decide(&request, decision)
            .expect("record scripted decision");
        println!(
            "\n[Offline simulation — all participants scripted]\n{}",
            demo.timeline()
        );
    }
}
