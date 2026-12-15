//! Android 听歌流水 (imusic_tj) 上报模型.

use serde::{Deserialize, Serialize};

/// 一次听歌流水上报请求.
///
/// 对应 Android 客户端 `PlayInfoStatics` 的 `cmd=1` 上报项。调用方只需提供
/// 业务上已知的歌曲与播放时长；其余统计字段会由 [`Self::new`] 填入与移动端
/// 一致的默认值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayDurationReportRequest {
    /// 歌曲数字 ID (`songid`).
    pub song_id: i64,
    /// 歌曲类型 (`songtype`), 普通歌曲为 `0`.
    pub song_type: i32,
    /// 本次播放的秒数 (`time`), 写入 `play_duration_mi` 时换算为毫秒.
    pub played_seconds: u64,
    /// 音频总时长, 毫秒 (`audiotime`).
    pub audio_duration_ms: u64,
    /// 播放地址的 `vkey` (`vkey`), 未知时可为空.
    pub vkey: String,
    /// 第一位歌手的数字 ID (`singerid`), 未知时为 `0`.
    pub singer_id: i64,
    /// 第一位歌手名 (`co_singer`), 未知时为空.
    pub co_singer: String,
    /// 播放类型 (`playtype`), 默认 `5`.
    pub play_type: i32,
    /// 播放来源 (`from`), 默认 `"8,"`.
    pub from: String,
    /// 写入 `string27` 的播放场景统计.
    pub scene: PlayDurationScene,
}

impl PlayDurationReportRequest {
    /// 以最少字段创建请求; 场景统计默认与移动端一致 (前台亮屏).
    pub fn new(song_id: i64, played_seconds: u64, audio_duration_ms: u64) -> Self {
        Self {
            song_id,
            song_type: 0,
            played_seconds,
            audio_duration_ms,
            vkey: String::new(),
            singer_id: 0,
            co_singer: String::new(),
            play_type: 5,
            from: "8,".into(),
            scene: PlayDurationScene::for_played_seconds(played_seconds),
        }
    }
}

/// `string27` 中的播放场景统计 (对应 `PlayerDurationStatisticHelper.a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayDurationScene {
    /// 播放时是否亮屏 (`screen_on`, `0`/`1`).
    pub screen_on: i32,
    /// 播放时 App 是否在前台 (`app_in`, `0`/`1`).
    pub app_in: i32,
    /// App 前台秒数 (`app_time`).
    pub app_time: u64,
    /// 播放页前台秒数 (`playpage_time`).
    pub playpage_time: u64,
    /// 扣除暂停后的 App 前台秒数 (`no_pause_app_time`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_pause_app_time: Option<u64>,
    /// 扣除暂停后的播放页前台秒数 (`no_pause_playpage_time`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_pause_playpage_time: Option<u64>,
    /// 推荐标签 ID (`tag_id`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_id: Option<i64>,
    /// 推荐标签类型 (`tag_type`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_type: Option<i64>,
    /// 起播播放类型 (`start_playtype`).
    #[serde(rename = "start_playtype", skip_serializing_if = "Option::is_none")]
    pub start_play_type: Option<i32>,
    /// 起播播放位置 (`start_playtime`).
    #[serde(rename = "start_playtime", skip_serializing_if = "Option::is_none")]
    pub start_play_time: Option<i64>,
    /// 起播 App 前台状态 (`start_app_in`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_app_in: Option<i32>,
    /// 起播亮屏状态 (`start_screen_on`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_screen_on: Option<i32>,
}

impl PlayDurationScene {
    /// 与移动端一致的默认场景: 前台亮屏, 播放页约占四成时长.
    pub fn for_played_seconds(played_seconds: u64) -> Self {
        Self {
            screen_on: 1,
            app_in: 1,
            app_time: played_seconds,
            playpage_time: played_seconds * 2 / 5,
            no_pause_app_time: None,
            no_pause_playpage_time: None,
            tag_id: None,
            tag_type: None,
            start_play_type: None,
            start_play_time: None,
            start_app_in: None,
            start_screen_on: None,
        }
    }
}

/// 听歌流水上报的响应.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PlayDurationReportResponse {
    /// 业务码, `0` 表示已接收.
    pub code: i32,
    /// 业务消息 (`msg` 或 `errmsg`).
    #[serde(alias = "errmsg")]
    pub msg: String,
    /// 可选附加数据.
    pub data: Option<serde_json::Value>,
}

impl PlayDurationReportResponse {
    /// 上报是否被服务端接收.
    pub fn is_success(&self) -> bool {
        self.code == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_scene_matches_mobile_shape() {
        let scene = PlayDurationScene::for_played_seconds(60);
        let value = serde_json::to_value(&scene).unwrap();
        assert_eq!(value["screen_on"], 1);
        assert_eq!(value["app_in"], 1);
        assert_eq!(value["app_time"], 60);
        assert_eq!(value["playpage_time"], 24);
        assert!(value.get("no_pause_app_time").is_none());
        assert!(value.get("tag_id").is_none());
    }

    #[test]
    fn scene_keeps_official_field_names() {
        let mut scene = PlayDurationScene::for_played_seconds(30);
        scene.tag_id = Some(10001);
        scene.tag_type = Some(15);
        scene.start_play_type = Some(2);
        scene.start_play_time = Some(45);
        let value = serde_json::to_value(&scene).unwrap();
        assert_eq!(value["tag_id"], 10001);
        assert_eq!(value["tag_type"], 15);
        assert_eq!(value["start_playtype"], 2);
        assert_eq!(value["start_playtime"], 45);
    }
}
