mod compressor;
mod eq;
mod gain;

pub use compressor::{CompParams, Compressor};
pub use eq::{EqParams, VoiceEq};
pub use gain::Gain;

pub(crate) fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
