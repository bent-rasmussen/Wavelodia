//! One module for each kind of file: reads it, and says for every moment what is to sound.
//!
//! The players among them do exactly what the original ones did. How it sounds is up to `engine`.
pub mod ahx;
pub mod aon;
pub mod audio;
pub mod fc;
pub mod it;
pub mod ml;
pub mod pt;
mod reader;
pub mod s3m;
mod seen;
pub mod tfmx;
pub mod tracker;
pub mod xm;
