use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=TALKIS_TINYASR_DIR");
    let input = PathBuf::from(env::var_os("TALKIS_TINYASR_DIR").expect("Set TALKIS_TINYASR_DIR"));
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());

    // Use the same pinned model files as the desktop. No runtime download.
    for (name, expected) in [
        (
            "en-ru-uk.tzf",
            "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
        ),
        (
            "silero_vad.onnx",
            "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
        ),
    ] {
        let path = input.join(format!("{name}.gz"));
        println!("cargo:rerun-if-changed={}", path.display());
        let data = fs::read(&path)?;
        assert_eq!(
            format!("{:x}", Sha256::digest(&data)),
            expected,
            "Invalid {name}.gz"
        );
        let mut dest = fs::File::create(output.join(name))?;
        io::copy(&mut GzDecoder::new(data.as_slice()), &mut dest)?;
    }
    Ok(())
}
