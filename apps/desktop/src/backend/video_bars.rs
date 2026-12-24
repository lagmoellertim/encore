//! Keeps the black bars measured in video files in the database, so a song's video is cut
//! right from its first frame on every play after the first.

use encore_audio::video_bars::{FrameBars, VideoBarsCache, VideoFileKey};
use encore_store::Store;

pub struct StoreVideoBars(pub Store);

impl VideoBarsCache for StoreVideoBars {
    fn get(&self, key: &VideoFileKey) -> Option<FrameBars> {
        match self.0.get_video_bars(&key.path, key.size, key.mtime_ms) {
            Ok(found) => found.map(|(x, y)| FrameBars { x, y }),
            Err(e) => {
                tracing::warn!("Could not read the video bars of '{}': {e}", key.path);
                None
            }
        }
    }

    fn put(&self, key: &VideoFileKey, bars: FrameBars) {
        if let Err(e) = self
            .0
            .set_video_bars(&key.path, key.size, key.mtime_ms, bars.x, bars.y)
        {
            tracing::warn!("Could not keep the video bars of '{}': {e}", key.path);
        }
    }
}
