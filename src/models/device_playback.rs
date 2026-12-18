//! Cross-device playback snapshot models.

use serde::{Deserialize, Deserializer, Serialize};

/// Accept an explicit JSON `null` for an array field as an empty vector.
///
/// A successful empty snapshot returns `"playList": null`; `#[serde(default)]`
/// only covers a missing field, so decode `null` explicitly instead of failing.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

/// Current-playlist snapshot returned by QQ Music's cross-platform home card.
///
/// This is a snapshot of the active remote player, not play history. The
/// observed response does not contain a seek position or playback mode.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OtherPlatformCurrentPlaylist {
    /// Response platform/type marker from the upstream `ct` field.
    #[serde(rename = "ct")]
    pub ct: i32,
    /// Response client/version marker from the upstream `cv` field.
    #[serde(rename = "cv")]
    pub cv: i32,
    /// Server snapshot update time, in Unix seconds.
    #[serde(rename = "updateTimestampSec")]
    pub update_timestamp_sec: i64,
    /// Song IDs surrounding the active song, in upstream playlist order.
    /// Duplicates are preserved.
    #[serde(rename = "playList", deserialize_with = "null_as_default")]
    pub play_list: Vec<i64>,
    /// Active song ID (`0` means that the response did not provide one).
    #[serde(rename = "listeningSongID")]
    pub listening_song_id: i64,
    /// Opaque server-provided display string. When it contains the observed
    /// nested JSON shape, use [`Self::display_text`] to decode it.
    pub text: Option<String>,
    /// Card lifetime, in seconds.
    #[serde(rename = "keepSec")]
    pub keep_sec: i32,
}

impl OtherPlatformCurrentPlaylist {
    /// Decode the observed optional `text` payload without making an otherwise
    /// usable snapshot fail when the server changes its presentation shape.
    pub fn display_text(&self) -> Option<OtherPlatformPlaylistText> {
        serde_json::from_str(self.text.as_deref()?).ok()
    }

    /// Whether the snapshot identifies an active song.
    pub fn has_current_song(&self) -> bool {
        self.listening_song_id > 0
    }
}

/// A device returned by `GetListeningDeviceList`.
///
/// The snapshot endpoint itself carries no device identity; this list is the
/// companion record that maps `ct` + `updateTimestampSec` to a device `uid`
/// and display name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ListeningDevice {
    /// Opaque server-side device identifier used by `SetSyncStatus` and
    /// `DeleteListeningDevice`.
    #[serde(rename = "uid")]
    pub uid: String,
    /// Platform marker: 1/11 phone, 6 Mac, 19 PC, 26 car.
    #[serde(rename = "ct")]
    pub ct: i32,
    /// Server-provided device label, e.g. `PC端 PC` / `手机端 iQOO 13`.
    #[serde(rename = "text")]
    pub text: String,
    /// Last update time for this device, in Unix seconds.
    #[serde(rename = "updateTimestampSec")]
    pub update_timestamp_sec: i64,
    /// `closeSync` from upstream. The official client treats every value other
    /// than `1` as sync enabled.
    #[serde(rename = "closeSync")]
    pub close_sync: i32,
}

impl ListeningDevice {
    /// Whether this device has listening-state sharing enabled.
    pub fn sync_enabled(&self) -> bool {
        self.close_sync != 1
    }
}

/// Response wrapper for `GetListeningDeviceList`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ListeningDeviceListResponse {
    /// `itemList` is `null` for an empty list on desktop-profile errors.
    #[serde(rename = "itemList", deserialize_with = "null_as_default")]
    pub item_list: Vec<ListeningDevice>,
}

/// `SetSyncStatus` values used by the official Android client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListeningSyncStatus {
    /// Enable sharing for the device (`status = 1`).
    Enabled,
    /// Disable sharing for the device (`status = 2`).
    Disabled,
}

impl ListeningSyncStatus {
    pub fn as_i32(self) -> i32 {
        match self {
            Self::Enabled => 1,
            Self::Disabled => 2,
        }
    }
}

/// Nested display fields observed inside `OtherPlatformCurrentPlaylist.text`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OtherPlatformPlaylistText {
    #[serde(rename = "txt")]
    pub text: String,
    #[serde(rename = "songName")]
    pub song_name: String,
}

/// One explicit update to the current account's listening state.
///
/// The service field names reflect the observed mobile contract. In particular,
/// `song_play_time_ms` is the track duration and `remaining_time_ms` is duration
/// minus current position; neither is the current position itself.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListeningMusicReportRequest {
    #[serde(rename = "songmid")]
    pub song_mid: String,
    #[serde(rename = "songtype")]
    pub song_type: i32,
    #[serde(rename = "pauseFlag")]
    pub pause_flag: bool,
    #[serde(rename = "remainingTime")]
    pub remaining_time_ms: u64,
    #[serde(rename = "songPlayTime")]
    pub song_play_time_ms: u64,
    #[serde(rename = "songid")]
    pub song_id: i64,
    pub speed: f32,
    #[serde(rename = "icon2")]
    pub icon2: i64,
    #[serde(rename = "playList")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_list: Option<Vec<i64>>,
}

/// Business result returned by `ListeningMusicReport`.
///
/// The observed mobile client treats `needPlayList` as a hint to include the
/// play list in later reports, not as a failure indicator; the server returns
/// `1` even for successful reports that already carried a play list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ListeningMusicReportResponse {
    #[serde(rename = "code")]
    pub code: i32,
    #[serde(rename = "errmsg")]
    pub err_msg: String,
    #[serde(rename = "needPlayList")]
    pub need_play_list: i32,
}
