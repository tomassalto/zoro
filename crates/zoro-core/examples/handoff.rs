// SPDX-License-Identifier: MPL-2.0
use zoro_core::offline::Demo;

fn main() {
    println!("Offline simulation | UTF-8 bytes | no model calls");
    for lines in [0, 100, 1_000, 10_000] {
        let mut demo = Demo::start(lines).unwrap();
        while demo.advance().unwrap().is_some() {}
        let local = demo.timeline().len();
        let review = demo.handoff(256).unwrap();
        println!(
            "log lines={lines:5}  local={local:6}  sent to mock={}",
            review.input.len()
        );
        if lines == 0 {
            println!("{}\nScripted reply: {}", review.input, review.reply);
        }
    }
}
