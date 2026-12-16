//! Get the video's metadata from yt-dlp.
use crate::info::Update;
use anyhow::{Result, bail};
use serde::Deserialize;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::{
    io::{BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
};

#[derive(Deserialize)]
pub struct Video {
    pub extractor: Option<String>,
    pub title: Option<String>,
    pub channel: Option<String>,
    pub uploader: Option<String>,
    /// YYYYMMDD
    pub upload_date: Option<String>,
    pub view_count: Option<u64>,
    pub like_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub description: Option<String>,
}
#[derive(Deserialize)]
pub struct Comment {
    pub id: String,
    /// "root", or the id of the comment this replies to.
    pub parent: Option<String>,
    pub author: Option<String>,
    pub text: Option<String>,
    pub like_count: Option<u64>,
    #[serde(rename = "_time_text")]
    pub time: Option<String>,
    pub is_pinned: Option<bool>,
    pub author_is_uploader: Option<bool>,
}

#[derive(Default)]
struct State {
    child: Option<Child>,
    closed: bool,
}
impl State {
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
/// The running yt-dlp, stopped when the window closes.
pub struct Job(Arc<Mutex<State>>);
impl Drop for Job {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap();
        state.closed = true;
        state.stop();
    }
}

/// Run yt-dlp and pass on the lines that it prints: the video, then its comments.
/// `max` is YouTube's limit on comments: total, threads, replies, replies per thread.
fn run(state: &Mutex<State>, url: &str, max: &str, mut line: impl FnMut(usize, &str) -> Option<()>) -> Result<()> {
    let (stdout, mut stderr) = {
        let mut state = state.lock().unwrap();
        if state.closed {
            bail!("Closed");
        }
        let mut child = Command::new("yt-dlp")
            .args(["--skip-download", "--no-playlist", "--no-warnings", "--write-comments"])
            // Nothing is played, so skip the slow work of finding playable formats.
            .args(["--ignore-no-formats-error", "--extractor-args"])
            .arg(format!("youtube:comment_sort=top;max_comments={max};player_skip=configs,js;skip=hls,dash"))
            .args(["--print", "pre_process:%(.{extractor,title,channel,uploader,upload_date,view_count,like_count,comment_count,description})j"])
            .args(["--print", "%(comments)j", "--", url])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let pipes = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        state.stop(); // The last run has printed everything.
        state.child = Some(child);
        pipes
    };
    let mut lines = BufReader::new(stdout).lines().map_while(Result::ok);
    if (0..2).try_for_each(|i| line(i, &lines.next()?)).is_none() {
        let mut errors = String::new();
        let _ = stderr.read_to_string(&mut errors);
        bail!("{}", errors.trim().lines().last().unwrap_or("yt-dlp returned nothing"));
    }
    Ok(())
}

/// Send the video and its top comments, then the replies. YouTube needs a request for each
/// thread's replies, so they take much longer. One yt-dlp runs at a time, to not look like a bot.
pub fn start(url: &str, send: Sender<Update>) -> Job {
    let state = Arc::new(Mutex::new(State::default()));
    let job = Job(state.clone());
    let url = url.to_owned();
    thread::spawn(move || {
        let (mut youtube, mut more) = (false, false);
        let result = run(&state, &url, "30,30,0,0", |i, line| {
            if i == 0 {
                let video: Video = serde_json::from_str(line).ok()?;
                youtube = video.extractor.as_deref() == Some("youtube");
                let _ = send.send(Update::Video(video));
            } else {
                // null if they could not be fetched, or NA for sites without comments.
                let comments: Option<Vec<Comment>> = serde_json::from_str(line).unwrap_or(None);
                // Other sites send replies along with the comments.
                more = youtube && comments.as_ref().is_some_and(|c| !c.is_empty());
                let _ = send.send(Update::Comments { comments, more });
            }
            Some(())
        });
        if let Err(error) = result {
            let _ = send.send(Update::Failed(error.to_string()));
        } else if more {
            let mut comments = None;
            let _ = run(&state, &url, "330,30,300,10", |i, line| {
                if i == 1 {
                    comments = serde_json::from_str(line).unwrap_or(None);
                }
                Some(())
            });
            let _ = send.send(Update::Replies(comments));
        }
    });
    job
}
