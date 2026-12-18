//! Parakeet silently loses speech: whole phrases in long recordings, now and then all of a
//! short one (<https://github.com/handy-computer/transcribe.cpp/issues/71>). Short pieces and
//! a second try lose much less.

use crate::audio::SAMPLE_RATE;

const MS: usize = SAMPLE_RATE as usize / 1000;
const LONGEST: usize = 12_000 * MS;
const PAUSE: usize = 200 * MS;
const STEP: usize = 50 * MS;
/// About -60 dBFS.
const SILENCE: f32 = 0.001;
/// An empty answer depends on where the speech falls on the model's 80 ms frames.
const SHIFTS: [usize; 3] = [40 * MS, 120 * MS, 200 * MS];

fn energy(pcm: &[f32]) -> f32 {
    pcm.iter().map(|s| s * s).sum()
}

fn is_silent(pcm: &[f32]) -> bool {
    pcm.chunks(PAUSE)
        .all(|part| energy(part) <= SILENCE * SILENCE * part.len() as f32)
}

/// Splits at the quietest places, into pieces no longer than `LONGEST`.
fn split(mut pcm: &[f32]) -> Vec<&[f32]> {
    let mut pieces = Vec::new();
    while pcm.len() > LONGEST {
        // The end stays away from the end of the recording: a scrap of a piece is hard to read.
        let end = LONGEST.min(pcm.len() - LONGEST / 4);
        let pause = (LONGEST / 2..=end - PAUSE)
            .step_by(STEP)
            .min_by(|&a, &b| energy(&pcm[a..a + PAUSE]).total_cmp(&energy(&pcm[b..b + PAUSE])))
            .expect("the range is never empty");
        let (piece, rest) = pcm.split_at(pause + PAUSE / 2);
        pieces.push(piece);
        pcm = rest;
    }
    pieces.push(pcm);
    pieces
}

/// Runs `recognize` on every piece and joins the texts.
pub fn transcribe<E>(
    pcm: &[f32],
    mut recognize: impl FnMut(&[f32]) -> Result<String, E>,
) -> Result<String, E> {
    let mut texts = Vec::new();
    for piece in split(pcm) {
        let mut text = recognize(piece)?;
        if text.is_empty() && !is_silent(piece) {
            for shift in SHIFTS {
                text = recognize(&[&vec![0.0; shift], piece].concat())?;
                if !text.is_empty() {
                    break;
                }
            }
        }
        if !text.is_empty() {
            texts.push(text);
        }
    }
    Ok(texts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: usize = 1000 * MS;

    fn speech(seconds: usize) -> Vec<f32> {
        vec![0.1; seconds * SECOND]
    }

    /// Answers with the given texts in turn and notes the length of every request.
    fn run(pcm: &[f32], answers: &[&str]) -> (String, Vec<usize>) {
        let mut lengths = Vec::new();
        let text = transcribe(pcm, |piece| {
            lengths.push(piece.len());
            Ok::<_, ()>(answers[lengths.len() - 1].to_owned())
        });
        (text.unwrap(), lengths)
    }

    #[test]
    fn keeps_a_short_recording_whole() {
        assert_eq!(split(&speech(12)).len(), 1);
        assert_eq!(split(&[]).len(), 1);
    }

    #[test]
    fn splits_in_the_pause() {
        let mut pcm = speech(20);
        pcm[9 * SECOND..10 * SECOND].fill(0.0);
        let pieces = split(&pcm);
        assert_eq!(pieces.len(), 2);
        assert!((9 * SECOND..10 * SECOND).contains(&pieces[0].len()));
    }

    #[test]
    fn loses_no_samples_and_leaves_no_scraps() {
        for extra in [1, MS, SECOND, 19 * SECOND, 47 * SECOND] {
            let pcm: Vec<f32> = (0..LONGEST + extra).map(|i| (i % 977) as f32).collect();
            let pieces = split(&pcm);
            assert_eq!(pieces.concat(), pcm);
            assert!(
                pieces
                    .iter()
                    .all(|p| p.len() <= LONGEST && p.len() >= LONGEST / 4)
            );
        }
    }

    #[test]
    fn joins_the_texts() {
        let (text, lengths) = run(&speech(18), &["One.", "Two."]);
        assert_eq!(text, "One. Two.");
        assert_eq!(lengths.iter().sum::<usize>(), 18 * SECOND);
    }

    #[test]
    fn tries_again_after_an_empty_answer() {
        let (text, lengths) = run(&speech(1), &["", "", "Yes."]);
        assert_eq!(text, "Yes.");
        assert_eq!(lengths, [SECOND, SECOND + SHIFTS[0], SECOND + SHIFTS[1]]);

        let (text, lengths) = run(&speech(1), &["", "", "", ""]);
        assert_eq!(text, "");
        assert_eq!(lengths.len(), 1 + SHIFTS.len());
    }

    #[test]
    fn takes_silence_at_its_word() {
        let (text, lengths) = run(&vec![0.0005; SECOND], &[""]);
        assert_eq!(text, "");
        assert_eq!(lengths, [SECOND]);
    }

    #[test]
    fn passes_errors_on() {
        assert_eq!(transcribe(&speech(1), |_| Err("broken")), Err("broken"));
    }
}
