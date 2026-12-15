//! 听歌报告 (Music Report) 响应模型.
//!
//! 对应官方新版 H5 `i2.y.qq.com/n3/client/pages/listen_report_new/` 使用的
//! `music.individuation.*` 系列接口。所有字段均带默认值, 服务端省略或返回
//! `null` 时不会导致整条响应解码失败。

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

use crate::models::base::Song;
use crate::models::de::null_as_default;

// ---------------------------------------------------------------------------
// 主页 (`ListenReportSvr/GetListenReportHome`)
// ---------------------------------------------------------------------------

/// 报告账号信息.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportUserInfo {
    pub avatar: String,
    pub nick: String,
    pub persona_code: String,
    pub persona_name: String,
    /// 加密 uin (如 `xxxx**`).
    pub uin: String,
}

/// 音乐心情摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMusicMood {
    pub enable: bool,
    pub mood: String,
    pub ratio: i64,
    pub title: String,
}

/// 音乐年龄摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMusicAge {
    pub age: f64,
    pub diff: f64,
    pub enable: bool,
    pub title: String,
    pub up_or_down: i64,
}

/// 通用折线点 (`date` + `value`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportValuePoint {
    pub date: String,
    pub value: i64,
}

/// 听歌时长摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTime {
    /// 当前协议返回 `null`; 保留为原始值.
    #[serde(deserialize_with = "null_as_default")]
    pub chart: Vec<ListenReportValuePoint>,
    pub diff_min: i64,
    #[serde(rename = "durationchart", deserialize_with = "null_as_default")]
    pub duration_chart: Vec<ListenReportValuePoint>,
    pub enable: bool,
    pub listen_time_min: i64,
    pub title: String,
    pub up_or_down: i64,
}

/// 明细分项指标 (曲风 / 语种).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMetric {
    pub label: String,
    pub total_count: i64,
    pub value: i64,
}

/// 口味多样性摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteDiversitys {
    pub enable: bool,
    pub genre: ListenReportMetric,
    pub language: ListenReportMetric,
    pub score: i64,
    pub title: String,
}

/// 音乐时刻场景 (`todayMoment.scenes[]` / 音乐时刻列表共用).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMomentScene {
    pub cover: String,
    /// 场景附加数据, 结构随 `type` 变化 (可能为 `null`).
    pub data: Value,
    pub date: String,
    pub desc: String,
    pub has_detail: bool,
    pub subtitle: String,
    pub tag: String,
    pub time_range: String,
    pub title: String,
    pub ts: i64,
    #[serde(rename = "type")]
    pub scene_type: i64,
}

/// 今日音乐时刻.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportTodayMoment {
    pub enable: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub scenes: Vec<ListenReportMomentScene>,
}

/// 听歌护照摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportPassport {
    pub cover: String,
    pub enable: bool,
    pub has_new_unlock: bool,
    pub title: String,
    pub total_country_cnt: i64,
    pub visited_country_cnt: i64,
}

/// 歌手星图节点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportStarNode {
    pub cover: String,
    pub name: String,
}

/// 歌手星图摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarCloud {
    pub enable: bool,
    pub main_node: ListenReportStarNode,
    pub music_cnt: i64,
    pub new_cnt: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub nodes: Vec<ListenReportStarNode>,
    pub title: String,
}

/// 月度之歌摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMonthSong {
    pub cover: String,
    pub enable: bool,
    pub magic_color: String,
    pub play_cnt: i64,
    pub title: String,
}

/// 月度艺人摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMonthArtist {
    pub cover: String,
    pub enable: bool,
    pub listen_time_min: i64,
    pub title: String,
}

/// 歌词关键词摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportLyricKeywordSummary {
    pub cnt: i64,
    pub cover: String,
    pub enable: bool,
    pub title: String,
}

/// 口味相似度摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteSimilarity {
    pub enable: bool,
    pub friend_enc_uin: String,
    pub main_cover: String,
    pub similarity: i64,
    pub sub_cover: String,
    pub title: String,
}

/// 我的轨迹摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportRecentPlay {
    pub cover: String,
    pub enable: bool,
    pub sub_title: String,
    pub title: String,
}

/// 听力报告摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportHearingHealth {
    pub enable: bool,
    pub health_score: i64,
    pub health_severity: String,
    pub title: String,
}

/// 听歌画像摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenProfile {
    pub cover: String,
    pub enable: bool,
    pub ext: Value,
    pub scheme: String,
    pub sub_title: String,
    pub sub_type: i64,
    pub title: String,
}

/// `ListenReportSvr/GetListenReportHome` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportHomeResponse {
    pub consecutive_days: i64,
    pub hearing_health: ListenReportHearingHealth,
    pub listen_profile: ListenReportListenProfile,
    pub listen_time: ListenReportListenTime,
    pub lyric_keyword: ListenReportLyricKeywordSummary,
    pub month_artist: ListenReportMonthArtist,
    pub month_song: ListenReportMonthSong,
    pub music_age: ListenReportMusicAge,
    pub music_mood: ListenReportMusicMood,
    pub passport: ListenReportPassport,
    pub recent_play: ListenReportRecentPlay,
    /// 报告日期, 8 位 `YYYYMMDD`.
    pub report_date: String,
    pub star_cloud: ListenReportStarCloud,
    pub taste_diversitys: ListenReportTasteDiversitys,
    pub taste_similarity: ListenReportTasteSimilarity,
    pub today_moment: ListenReportTodayMoment,
    /// 分享/子页跳转 token.
    pub token: String,
    pub total_days: i64,
    pub user_info: ListenReportUserInfo,
}

// ---------------------------------------------------------------------------
// 总览 (`ListenReportSvr/GetOverview`)
// ---------------------------------------------------------------------------

/// 总览入口卡.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportOverviewCard {
    pub cmd: i64,
    pub cover: String,
    pub sub_title: String,
    pub title: String,
    #[serde(deserialize_with = "null_as_default")]
    pub tracks: Vec<Song>,
}

/// 总览模块折线点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportOverviewChartPoint {
    pub label: String,
    pub value: f64,
}

/// 总览模块入口卡 (音乐年龄 / 音乐心情 / 月度之歌).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportOverviewModule {
    #[serde(deserialize_with = "null_as_default")]
    pub chart: Vec<ListenReportOverviewChartPoint>,
    /// `biz` / 数值等随模块类型变化的数据.
    pub data: Value,
    pub jump_url: String,
    pub module_type: i64,
    pub sub_title: String,
    pub title: String,
    pub words: String,
}

/// 总览好友榜入口.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportOverviewFriendRank {
    pub jump_to: String,
    pub rank: String,
}

/// 总览听歌时长汇总.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportOverviewListenTime {
    pub active_hour: i64,
    pub listen_cnt: i64,
    pub listen_time_sec: i64,
    pub percent: i64,
    pub up_or_down: i64,
}

/// `ListenReportSvr/GetOverview` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportOverviewResponse {
    /// 月度听歌次数 (`YYYYMM` -> 次数).
    pub bar: BTreeMap<String, i64>,
    pub card: ListenReportOverviewCard,
    #[serde(deserialize_with = "null_as_default")]
    pub day_tracks: Vec<Song>,
    pub friend_rank: ListenReportOverviewFriendRank,
    pub listen_time: ListenReportOverviewListenTime,
    #[serde(deserialize_with = "null_as_default")]
    pub modules: Vec<ListenReportOverviewModule>,
    pub modules_enable: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub month_tracks: Vec<Song>,
    #[serde(deserialize_with = "null_as_default")]
    pub week_tracks: Vec<Song>,
    #[serde(deserialize_with = "null_as_default")]
    pub year_tracks: Vec<Song>,
}

// ---------------------------------------------------------------------------
// 音乐年龄 (`ListenReportAgeMoodSvr/GetListenAge`)
// ---------------------------------------------------------------------------

/// 年龄曲线点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportAgeCurvePoint {
    pub age: f64,
    pub date: String,
}

/// 当前听歌年龄.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportAgeBlock {
    pub age: f64,
    #[serde(deserialize_with = "null_as_default")]
    pub curve: Vec<ListenReportAgeCurvePoint>,
    pub diff: f64,
    pub enable: bool,
    pub title: String,
}

/// 年龄构成项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportAgeDimensionItem {
    pub title: String,
    #[serde(rename = "type")]
    pub item_type: i64,
    pub value: i64,
    /// 仅部分维度返回 (如流派).
    pub ratio: i64,
}

/// 维度分析 (年代 / 流派 / 语种).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportAgeDimension {
    pub contribution: f64,
    pub desc: String,
    pub enable: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub items: Vec<ListenReportAgeDimensionItem>,
    pub title: String,
}

/// 青春主题项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportAgeThemeItem {
    pub pic1: String,
    pub pic2: String,
    pub song_cnt: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub song_ids: Vec<i64>,
    pub title: String,
}

/// 青春主题维度.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportAgeTheme {
    pub contribution: f64,
    pub desc: String,
    pub enable: bool,
    pub items: Vec<ListenReportAgeThemeItem>,
    pub title: String,
}

/// `ListenReportAgeMoodSvr/GetListenAge` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportAgeResponse {
    pub age: ListenReportAgeBlock,
    pub date: String,
    pub era: ListenReportAgeDimension,
    pub genre: ListenReportAgeDimension,
    pub language: ListenReportAgeDimension,
    pub period: i64,
    pub theme: ListenReportAgeTheme,
}

// ---------------------------------------------------------------------------
// 音乐心情 (`ListenReportAgeMoodSvr/GetMoodReport`)
// ---------------------------------------------------------------------------

/// 心情歌单曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodSong {
    pub is_fav: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub track: Song,
}

/// 情绪疏解曲目块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodBloom {
    pub desc: String,
    pub enable: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub songs: Vec<ListenReportMoodSong>,
    pub title: String,
}

/// 心情占比项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportMoodRatio {
    pub mood: i64,
    pub ratio: i64,
}

/// 心情浓度.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodConcentration {
    pub concentration: i64,
    pub desc: String,
    pub diff: i64,
    pub enable: bool,
    pub mood: i64,
    pub pic: String,
    #[serde(deserialize_with = "null_as_default")]
    pub ratios: Vec<ListenReportMoodRatio>,
    pub title: String,
}

/// 心情曲线点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodCurvePoint {
    pub date: String,
    pub mood_index: i64,
}

/// 心情曲线块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodCurveBlock {
    #[serde(deserialize_with = "null_as_default")]
    pub curve: Vec<ListenReportMoodCurvePoint>,
    pub date: String,
    pub period: i64,
    pub title: String,
}

/// 心情推荐歌单.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodPlaylist {
    pub pic1: String,
    pub pic2: String,
    #[serde(deserialize_with = "null_as_default")]
    pub song_ids: Vec<i64>,
    pub subtitle: String,
    pub title: String,
}

/// 心情推荐歌单块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodPlaylistBlock {
    pub desc: String,
    pub enable: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub playlists: Vec<ListenReportMoodPlaylist>,
    pub title: String,
}

/// `ListenReportAgeMoodSvr/GetMoodReport` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMoodResponse {
    pub bloom_songs: ListenReportMoodBloom,
    pub concentration: ListenReportMoodConcentration,
    pub curve: ListenReportMoodCurveBlock,
    pub date: String,
    pub period: i64,
    pub playlist: ListenReportMoodPlaylistBlock,
}

/// `ListenReportAgeMoodSvr/GetMoodCurve` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportMoodCurveResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub curve: Vec<ListenReportMoodCurvePoint>,
}

// ---------------------------------------------------------------------------
// 口味多样性 (`TasteDiversity/Home`、`TasteDiversity/TgTrend`)
// ---------------------------------------------------------------------------

/// AI 文案解读.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportAiText {
    #[serde(rename = "aitext_key")]
    pub aitext_key: String,
    pub bid: i64,
    pub bubble: String,
    pub finish: bool,
    pub safety_hit: bool,
    pub scheme: String,
    pub text: String,
}

/// 多样性占比项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteSlice {
    pub curr: i64,
    pub diff: i64,
    #[serde(rename = "new")]
    pub is_new: bool,
    pub prev: i64,
    pub tag: String,
}

/// 曲风 / 语种维度.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteDimension {
    pub ai_text: ListenReportAiText,
    pub d: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub diversity: Vec<ListenReportTasteSlice>,
    pub m: i64,
    pub song_recomm_text: String,
    pub sub_text: String,
    #[serde(deserialize_with = "null_as_default")]
    pub tracks: Vec<Song>,
    pub y: i64,
}

/// 口味多样性页头.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteHeader {
    pub ai_text: ListenReportAiText,
    pub cur: i64,
    pub dft_text: String,
    pub diff: i64,
    pub err_logic_bm: i64,
    pub from_yesterday: bool,
    #[serde(rename = "genr_diff")]
    pub genre_diff: i64,
    #[serde(rename = "genr_inc")]
    pub genre_inc: i64,
    #[serde(rename = "genr_sum")]
    pub genre_sum: i64,
    pub inc: i64,
    #[serde(rename = "lang_diff")]
    pub lang_diff: i64,
    pub lang_inc: i64,
    pub lang_sum: i64,
    pub need_hide: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub recently: Vec<Song>,
}

/// 趋势点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteTrendPoint {
    pub ai_text: ListenReportAiText,
    pub d: i64,
    pub m: i64,
    pub val: i64,
    pub y: i64,
}

/// 口味多样性趋势.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportTasteTrends {
    pub ai_text: ListenReportAiText,
    pub dft_text: String,
    pub dim: i64,
    pub need_hide: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub recently: Vec<ListenReportTasteTrendPoint>,
}

/// `TasteDiversity/Home` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportTasteDiversityResponse {
    pub ext: Value,
    pub genr: ListenReportTasteDimension,
    pub header: ListenReportTasteHeader,
    pub lang: ListenReportTasteDimension,
    pub trends: ListenReportTasteTrends,
}

/// `TasteDiversity/TgTrend` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportTasteDiversityTrendsResponse {
    pub trends: ListenReportTasteTrends,
}

// ---------------------------------------------------------------------------
// 歌手星图 (`StarAtlasSvr/*`)
// ---------------------------------------------------------------------------

/// 星图歌手热门曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarAtlasHotTrack {
    pub cover: String,
    pub name: String,
    pub singer_name: String,
    pub song_id: i64,
    pub song_mid: String,
}

/// 星图歌手节点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarAtlasSinger {
    pub avatar: String,
    pub hot_track: ListenReportStarAtlasHotTrack,
    pub play_times: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub related_singers: Vec<ListenReportStarAtlasSinger>,
    pub singer_id: i64,
    pub singer_mid: String,
    pub singer_name: String,
    pub song_cnt: i64,
}

/// `StarAtlasSvr/GetStarAtlas` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarAtlasResponse {
    pub recent_lit_cnt: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub singers_by_play_cnt: Vec<ListenReportStarAtlasSinger>,
    #[serde(deserialize_with = "null_as_default")]
    pub singers_by_song_cnt: Vec<ListenReportStarAtlasSinger>,
    pub stat_date: String,
    pub total_singer_cnt: i64,
    pub uin: String,
}

/// 歌手星图月度点数.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportStarAtlasMonthPoint {
    pub cnt: i64,
    pub month: String,
}

/// 歌手星图曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarAtlasTrack {
    pub cover: String,
    pub name: String,
    pub singer_name: String,
    pub song_id: i64,
    pub song_mid: String,
}

/// `StarAtlasSvr/GetStarAtlasSingerDetail` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportStarAtlasSingerDetailResponse {
    pub avatar: String,
    pub beloved_desc: String,
    #[serde(deserialize_with = "null_as_default")]
    pub curve: Vec<ListenReportStarAtlasMonthPoint>,
    #[serde(deserialize_with = "null_as_default")]
    pub related_singers: Vec<ListenReportStarAtlasSinger>,
    pub singer_name: String,
    #[serde(deserialize_with = "null_as_default")]
    pub tracks: Vec<ListenReportStarAtlasTrack>,
    pub tracks_desc: String,
    pub uin: String,
}

// ---------------------------------------------------------------------------
// 歌词关键词 (`LyricKeywordSvr/GetLyricKeyword`)
// ---------------------------------------------------------------------------

/// 歌词关键词条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportLyricKeywordItem {
    pub art_image: String,
    pub english_word: String,
    pub hit_song_cnt: i64,
    pub magic_color: String,
    pub word: String,
}

/// 歌词关键词命中曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportLyricKeywordSong {
    pub album_id: i64,
    pub cover: String,
    pub lyric_line: String,
    pub singer_name: String,
    pub song_id: i64,
    pub song_mid: String,
    pub song_name: String,
}

/// `LyricKeywordSvr/GetLyricKeyword` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportLyricKeywordResponse {
    pub cur: ListenReportLyricKeywordItem,
    pub date: String,
    pub keyword_desc: String,
    #[serde(deserialize_with = "null_as_default")]
    pub other_keywords: Vec<ListenReportLyricKeywordItem>,
    pub reason: String,
    #[serde(deserialize_with = "null_as_default")]
    pub song_list: Vec<ListenReportLyricKeywordSong>,
    pub uin: String,
}

// ---------------------------------------------------------------------------
// 听歌时长 (`ListenReportTimeSrv/*`)
// ---------------------------------------------------------------------------

/// 时段听歌槽位.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportDurationSlot {
    pub available_count: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub hourly_listen_time: Vec<i64>,
    pub list_id: i64,
    pub listen_time: i64,
    pub listen_time_available: bool,
    /// 槽位曲目结构随版本变化, 保留原始 JSON.
    #[serde(deserialize_with = "null_as_default")]
    pub songs: Vec<Value>,
}

/// 听歌时长模块.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportDurationModule {
    #[serde(deserialize_with = "null_as_default")]
    pub duration_song_list: Vec<ListenReportDurationSlot>,
    pub scope_type: i64,
}

/// 听歌时长榜单曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimeSong {
    pub listen_cnt: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub track: Song,
}

/// 每日稳定性数据点.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimeDay {
    pub avg_diff: f64,
    pub high_bpm: i64,
    pub low_bpm: i64,
    pub stability_level: i64,
    pub top_listen_time: i64,
}

/// 时段内曲目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimePointSong {
    pub listen_seconds: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub track: Song,
}

/// 时段明细.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimePoint {
    pub list_id: i64,
    pub listen_time: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub songs: Vec<ListenReportListenTimePointSong>,
}

/// 单日听歌明细.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimeDayDetail {
    pub listen_seconds: i64,
    pub period_date: String,
    #[serde(deserialize_with = "null_as_default")]
    pub point_list: Vec<ListenReportListenTimePoint>,
}

/// 听歌时长顶部汇总.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimeTop {
    pub current_listen_time: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub data_list: Vec<ListenReportListenTimeDay>,
    pub diff_seconds: i64,
    pub diff_state: i64,
    pub high_bpm: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub listen_list: Vec<ListenReportListenTimeDayDetail>,
    pub low_bpm: i64,
    pub report_date: String,
    pub stability_level: i64,
    pub top_listen_time: i64,
}

/// `ListenReportTimeSrv/GetPageData` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportListenTimeResponse {
    pub duration_module: ListenReportDurationModule,
    pub err_code: i64,
    pub select_type: i64,
    #[serde(deserialize_with = "null_as_default")]
    pub song_list: Vec<ListenReportListenTimeSong>,
    pub top_module: ListenReportListenTimeTop,
}

/// 纳入统计的设备.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportIncludedDevice {
    pub device_type: i64,
    pub include_type: i64,
    pub name: String,
}

/// `ListenReportTimeSrv/GetIncludedDevices` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportIncludedDevicesResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub devices: Vec<ListenReportIncludedDevice>,
    pub err_code: i64,
}

// ---------------------------------------------------------------------------
// 音乐时刻 (`ListenReportMusicMomentSvr/*`)
// ---------------------------------------------------------------------------

/// 音乐时刻单日数据.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportMomentDay {
    pub date: String,
    #[serde(deserialize_with = "null_as_default")]
    pub scenes: Vec<ListenReportMomentScene>,
}

/// `ListenReportMusicMomentSvr/GetMusicMomentCardsByDate` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListenReportMomentCardsResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub days: Vec<ListenReportMomentDay>,
    pub has_more: bool,
    pub next_date: String,
}

/// `ListenReportMusicMomentSvr/GetPlayCurve` 响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListenReportPlayCurveResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub curve: Vec<ListenReportValuePoint>,
}
