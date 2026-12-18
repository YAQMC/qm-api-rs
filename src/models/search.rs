//! Search API 返回模型定义 (对应 Python 端 `models/search.py`).

use serde::{de::Error as _, Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;

use super::base::{Album, Singer, Song, SongList, MV};
use crate::jsonpath_model;

/// 搜索场景下的歌曲详尽模型.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SongSearch {
    #[serde(flatten)]
    pub base: Song,
    pub search_title: String,
    pub title_main: String,
    pub title_extra: String,
    pub fav_show: String,
    pub desc: String,
    pub desc_icon: String,
    pub hotness: Value,
    pub hotness_desc: String,
    pub vec_hotness: Vec<Value>,
    pub content: String,
    #[serde(alias = "newStatus")]
    pub new_status: i64,
    pub protect: i64,
    pub relatedword_group: Value,
    /// 搜索条目角标: 11 = 原唱 (官方客户端据此展示“原唱”标签).
    #[serde(default)]
    pub tag: i64,
}

/// 搜索场景下的专辑详尽模型.
#[derive(Debug, Clone, Default)]
pub struct AlbumSearch {
    pub base: Album,
    pub album_type: i64,
    pub award_label: String,
    pub desc_detail: Value,
    pub description: String,
    pub description2: String,
    pub hotness: Value,
    pub hotness_desc: String,
    pub label_new: Value,
    pub audio_play: RankingInfo,
    pub pic: String,
    pub pic_icon: String,
    pub singer: String,
    pub singer_list: Vec<Singer>,
    pub tag_list: Vec<String>,
    pub url: String,
}

impl<'de> Deserialize<'de> for AlbumSearch {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        let base = serde_json::from_value(raw.clone()).unwrap_or_default();
        let mut out = AlbumSearch {
            base,
            ..Default::default()
        };
        out.album_type = crate::jsonpath::extract_typed(&raw, "$.core_album_config.album_type");
        out.award_label = crate::jsonpath::extract_typed(&raw, "$.core_album_config.award_label");
        out.singer = crate::jsonpath::extract_typed(&raw, "$.singer");
        out.singer_list = crate::jsonpath::extract_typed(&raw, "$.singer_list");
        out.pic = crate::jsonpath::extract_typed(&raw, "$.pic");
        out.pic_icon = crate::jsonpath::extract_typed(&raw, "$.pic_icon");
        out.description = crate::jsonpath::extract_typed(&raw, "$.description");
        out.description2 = crate::jsonpath::extract_typed(&raw, "$.description2");
        out.desc_detail = crate::jsonpath::extract_typed(&raw, "$.desc_detail");
        out.hotness = crate::jsonpath::extract_typed(&raw, "$.hotness");
        out.hotness_desc = crate::jsonpath::extract_typed(&raw, "$.hotness_desc");
        out.label_new = crate::jsonpath::extract_typed(&raw, "$.label_new");
        out.audio_play = crate::jsonpath::extract_typed(&raw, "$.audio_play");
        out.tag_list = crate::jsonpath::extract_typed(&raw, "$.tag_list");
        out.url = crate::jsonpath::extract_typed(&raw, "$.url");
        Ok(out)
    }
}

/// 搜索专辑排行信息.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct RankingInfo {
    pub rank: String,
    pub toplist: String,
}

/// 搜索结果中的歌单摘要.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SongListSearch {
    #[serde(flatten)]
    pub base: SongList,
    pub nickname: String,
    pub dirtype: i64,
}

/// Typed playlist search page. Total is the upstream count, not the number of
/// usable rows on this page; malformed individual rows are skipped.
#[derive(Debug, Clone, Default)]
pub struct SonglistSearchPage {
    pub total: i64,
    pub items: Vec<SonglistSearchItem>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SonglistSearchItem {
    #[serde(rename = "dissid", deserialize_with = "search_string")]
    pub id: String,
    #[serde(rename = "dissname", deserialize_with = "search_string")]
    pub title: String,
    #[serde(rename = "nickname", deserialize_with = "search_string")]
    pub creator: String,
    #[serde(
        rename = "logo",
        alias = "picUrl",
        alias = "cover",
        deserialize_with = "search_string"
    )]
    pub artwork_url: String,
    #[serde(
        rename = "songnum",
        alias = "songNum",
        alias = "song_cnt",
        deserialize_with = "search_count"
    )]
    pub track_count: u32,
}

impl<'de> Deserialize<'de> for SonglistSearchPage {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Meta {
            sum: i64,
        }
        #[derive(Deserialize)]
        struct Body {
            #[serde(default)]
            item_songlist: Vec<Value>,
        }
        #[derive(Deserialize)]
        struct Wire {
            meta: Meta,
            body: Body,
        }
        let wire = Wire::deserialize(de)?;
        if wire.meta.sum < 0 {
            return Err(D::Error::custom("negative playlist search total"));
        }
        Ok(Self {
            total: wire.meta.sum,
            items: wire
                .body
                .item_songlist
                .into_iter()
                .filter_map(|entry| serde_json::from_value(entry).ok())
                .collect(),
        })
    }
}

fn search_string<'de, D: Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(de)? {
        Value::String(value) => value,
        Value::Number(value) => value.to_string(),
        _ => String::new(),
    })
}

fn search_count<'de, D: Deserializer<'de>>(de: D) -> Result<u32, D::Error> {
    Ok(match Value::deserialize(de)? {
        Value::Number(value) => value
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .unwrap_or_default(),
        Value::String(value) => value.parse().unwrap_or_default(),
        _ => 0,
    })
}

/// 搜索场景下的歌手模型.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SingerSearch {
    #[serde(flatten)]
    pub base: Singer,
    #[serde(alias = "singerPic")]
    pub pic: String,
    #[serde(alias = "songNum")]
    pub song_num: i64,
    #[serde(alias = "albumNum")]
    pub album_num: i64,
    #[serde(alias = "mvNum")]
    pub mv_num: i64,
    pub subtitle: String,
}

/// 搜索场景下的 MV 模型.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MvSearch {
    #[serde(flatten)]
    pub base: MV,
    #[serde(alias = "pic")]
    pub pic: String,
    #[serde(alias = "play_count")]
    pub play_count: i64,
    pub duration: i64,
    #[serde(alias = "publish_date")]
    pub publish_date: String,
    #[serde(
        alias = "singerid",
        deserialize_with = "crate::models::de::int_or_string"
    )]
    pub singer_id: i64,
    #[serde(alias = "singermid")]
    pub singer_mid: String,
    #[serde(alias = "singername")]
    pub singer_name: String,
}

/// 搜索筛选器选项.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SearchSelector {
    pub id: i64,
    pub name: String,
    pub r#type: i64,
}

jsonpath_model!(SearchByTypeResponse {
    searchid: "$.meta.searchid" => String,
    perpage: "$.meta.perpage" => i64,
    nextpage: "$.meta.nextpage" => i64,
    estimate_sum: "$.meta.estimate_sum" => i64,
    total_num: "$.meta.sum" => i64,
    song: "$.body.item_song" => Vec<SongSearch>,
    singer: "$.body.singer" => Vec<SingerSearch>,
    album: "$.body.item_album" => Vec<AlbumSearch>,
    songlist: "$.body.item_songlist" => Vec<SongListSearch>,
    user: "$.body.item_user" => Vec<Value>,
    audio_alum: "$.body.item_audio" => Vec<AlbumSearch>,
    mv: "$.body.item_mv" => Vec<MvSearch>,
    selectors: "$.body.multi_extern_info.selectors" => Vec<Vec<SearchSelector>>,
});

/// 综合搜索单分类结果容器.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GeneralSearchBody<T> {
    pub estimate_sum: i64,
    pub total_num: i64,
    pub items: Vec<T>,
    pub more_info: Value,
}

jsonpath_model!(GeneralSearchResponse {
    searchid: "$.meta.sid" => String,
    perpage: "$.meta.perpage" => i64,
    nextpage: "$.meta.nextpage" => i64,
    nextpage_start: "$.meta.nextpage_start" => Value,
    song: "$.body.item_song" => GeneralSearchBody<SongSearch>,
    singer: "$.body.singer" => GeneralSearchBody<SingerSearch>,
    mv: "$.body.item_mv" => GeneralSearchBody<MvSearch>,
    album: "$.body.item_album" => GeneralSearchBody<AlbumSearch>,
    songlist: "$.body.item_songlist" => GeneralSearchBody<SongListSearch>,
    audio: "$.body.item_audio" => GeneralSearchBody<AlbumSearch>,
    direct: "$.body.direct_result.direct_group" => Vec<Value>,
    related: "$.body.item_related" => GeneralSearchBody<RelatedSearchWord>,
});

/// 相关搜索词推荐.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RelatedSearchWord {
    #[serde(alias = "display_word")]
    pub display: String,
    #[serde(alias = "search_word")]
    pub search: String,
}

/// 快速搜索条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QuickSearchItem {
    pub docid: String,
    pub id: String,
    pub mid: String,
    pub name: String,
    pub singer: String,
    pub pic: String,
    pub vid: String,
}

/// 快速搜索分类.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QuickSearchCategory {
    pub count: i64,
    pub itemlist: Vec<QuickSearchItem>,
    pub name: String,
    pub order: i64,
    pub r#type: i64,
}

jsonpath_model!(QuickSearchResponse {
    song: "$.data.song" => QuickSearchCategory,
    singer: "$.data.singer" => QuickSearchCategory,
    album: "$.data.album" => QuickSearchCategory,
    mv: "$.data.mv" => QuickSearchCategory,
});

/// 热搜词条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Hotkey {
    pub hotkey_id: String,
    pub query: String,
    pub title: String,
    pub score: String,
    pub kind: i64,
    pub r#type: i64,
    pub source: i64,
    pub need_top: i64,
    pub subpos: i64,
    pub song_type: i64,
    pub direct_id: i64,
    pub jump_tab: String,
    pub jump_url: String,
    pub cover_pic_url: String,
    pub pic_url: String,
    pub description: String,
}

/// 热搜词列表响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HotkeyResponse {
    pub ret_code: i64,
    pub hotkey_time: String,
    pub track_list_id: String,
    pub vec_hotkey: Vec<Hotkey>,
    pub vec_reckey: Vec<Value>,
}

/// 搜索补全建议条目.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CompleteItem {
    pub hint: String,
    pub hint_hilight: String,
    pub docid: String,
    pub r#type: i64,
    pub res_type: String,
    pub score: f64,
    pub pre_search: bool,
    pub icon: String,
    pub icon_type: i64,
    pub jumptab: i64,
    pub jump_type: i64,
    pub jump_url: String,
    pub pic_url: String,
}

/// 搜索词补全响应.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CompleteResponse {
    pub items: Vec<CompleteItem>,
    pub total_num: i64,
    pub search_id: String,
    pub expire_time: i64,
    pub use_default_search: i64,
    pub debug_info: String,
    pub expid: String,
    pub history_items: Vec<Value>,
    pub vec_direct_items: Vec<Value>,
    pub vec_related_items: Vec<Value>,
}

/// 热搜业务榜 (`GetHotkeyAllBusinessForQQMusicMobile.business_en_cn[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HotkeyBusiness {
    #[serde(alias = "tabname_cn")]
    pub tab_cn: String,
    #[serde(alias = "tabname_en")]
    pub tab_en: String,
    #[serde(alias = "refresh_type")]
    pub refresh_type: i64,
}

/// 单条热搜词 (`map_business_hotkey.*.vec_hotkey[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BusinessHotkey {
    pub query: String,
    pub description: String,
    #[serde(alias = "hotkey_id")]
    pub hotkey_id: String,
    #[serde(alias = "jump_url")]
    pub jump_url: String,
    #[serde(alias = "pic_url")]
    pub pic_url: String,
    pub score: String,
    #[serde(alias = "search_ext")]
    pub search_ext: String,
    pub kind: i64,
    #[serde(alias = "need_top")]
    pub need_top: i64,
}

/// 单个业务榜 (`map_business_hotkey.<business>`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BusinessHotkeyGroup {
    #[serde(alias = "tabname_cn")]
    pub tab_cn: String,
    #[serde(alias = "tabname_en")]
    pub tab_en: String,
    #[serde(alias = "hotkey_time")]
    pub hotkey_time: String,
    #[serde(alias = "search_ext")]
    pub search_ext: String,
    #[serde(alias = "show_order")]
    pub show_order: i64,
    #[serde(alias = "vec_hotkey")]
    pub hotkeys: Vec<BusinessHotkey>,
}

/// 多榜热搜响应: 业务榜列表 + 按业务键索引的热搜词.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetHotkeyAllBusinessResponse {
    #[serde(alias = "business_en_cn")]
    pub businesses: Vec<HotkeyBusiness>,
    #[serde(alias = "map_business_hotkey")]
    pub by_business: HashMap<String, BusinessHotkeyGroup>,
    #[serde(alias = "ret_code", alias = "retcode")]
    pub ret_code: i64,
}

impl GetHotkeyAllBusinessResponse {
    /// 按业务键 (`hotkey` / `weibo` / `collect` / `tiktok` / `audiobook`) 取热搜词.
    pub fn hotkeys_of(&self, business: &str) -> &[BusinessHotkey] {
        self.by_business
            .get(business)
            .map(|group| group.hotkeys.as_slice())
            .unwrap_or(&[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn song_search_tracks_the_original_tag() {
        let response: SearchByTypeResponse = serde_json::from_value(json!({
            "body": {
                "item_song": [{
                    "mid": "SONG_MID",
                    "name": "起风了 (旧版)",
                    "title": "起风了 (旧版)",
                    "subtitle": "原曲：《ヤキモチ》—高桥优",
                    "tag": 11
                }]
            }
        }))
        .expect("search response should deserialize");

        assert_eq!(response.song.len(), 1);
        assert_eq!(response.song[0].tag, 11);
        assert_eq!(response.song[0].base.subtitle, "原曲：《ヤキモチ》—高桥优");
    }

    #[test]
    fn mv_search_accepts_string_identifiers() {
        let response: SearchByTypeResponse = serde_json::from_value(serde_json::json!({
            "meta": {
                "searchid": "fixture",
                "perpage": 5,
                "nextpage": 2,
                "sum": 1
            },
            "body": {
                "item_mv": [{
                    "id": "57370",
                    "vid": "fixture-vid",
                    "mvname": "Fixture MV",
                    "pic": "https://example.invalid/mv.jpg",
                    "duration": 240,
                    "publish_date": "2026-11-20",
                    "singerid": "6452",
                    "singermid": "fixture-singer",
                    "singername": "Fixture Artist"
                }]
            }
        }))
        .expect("MV search response should deserialize");

        assert_eq!(response.mv.len(), 1);
        assert_eq!(response.mv[0].base.id, 57370);
        assert_eq!(response.mv[0].singer_id, 6452);
        assert_eq!(response.mv[0].singer_name, "Fixture Artist");
    }

    #[test]
    fn hotkey_all_business_parses_every_board() {
        let response: GetHotkeyAllBusinessResponse = serde_json::from_value(json!({
            "ret_code": 0,
            "business_en_cn": [
                {"refresh_type": 0, "tabname_cn": "热门搜索", "tabname_en": "hotkey"},
                {"refresh_type": 0, "tabname_cn": "微博热搜", "tabname_en": "weibo"},
                {"refresh_type": 0, "tabname_cn": "抖音热搜", "tabname_en": "tiktok"}
            ],
            "map_business_hotkey": {
                "hotkey": {
                    "tabname_cn": "热门搜索",
                    "tabname_en": "hotkey",
                    "hotkey_time": "202612121621",
                    "search_ext": "{\"region_id\":4}",
                    "show_order": 1,
                    "vec_hotkey": [
                        {
                            "query": "慌啥子嘛",
                            "description": "本周飙升黑马",
                            "hotkey_id": "3.2.2.0:慌啥子嘛",
                            "jump_url": "",
                            "pic_url": "",
                            "score": "1046103",
                            "search_ext": "{\"region_id\":4,\"region_subid\":\"hotkey\"}",
                            "kind": 2,
                            "need_top": 1
                        }
                    ]
                },
                "weibo": {
                    "tabname_cn": "微博热搜",
                    "tabname_en": "weibo",
                    "vec_hotkey": []
                }
            }
        }))
        .expect("hotkey response should deserialize");

        assert_eq!(response.ret_code, 0);
        assert_eq!(response.businesses.len(), 3);
        assert_eq!(response.businesses[0].tab_en, "hotkey");
        assert_eq!(response.businesses[0].tab_cn, "热门搜索");

        let hot = response.hotkeys_of("hotkey");
        assert_eq!(hot.len(), 1);
        assert_eq!(hot[0].query, "慌啥子嘛");
        assert_eq!(hot[0].score, "1046103");
        assert_eq!(hot[0].need_top, 1);
        assert_eq!(
            response.by_business["hotkey"].hotkey_time,
            "202612121621".to_owned()
        );

        assert!(response.hotkeys_of("weibo").is_empty());
        assert!(response.hotkeys_of("audiobook").is_empty());
    }
}
