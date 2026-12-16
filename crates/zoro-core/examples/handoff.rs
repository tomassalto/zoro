// SPDX-License-Identifier: MPL-2.0
use zoro_core::offline::{ContextLimits, Demo};

fn main() {
    println!("Offline simulation | UTF-8 bytes | no model calls");
    let limits = ContextLimits {
        planner: 96,
        reviewer: 256,
    };
    println!(
        "planner={}/{} reviewer limit={}",
        Demo::planner_input().len(),
        limits.planner,
        limits.reviewer
    );
    for lines in [0, 100, 1_000, 10_000] {
        let mut demo = Demo::start_with_limits(lines, limits).unwrap();
        while demo.advance().unwrap().is_some() {}
        let local = demo.timeline().len();
        let preview = demo.review_input(limits.reviewer).unwrap();
        let review = demo.handoff(limits.reviewer).unwrap();
        assert_eq!(preview, review.input);
        println!(
            "log lines={lines:5}  local={local:6}  sent to mock={}",
            review.input.len()
        );
        if lines == 0 {
            println!("{}\nScripted reply: {}", review.input, review.reply);
        }
    }
}
