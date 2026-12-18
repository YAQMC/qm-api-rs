//! Cross-device playback snapshots and explicit listening-state reports.

use serde_json::json;
use tokio_util::sync::CancellationToken;

use super::ApiModule;
use crate::context::RequestOptions;
use crate::error::{QmError, Result};
use crate::models::device_playback::{
    ListeningDevice, ListeningDeviceListResponse, ListeningMusicReportRequest,
    ListeningMusicReportResponse, ListeningSyncStatus, OtherPlatformCurrentPlaylist,
};
use crate::models::Credential;
use crate::versioning::Platform;

/// Maximum decoded response size for the current-playlist snapshot.
pub const MAX_OTHER_PLATFORM_PLAYLIST_RESPONSE_BYTES: usize = 256 * 1024;
/// Maximum decoded response size for a listening-state report acknowledgment.
pub const MAX_LISTENING_REPORT_RESPONSE_BYTES: usize = 64 * 1024;
/// Maximum decoded response size for a listening-device list.
pub const MAX_LISTENING_DEVICE_LIST_RESPONSE_BYTES: usize = 64 * 1024;
/// Maximum decoded response size for device sync/delete acknowledgments.
pub const MAX_LISTENING_DEVICE_WRITE_RESPONSE_BYTES: usize = 8 * 1024;
/// The observed mobile report caps the submitted play-list slice at 100 IDs.
pub const MAX_LISTENING_REPORT_PLAYLIST_ITEMS: usize = 100;

const MODULE: &str = "music.richFlag.listening";
const METHOD: &str = "GetOtherPlatCurrentPlaylist";
const REPORT_METHOD: &str = "ListeningMusicReport";
const DEVICE_LIST_METHOD: &str = "GetListeningDeviceList";
const SET_SYNC_STATUS_METHOD: &str = "SetSyncStatus";
const DELETE_DEVICE_METHOD: &str = "DeleteListeningDevice";

/// API for reading another platform's playback snapshot and explicitly reporting
/// this client's listening state.
///
/// Snapshot reads do not publish state. Listening reports are remote state writes;
/// neither operation is a dedicated takeover or remote playback control command.
#[derive(Clone, Debug)]
pub struct DevicePlaybackApi {
    pub(crate) base: ApiModule,
}

impl DevicePlaybackApi {
    /// Read the latest other-platform playback snapshot using the client's
    /// current credential.
    pub async fn get_other_platform_current_playlist(
        &self,
    ) -> Result<OtherPlatformCurrentPlaylist> {
        self.get_other_platform_current_playlist_with_cancellation(None, CancellationToken::new())
            .await
    }

    /// Read the snapshot for an explicit account credential.
    pub async fn get_other_platform_current_playlist_for(
        &self,
        credential: &Credential,
    ) -> Result<OtherPlatformCurrentPlaylist> {
        self.get_other_platform_current_playlist_with_cancellation(
            Some(credential),
            CancellationToken::new(),
        )
        .await
    }

    /// Read with explicit credential selection and cancellation.
    pub async fn get_other_platform_current_playlist_with_cancellation(
        &self,
        credential: Option<&Credential>,
        cancellation: CancellationToken,
    ) -> Result<OtherPlatformCurrentPlaylist> {
        let mut options = RequestOptions::default();
        options.credential = credential.cloned();
        options.require_login = true;
        options.sign = true;
        options.cancellation = cancellation.clone();

        let data = self
            .base
            .context
            .request_cgi_with_response_limit(
                MODULE,
                METHOD,
                json!({}),
                &options,
                Some(MAX_OTHER_PLATFORM_PLAYLIST_RESPONSE_BYTES),
            )
            .await?
            .require_success()?;

        let parse = tokio::task::spawn_blocking(move || {
            serde_json::from_value(data).map_err(|_| QmError::Protocol {
                stage: "other-platform-playlist",
                message: "invalid current-playlist response shape".into(),
            })
        });
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => Err(QmError::cancelled()),
            result = parse => result.map_err(|_| QmError::Protocol {
                stage: "other-platform-playlist",
                message: "response parser task failed".into(),
            })?,
        }
    }

    /// Explicitly publish this client's active track state for the current
    /// account. This is a remote state write, not a dedicated takeover command.
    ///
    /// The caller must invoke it only for a deliberate player state transition.
    /// It uses `RetryClass::Write`, so the transport does not automatically
    /// replay it after an ambiguous network failure.
    pub async fn report_listening_music(
        &self,
        request: &ListeningMusicReportRequest,
        credential: &Credential,
        cancellation: CancellationToken,
    ) -> Result<ListeningMusicReportResponse> {
        if request.song_mid.trim().is_empty()
            || request.song_mid.len() > 128
            || request.song_id < 0
            || !request.speed.is_finite()
            || request.speed <= 0.0
            || request
                .play_list
                .as_ref()
                .is_some_and(|songs| songs.len() > MAX_LISTENING_REPORT_PLAYLIST_ITEMS)
            || (request.song_play_time_ms > 0
                && request.remaining_time_ms > request.song_play_time_ms)
        {
            return Err(QmError::ValueError(
                "invalid listening report fields".into(),
            ));
        }
        if cancellation.is_cancelled() {
            return Err(QmError::cancelled());
        }

        let mut options = RequestOptions::default();
        options.credential = Some(credential.clone());
        options.require_login = true;
        options.preserve_bool = true;
        options.sign = true;
        options.retry = crate::RetryClass::Write;
        options.cancellation = cancellation.clone();
        // Live check (2026-12-18): `ListeningMusicReport` sent with the Desktop
        // CGI profile (ct=19) is answered with `code=0` but does not change
        // `GetOtherPlatCurrentPlaylist`. Only requests carrying the mobile
        // profile fields (QIMEI, GetSession uid/sid, authst) persist a snapshot.
        // Publish through the Android profile while retaining the caller's
        // platform markers so peers still label the snapshot as PC/Web.
        let logical_platform = self.base.context.platform;
        if logical_platform != Platform::Android {
            let profile = self
                .base
                .context
                .version_policy
                .get_profile(logical_platform);
            let mut comm = serde_json::Map::new();
            comm.insert("ct".into(), json!(profile.ct.to_string()));
            comm.insert("cv".into(), json!(profile.cv.to_string()));
            comm.insert("chid".into(), json!("0"));
            if let Some(platform) = profile.platform.as_ref() {
                comm.insert("platform".into(), json!(platform));
            }
            options.platform = Some(Platform::Android);
            options.comm = Some(serde_json::Value::Object(comm));
        }

        let param = serde_json::to_value(request)?;
        let response = self
            .base
            .context
            .request_cgi_with_response_limit(
                MODULE,
                REPORT_METHOD,
                param,
                &options,
                Some(MAX_LISTENING_REPORT_RESPONSE_BYTES),
            )
            .await?
            .require_success()?;
        let parse = tokio::task::spawn_blocking(move || {
            serde_json::from_value(response).map_err(|_| QmError::Protocol {
                stage: "listening-report",
                message: "invalid listening report response shape".into(),
            })
        });
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => Err(QmError::cancelled()),
            result = parse => result.map_err(|_| QmError::Protocol {
                stage: "listening-report",
                message: "response parser task failed".into(),
            })?,
        }
    }

    /// Read the account's cross-device listening device list.
    ///
    /// `GetListeningDeviceList` only answers the Android CGI profile: the same
    /// request sent with the Desktop profile returns business code `22006`
    /// with `itemList: null`. Non-Android clients therefore send this read
    /// with the Android profile.
    pub async fn get_listening_device_list(&self) -> Result<Vec<ListeningDevice>> {
        self.listening_device_list(None).await
    }

    /// Read the device list for an explicit account credential.
    pub async fn get_listening_device_list_for(
        &self,
        credential: &Credential,
    ) -> Result<Vec<ListeningDevice>> {
        self.listening_device_list(Some(credential)).await
    }

    async fn listening_device_list(
        &self,
        credential: Option<&Credential>,
    ) -> Result<Vec<ListeningDevice>> {
        let options = self.listening_device_options(credential);
        let data = self
            .base
            .context
            .request_cgi_with_response_limit(
                MODULE,
                DEVICE_LIST_METHOD,
                json!({}),
                &options,
                Some(MAX_LISTENING_DEVICE_LIST_RESPONSE_BYTES),
            )
            .await?
            .require_success()?;
        let parse = tokio::task::spawn_blocking(move || {
            serde_json::from_value::<ListeningDeviceListResponse>(data)
                .map(|response| response.item_list)
                .map_err(|_| QmError::Protocol {
                    stage: "listening-device-list",
                    message: "invalid listening device list response shape".into(),
                })
        });
        parse.await.map_err(|_| QmError::Protocol {
            stage: "listening-device-list",
            message: "response parser task failed".into(),
        })?
    }

    /// Change whether one listed device shares listening state.
    ///
    /// The official Android client sends `status = 1` to enable and `2` to
    /// disable sync; see [`ListeningSyncStatus`]. This is a remote state write
    /// and uses `RetryClass::Write` (no automatic retry after ambiguity).
    pub async fn set_sync_status(&self, uid: &str, status: ListeningSyncStatus) -> Result<()> {
        validate_listening_device_uid(uid)?;
        let param = json!({"uid": uid, "status": status.as_i32()});
        self.write_listening_device(SET_SYNC_STATUS_METHOD, param)
            .await
    }

    /// Remove one device from the account's cross-device device list.
    ///
    /// This is a remote state write and uses `RetryClass::Write` (no automatic
    /// retry after ambiguity).
    pub async fn delete_listening_device(&self, uid: &str) -> Result<()> {
        validate_listening_device_uid(uid)?;
        let param = json!({"uid": uid});
        self.write_listening_device(DELETE_DEVICE_METHOD, param)
            .await
    }

    fn listening_device_options(&self, credential: Option<&Credential>) -> RequestOptions {
        let mut options = RequestOptions::default();
        options.credential = credential.cloned();
        options.require_login = true;
        options.sign = true;
        if self.base.context.platform != Platform::Android {
            options.platform = Some(Platform::Android);
        }
        options
    }

    async fn write_listening_device(&self, method: &str, param: serde_json::Value) -> Result<()> {
        let mut options = self.listening_device_options(None);
        options.retry = crate::RetryClass::Write;
        self.base
            .context
            .request_cgi_with_response_limit(
                MODULE,
                method,
                param,
                &options,
                Some(MAX_LISTENING_DEVICE_WRITE_RESPONSE_BYTES),
            )
            .await?
            .require_success()?;
        Ok(())
    }

    pub(crate) fn new(context: std::sync::Arc<crate::context::ApiContext>) -> Self {
        Self {
            base: ApiModule::new(context),
        }
    }
}

fn validate_listening_device_uid(uid: &str) -> Result<()> {
    if uid.is_empty() || uid.len() > 64 || uid.chars().any(char::is_whitespace) {
        return Err(QmError::ValueError("invalid listening device uid".into()));
    }
    Ok(())
}

#[cfg(test)]
#[path = "device_playback_tests.rs"]
mod tests;
