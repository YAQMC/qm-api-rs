//! Recommend API 返回模型定义 (对应 Python 端 `models/recommend.py`).

use serde::Deserialize;
use serde_json::Value;

use super::base::{Song, SongList};
use super::discovery::{card_cover, scalar_id};
use crate::jsonpath_model;

/// Web playlist-square metadata. Wire aliases and nested artwork are decoded
/// here so hosts do not need to interpret `Playlist.basic`.
#[derive(Debug, Clone)]
pub struct WebRecommendedSonglist {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub cover_url: String,
    pub creator: String,
}

impl<'de> Deserialize<'de> for WebRecommendedSonglist {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        let id = ["tid", "dissid", "id"]
            .into_iter()
            .find_map(|key| {
                raw[key]
                    .as_i64()
                    .or_else(|| raw[key].as_str()?.parse().ok())
            })
            .filter(|id| *id > 0)
            .ok_or_else(|| {
                serde::de::Error::custom("recommended playlist requires a positive id")
            })?;
        let title = raw["dissname"]
            .as_str()
            .or_else(|| raw["title"].as_str())
            .ok_or_else(|| {
                serde::de::Error::custom("recommended playlist requires a text title")
            })?;
        Ok(Self {
            id,
            title: title.to_owned(),
            description: raw["desc"].as_str().unwrap_or_default().to_owned(),
            cover_url: super::discovery::card_cover(&raw),
            creator: raw["creator"]["nick"]
                .as_str()
                .or_else(|| raw["creator_nick"].as_str())
                .unwrap_or_default()
                .to_owned(),
        })
    }
}

/// 当前登录账号的“今日私享”歌单入口.
///
/// `songlist_id` 是账号相关的临时目录 ID；调用方应将其交给
/// [`crate::modules::SonglistApi`] 获取歌单详情，不应持久化为全局常量.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyRecommendationResponse {
    pub songlist_id: i64,
}

/// `get_radio_track` 参数.
///
/// `offset` 对应 wire 字段 `from`; 使用明确字段名避免调用方依赖原始 JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuessRecommendRequest {
    pub limit: u32,
    pub offset: u32,
    pub seed_song_ids: Vec<u64>,
}

impl Default for GuessRecommendRequest {
    fn default() -> Self {
        Self {
            limit: 5,
            offset: 0,
            seed_song_ids: Vec::new(),
        }
    }
}

/// `GetRadarSong` 参数.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadarRecommendRequest {
    pub page: u32,
    pub request_type: u32,
    pub favorite_song_ids: Vec<u64>,
    pub entrance_song_ids: Vec<u64>,
}

impl Default for RadarRecommendRequest {
    fn default() -> Self {
        Self {
            page: 1,
            request_type: 0,
            favorite_song_ids: Vec::new(),
            entrance_song_ids: Vec::new(),
        }
    }
}

/// 首页推荐楼层中的细分卡片分组.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RecommendNiche {
    pub id: i64,
    pub title_template: String,
    pub title_content: String,
    #[serde(alias = "v_card")]
    pub cards: Vec<Value>,
}

/// 首页推荐页中的单个楼层.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RecommendShelf {
    pub id: i64,
    pub title_template: String,
    pub title_content: String,
    pub more: Value,
    #[serde(alias = "v_niche")]
    pub niches: Vec<RecommendNiche>,
}

jsonpath_model!(RecommendFeedCardResponse {
    retcode: "$.retcode" => i64,
    msg: "$.msg" => String,
    prompt: "$.prompt" => String,
    d_num: "$.d_num" => i64,
    load_mark: "$.load_mark" => i64,
    shelves: "$.v_shelf" => Vec<RecommendShelf>,
});

/// 猜你喜欢响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GuessRecommendResponse {
    #[serde(alias = "tracks")]
    pub songs: Vec<Song>,
}

jsonpath_model!(RadarRecommendResponse {
    songs: "$.VecSongs[*].Track" => Vec<Song>,
    recommend_song_ids: "$.RecommendSongIds" => Vec<i64>,
    base_song_ids: "$.BaseSongIds" => Vec<i64>,
    has_more: "$.HasMore" => bool,
    toast: "$.Toast" => String,
    timestamp: "$.TimeStamp" => i64,
    video_cards: "$.VideoCards" => Value,
});

/// 推荐歌单列表中的单个歌单摘要.
#[derive(Debug, Clone, Default)]
pub struct RecommendSonglistItem {
    pub base: SongList,
    pub songnum: i64,
    pub listennum: i64,
    pub creator_nick: String,
}

impl<'de> Deserialize<'de> for RecommendSonglistItem {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        Ok(RecommendSonglistItem {
            base: serde_json::from_value(raw.clone()).unwrap_or_default(),
            songnum: crate::jsonpath::extract_typed(&raw, "$.song_cnt"),
            listennum: crate::jsonpath::extract_typed(&raw, "$.play_cnt"),
            creator_nick: crate::jsonpath::extract_typed(&raw, "$.creator.nick"),
        })
    }
}

jsonpath_model!(RecommendSonglistResponse {
    songlists: "$.List[*].Playlist.basic" => Vec<RecommendSonglistItem>,
    has_more: "$.HasMore" => bool,
    from_limit: "$.FromLimit" => i64,
    msg: "$.Msg" => String,
});

/// 推荐新歌页的标签项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RecommendNewSongTag {
    pub id: i64,
    pub tagid: i64,
    pub tag: String,
    pub link: String,
    pub from_type: i64,
}

/// 推荐新歌响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RecommendNewSongResponse {
    pub lanlist: Vec<Value>,
    pub lan: String,
    #[serde(alias = "songlist")]
    pub songs: Vec<Song>,
    pub ret_msg: String,
    pub r#type: i64,
    #[serde(alias = "songTagInfoList")]
    pub song_tags: Vec<RecommendNewSongTag>,
}

/// 手机端首页推荐模块中的单张卡片 (对应 `v_shelf[].v_niche[].v_card[]`).
#[derive(Debug, Clone, Default)]
pub struct HomeModuleCard {
    /// 卡片标识: 歌曲卡为数字 `songid`, 其余为歌单/活动 id.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub cover_url: String,
    /// 点击跳转类型 (`jumptype`).
    pub jump_type: i64,
    /// 业务子类型 (`subtype`).
    pub subtype: i64,
    /// 卡片类型 (`type`, 歌曲卡为 200).
    pub card_type: i64,
    /// 手机端下发的临时播放密钥 (`miscellany.tempVKey`).
    pub temp_vkey: String,
    /// 推荐位来源 (`miscellany.shelf_type`).
    pub shelf_type: String,
}

impl HomeModuleCard {
    /// 卡片指向的数字歌曲 id; 非歌曲卡 (或 id 非数字) 返回 `None`.
    pub fn song_id(&self) -> Option<i64> {
        self.id.trim().parse::<i64>().ok().filter(|id| *id > 0)
    }
}

impl<'de> Deserialize<'de> for HomeModuleCard {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        if !raw.is_object() {
            return Err(serde::de::Error::custom(
                "home module card must be an object",
            ));
        }
        let misc = &raw["miscellany"];
        Ok(Self {
            id: scalar_id(&raw["id"]),
            title: raw["title"].as_str().unwrap_or_default().to_owned(),
            subtitle: raw["subtitle"].as_str().unwrap_or_default().to_owned(),
            cover_url: card_cover(&raw),
            jump_type: raw["jumptype"].as_i64().unwrap_or_default(),
            subtype: raw["subtype"].as_i64().unwrap_or_default(),
            card_type: raw["type"].as_i64().unwrap_or_default(),
            temp_vkey: misc["tempVKey"]
                .as_str()
                .or_else(|| misc["tempvkey"].as_str())
                .unwrap_or_default()
                .to_owned(),
            shelf_type: misc["shelf_type"]
                .as_str()
                .or_else(|| misc["Shelf_type"].as_str())
                .unwrap_or_default()
                .to_owned(),
        })
    }
}

/// 首页单个推荐模块 (手机端 `refresh_info` 刷新结果).
#[derive(Debug, Clone, Default)]
pub struct HomeModule {
    /// shelf id, 与请求中的 `ShelfID` 一致 (如 `minister` 模块为 207).
    pub shelf_id: Option<i64>,
    /// 服务端为该楼层下发的模块 ID (`extra_info.moduleID`), 如
    /// `minister@5@liked_songs` / `minister@24@new_user_songs`.
    /// 手机端从不硬编码它, 始终用首页 feed 里的这个值去刷新/翻页.
    pub module_id: String,
    /// 服务端下发的标题模板, 通常含 `{String}` 占位符 (如
    /// `「{String}」，这是你的惊喜好歌✨`); 无占位符时即为固定文案.
    pub title_template: String,
    /// 服务端下发的标题内容 (`title_content`), 用于填充模板占位符,
    /// 登录态下常见为账号昵称或歌手/歌曲名.
    pub title: String,
    pub cards: Vec<HomeModuleCard>,
}

impl HomeModule {
    /// 按手机端逻辑拼出可直接展示的标题:
    /// `title_template.replaceFirst("{String}", title_content)`.
    ///
    /// 模板为空时退回 `title_content`; 两者都为空时返回 `None`.
    pub fn display_title(&self) -> Option<String> {
        let template = self.title_template.trim();
        let content = self.title.trim();
        if !template.is_empty() {
            return Some(template.replacen("{String}", content, 1));
        }
        (!content.is_empty()).then(|| content.to_owned())
    }
}

impl<'de> Deserialize<'de> for HomeModule {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        if !raw.is_object() {
            return Err(serde::de::Error::custom("home module must be an object"));
        }
        let cards = raw["v_niche"]
            .as_array()
            .map(|niches| {
                niches
                    .iter()
                    .filter_map(|niche| niche["v_card"].as_array())
                    .flatten()
                    .cloned()
                    .filter_map(|card| serde_json::from_value::<HomeModuleCard>(card).ok())
                    .collect()
            })
            .unwrap_or_default();
        let title = raw["title_content"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| raw["title_content"]["title"].as_str().map(str::to_owned))
            .or_else(|| raw["title"].as_str().map(str::to_owned))
            .unwrap_or_default();
        let title_template = raw["title_template"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_default();
        let module_id = raw["extra_info"]["moduleID"]
            .as_str()
            .or_else(|| raw["extra_info"]["moduleId"].as_str())
            .unwrap_or_default()
            .to_owned();
        Ok(Self {
            shelf_id: raw["id"].as_i64(),
            module_id,
            title_template,
            title,
            cards,
        })
    }
}

/// 手机端 `minister` 推荐模块的完整结果: 服务端下发的模块标题 + 已查询到的歌曲.
///
/// 该接口是账号级推荐, 并不基于某一首种子歌曲; 标题由服务端给出
/// (如 “大家都在听” / “Hi，终于等到你”), 宿主应优先展示它而不是自造文案.
#[derive(Debug, Clone, Default)]
pub struct MinisterRecommendations {
    /// 服务端下发的模块标题; 服务端未返回时为空串.
    pub title: String,
    pub songs: Vec<Song>,
    /// 首页第一排的入口卡 (百万收藏 / 歌手漫游 / 新歌推荐 …), 来自同一次 feed 响应.
    /// 只保留带真实歌单 id 的卡片; 游戏/活动入口已被过滤掉.
    pub shortcuts: Vec<HomeModuleCard>,
}

/// 自动续播候选 (`music.recommend.AutoPlayServer/GetAutoPlayList` 的 `vecSong[]`).
///
/// `track` 是完整曲目; `extra.trace` 等推荐埋点不进入模型.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AutoPlayItem {
    pub track: Song,
    /// 服务端下发的播放量文案, 例如 `2000w+`.
    #[serde(alias = "songColCnt")]
    pub song_col_cnt: String,
    /// 曲目标签; 服务端常回 `null`.
    pub tags: Option<Vec<String>>,
}

/// 自动续播响应: 按当前队列续推的候选曲目, 单次最多 50 首.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetAutoPlayListResponse {
    #[serde(alias = "ret_code", alias = "retcode")]
    pub ret_code: i64,
    pub msg: String,
    #[serde(alias = "vecSong")]
    pub vec_song: Vec<AutoPlayItem>,
}

impl GetAutoPlayListResponse {
    /// 取出候选曲目, 丢掉推荐埋点.
    pub fn songs(&self) -> Vec<Song> {
        self.vec_song
            .iter()
            .map(|item| item.track.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn autoplay_list_parses_tracks_and_play_counts() {
        let response: GetAutoPlayListResponse = serde_json::from_value(json!({
            "retcode": 0,
            "msg": "",
            "vecSong": [
                {
                    "songColCnt": "2000w+",
                    "tags": null,
                    "ext": null,
                    "extra": {"abt": "508_0", "trace": "ai_auto_rq"},
                    "track": {
                        "id": 718475,
                        "mid": "0027oMO61wWi55",
                        "name": "发如雪",
                        "title": "发如雪",
                        "subtitle": "",
                        "type": 1,
                        "interval": 299,
                        "singer": [{"id": 4558, "mid": "0025NhlN2yWrP4", "name": "周杰伦"}],
                        "album": {"id": 10839, "mid": "000MkMni19ClKG", "name": "十一月的萧邦"}
                    }
                },
                {
                    "songColCnt": "100w+",
                    "tags": ["治愈"],
                    "track": {"id": 2, "mid": "002mid", "name": "Second", "title": "Second"}
                }
            ]
        }))
        .expect("autoplay response should deserialize");

        assert_eq!(response.ret_code, 0);
        assert_eq!(response.vec_song.len(), 2);
        assert_eq!(response.vec_song[0].song_col_cnt, "2000w+");
        assert!(response.vec_song[0].tags.is_none());
        assert_eq!(
            response.vec_song[1].tags.as_deref(),
            Some(["治愈".to_owned()].as_slice())
        );

        let songs = response.songs();
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].mid, "0027oMO61wWi55");
        assert_eq!(songs[0].name, "发如雪");
        assert_eq!(songs[0].interval, 299);
    }

    #[test]
    fn autoplay_list_tolerates_empty_body() {
        let response: GetAutoPlayListResponse =
            serde_json::from_value(json!({})).expect("empty body should deserialize");
        assert_eq!(response.ret_code, 0);
        assert!(response.songs().is_empty());
    }
}
