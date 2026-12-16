// SPDX-License-Identifier: MPL-2.0
//! One synthetic planner per process. Stdout is reserved for protocol frames.
#![forbid(unsafe_code)]
use std::io::{self, Read, Write};
use zoro_core::{
    Event,
    offline::{Chunk, Demo},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    serve(io::stdin().lock(), io::stdout().lock())
}

fn serve(mut input: impl Read, mut output: impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut demo = Demo::start(0)?;
    output.write_all(b"ZORO1")?;
    output.flush()?;
    let mut command = [0];
    while input.read(&mut command)? != 0 {
        match command[0] {
            b'N' => match demo.advance()? {
                Some(Chunk::Proposal(text)) => {
                    output.write_all(&[b'T', u8::try_from(text.len())?])?;
                    output.write_all(text.as_bytes())?;
                }
                Some(Chunk::LocalLog(_)) => return Err("local log cannot cross IPC".into()),
                None => {
                    output.write_all(b"D")?;
                    break;
                }
            },
            b'C' => {
                demo.planner_event(Event::Cancel)?;
                demo.planner_event(Event::ConfirmCancelled)?;
                output.write_all(b"X")?;
                break;
            }
            _ => return Err("unknown command".into()),
        }
        output.flush()?;
    }
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_emits_exactly_three_chunks_and_one_terminal_frame() {
        let mut bytes = Vec::new();
        serve(&b"NNNNC"[..], &mut bytes).unwrap();
        let mut expected = b"ZORO1".to_vec();
        for text in [
            "Proposal: ",
            "check for an existing record ",
            "before inserting.\n",
        ] {
            expected.extend([b'T', u8::try_from(text.len()).unwrap()]);
            expected.extend(text.as_bytes());
        }
        expected.push(b'D');
        assert_eq!(bytes, expected);
    }

    #[test]
    fn cancellation_stops_further_output() {
        let mut bytes = Vec::new();
        serve(&b"NCN"[..], &mut bytes).unwrap();
        assert_eq!(bytes, b"ZORO1T\x0aProposal: X");
    }

    #[test]
    fn unknown_commands_never_report_success() {
        let mut bytes = Vec::new();
        assert!(serve(&b"?N"[..], &mut bytes).is_err());
        assert_eq!(bytes, b"ZORO1");
    }
}
