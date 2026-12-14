use hound::{SampleFormat, WavReader, WavSpec};

pub const SAMPLE_RATE: u32 = 16_000;

const EXPECTED: WavSpec = WavSpec {
    channels: 1,
    sample_rate: SAMPLE_RATE,
    bits_per_sample: 16,
    sample_format: SampleFormat::Int,
};

pub fn decode_wav(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let reader = WavReader::new(bytes).map_err(|e| format!("cannot read the WAV file: {e}"))?;
    if reader.spec() != EXPECTED {
        return Err(format!(
            "expected 16 kHz mono 16-bit PCM, got {:?}",
            reader.spec()
        ));
    }
    reader
        .into_samples::<i16>()
        .map(|sample| sample.map(|s| f32::from(s) / 32768.0))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("cannot read the WAV file: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn wav(spec: WavSpec, samples: &[i16]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut out, spec).unwrap();
        for &s in samples {
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_pcm16() {
        let bytes = wav(EXPECTED, &[0, i16::MIN, 16384]);
        assert_eq!(decode_wav(&bytes).unwrap(), [0.0, -1.0, 0.5]);
    }

    #[test]
    fn refuses_other_formats() {
        let spec = WavSpec {
            sample_rate: 44_100,
            ..EXPECTED
        };
        assert!(decode_wav(&wav(spec, &[0])).unwrap_err().contains("16 kHz"));
        assert!(decode_wav(b"{}").is_err());
    }
}
