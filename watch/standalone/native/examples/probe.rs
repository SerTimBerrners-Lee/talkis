use std::time::Instant;

fn main() {
    let path = std::env::args_os()
        .nth(1)
        .expect("Provide a synthetic 16 kHz mono PCM16 WAV");
    let mut wav = hound::WavReader::open(path).unwrap();
    let spec = wav.spec();
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample),
        (1, 16_000, 16)
    );
    let samples: Vec<_> = wav.samples::<i16>().map(Result::unwrap).collect();
    let mut output = [0u8; 4096];
    for run in ["cold", "warm"] {
        let start = Instant::now();
        let size = unsafe {
            talkis_watch_asr::talkis_watch_recognize(
                samples.as_ptr(),
                samples.len(),
                output.as_mut_ptr(),
                output.len(),
            )
        };
        assert!(size > 0, "expected speech");
        let text = std::str::from_utf8(&output[..size as usize]).unwrap();
        println!(
            "{run} audio_ms={} elapsed_ms={} {text}",
            samples.len() / 16,
            start.elapsed().as_millis()
        );
    }
}
