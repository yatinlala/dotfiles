//! A window with the description and top comments of an online video.
mod draw;
mod fetch;
mod info;
mod window;

use anyhow::{Context, Result};

fn main() -> Result<()> {
    window::run(&std::env::args().nth(1).context("Usage: yt-info URL")?)
}
