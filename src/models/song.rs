//! Song API 返回模型定义 (对应 Python 端 `models/song.py`).

use serde::Deserialize;
use serde_json::Value;

use super::base::{Singer, Song, SongList, MV};
use crate::jsonpath_model;
use crate::models::de::null_as_default;

/// 批量歌曲查询响应.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct QuerySongResponse {
    #[serde(default)]
    pub tracks: Vec<Song>,
}

/// 单个文件授权结果.
#[derive(Clone, Deserialize, Default)]
pub struct UrlinfoItem {
    #[serde(rename = "songmid", default)]
    pub mid: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub purl: String,
    #[serde(default)]
    pub vkey: String,
    #[serde(default)]
    pub ekey: String,
    #[serde(default)]
    pub result: i64,
}

impl std::fmt::Debug for UrlinfoItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UrlinfoItem")
            .field("mid", &self.mid)
            .field("filename", &self.filename)
            .field("purl", &redact_media(&self.purl))
            .field("vkey", &redact_media(&self.vkey))
            .field("ekey", &redact_media(&self.ekey))
            .field("result", &self.result)
            .finish()
    }
}

fn redact_media(s: &str) -> &'static str {
    if s.is_empty() {
        ""
    } else {
        "[redacted]"
    }
}

/// 歌曲播放地址响应.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct GetSongUrlsResponse {
    #[serde(default)]
    pub expiration: i64,
    #[serde(default, alias = "midurlinfo")]
    pub data: Vec<UrlinfoItem>,
}

/// 歌曲详情内容项.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ContentItem {
    pub id: i64,
    pub value: String,
    pub show_type: i64,
    pub jumpurl: String,
}

jsonpath_model!(GetSongDetailResponse {
    company: "$.info.company.content" => default(Vec<ContentItem>),
    genre: "$.info.genre.content" => default(Vec<ContentItem>),
    intro: "$.info.intro.content" => default(Vec<ContentItem>),
    lan: "$.info.lan.content" => default(Vec<ContentItem>),
    pub_time: "$.info.pub_time.content" => default(Vec<ContentItem>),
    extras: "$.info.extras" => default(Value),
    track: "$.track_info" => strict(Song),
});

/// 相似歌曲推荐分组.
#[derive(Debug, Clone, Default)]
pub struct SimilarSongGroup {
    pub title_template: String,
    pub title_content: String,
    pub song: Vec<Song>,
}

impl<'de> Deserialize<'de> for SimilarSongGroup {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let raw = Value::deserialize(de)?;
        Ok(SimilarSongGroup {
            title_template: raw
                .get("title_template")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            title_content: raw
                .get("title_content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            song: crate::jsonpath::extract_typed::<Vec<Song>>(&raw, "$.songs[*].track"),
        })
    }
}

jsonpath_model!(GetSimilarSongResponse {
    tag: "$.songTagInfoList" => Vec<Value>,
    song: "$.vecSongNew" => Vec<SimilarSongGroup>,
});

/// 歌曲标签项.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SongLabel {
    pub id: i64,
    #[serde(alias = "tagTxt")]
    pub tag_txt: String,
    #[serde(alias = "tagIcon")]
    pub tag_icon: String,
    #[serde(alias = "tagUrl")]
    pub tag_url: String,
    #[serde(alias = "tagType")]
    pub tag_type: i64,
    pub species: i64,
}

/// 获取歌曲标签结果.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct GetSongLabelsResponse {
    #[serde(default)]
    pub labels: Vec<SongLabel>,
}

/// 歌曲关联歌单.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RelatedPlaylist {
    #[serde(default)]
    pub creator: String,
    #[serde(flatten)]
    pub base: SongList,
}

jsonpath_model!(GetRelatedSonglistResponse {
    has_more: "$.hasMore" => i64,
    songlist: "$.vecPlaylistNew[*].playlists[*]" => Vec<RelatedPlaylist>,
});

/// 歌曲关联 MV.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct RelatedMv {
    pub picurl: String,
    pub playcnt: i64,
    #[serde(default)]
    pub singers: Vec<Singer>,
    #[serde(flatten)]
    pub base: MV,
}

jsonpath_model!(GetRelatedMvResponse {
    has_more: "$.hasmore" => i64,
    mv: "$.list" => Vec<RelatedMv>,
});

jsonpath_model!(GetOtherVersionResponse {
    data: "$.versionList" => Vec<Song>,
});

/// 歌曲制作人项.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SongProducer {
    #[serde(alias = "Type")]
    pub r#type: i64,
    #[serde(alias = "Name")]
    pub name: String,
    #[serde(alias = "Icon")]
    pub icon: String,
    #[serde(alias = "Scheme")]
    pub scheme: String,
    #[serde(alias = "SingerMid")]
    pub singer_mid: String,
    #[serde(alias = "Follow")]
    pub follow: i64,
}

/// 歌曲制作人分组.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SongProducerGroup {
    #[serde(alias = "Title")]
    pub title: String,
    #[serde(alias = "Producers")]
    pub producers: Vec<SongProducer>,
    #[serde(alias = "Type")]
    pub r#type: i64,
}

jsonpath_model!(GetProducerResponse {
    data: "$.Lst" => Vec<SongProducerGroup>,
    reinforce_msg: "$.ReinforceMsg" => String,
});

/// 曲谱项.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SheetMusic {
    #[serde(alias = "scoreMID")]
    pub score_mid: String,
    #[serde(alias = "scoreName")]
    pub score_name: String,
    #[serde(alias = "picURLs", deserialize_with = "null_as_default")]
    pub pic_urls: Vec<String>,
    pub version: String,
    pub tonality: i64,
    #[serde(alias = "scoreType")]
    pub score_type: i64,
    #[serde(alias = "strScoreType")]
    pub score_type_text: String,
    pub uploader: String,
    #[serde(alias = "viewFrequency")]
    pub view_frequency: i64,
    pub tonality2: i64,
    pub author: String,
    pub composer: String,
    pub lyricist: String,
    pub singer: String,
    pub performer: String,
    #[serde(alias = "songMID")]
    pub song_mid: String,
    #[serde(alias = "subName")]
    pub sub_name: String,
    pub url: String,
    #[serde(alias = "albumURL")]
    pub album_url: String,
    #[serde(alias = "insType")]
    pub ins_type: i64,
    #[serde(alias = "strInsType")]
    pub ins_type_text: String,
    #[serde(alias = "coverURL")]
    pub cover_url: String,
    pub difficulty: String,
    #[serde(alias = "sheetFile")]
    pub sheet_file: String,
}

/// 曲谱来源类型.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetType {
    /// 用户上传.
    User = 0,
    /// 引擎 / AI 曲谱.
    EngineAi = 1,
    /// 虫虫钢琴.
    ChongChong = 2,
}

/// 曲谱响应.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct GetSheetResponse {
    #[serde(deserialize_with = "null_as_default")]
    pub result: Vec<SheetMusic>,
    #[serde(alias = "totalMap", default)]
    pub total_map: std::collections::HashMap<String, i64>,
}

/// 检查曲谱存在状态响应.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct HasSheetMusicResponse {
    #[serde(alias = "hasGuitar")]
    pub has_guitar: bool,
    #[serde(alias = "hasMore")]
    pub has_more: bool,
    #[serde(alias = "hasLDY")]
    pub has_ldy: bool,
    #[serde(alias = "hasQRCX")]
    pub has_qrcx: bool,
    #[serde(alias = "hasChongChong")]
    pub has_chong_chong: bool,
}

jsonpath_model!(GetFavNumResponse {
    numbers: "$.m_numbers" => std::collections::HashMap<String, i64>,
    show: "$.m_show" => std::collections::HashMap<String, String>,
});

/// CDN 调度节点信息.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct CdnDispatchSipInfo {
    pub cdn: String,
    pub quic: i64,
    pub ipstack: i64,
    pub quichost: String,
    #[serde(default, alias = "plaintextquic")]
    pub plaintext_quic: i64,
    #[serde(default, alias = "encryptquic")]
    pub encrypt_quic: i64,
}

/// 音频 CDN 调度响应.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct GetCdnDispatchResponse {
    pub retcode: i64,
    #[serde(default)]
    pub sip: Vec<String>,
    #[serde(default)]
    pub sipinfo: Vec<CdnDispatchSipInfo>,
    #[serde(alias = "keepalivefile")]
    pub test_file: String,
    pub expiration: i64,
    #[serde(alias = "refreshTime")]
    pub refresh_time: i64,
    #[serde(alias = "cacheTime")]
    pub cache_time: i64,
}

/// 歌曲百科作者分工 (`GetRelateInfo.authors[]`).
///
/// `author_type` 是服务端的职责码: 0 演唱 / 1 作曲 / 11 作词; 同一歌手可能占用多行.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RelateInfoAuthor {
    #[serde(alias = "authorID")]
    pub id: i64,
    #[serde(alias = "authorMid")]
    pub mid: String,
    #[serde(alias = "authorType")]
    pub author_type: i64,
    pub name: String,
    #[serde(alias = "transName")]
    pub trans_name: String,
}

/// 歌曲获奖条目 (`GetRelateInfo.awards[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RelateInfoAward {
    pub id: i64,
    pub name: String,
    pub url: String,
}

/// 歌曲百科 (`music.musichallSong.SongDetailSvr/GetRelateInfo`).
///
/// 比 `get_detail` 多出创作背景、获奖、唱片公司、曲风/语种文本与词曲编作者分工.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetRelateInfoResponse {
    pub title: String,
    #[serde(alias = "subTitle")]
    pub subtitle: String,
    pub desc: String,
    pub background: String,
    pub company: String,
    pub genre: String,
    #[serde(alias = "langType")]
    pub lang_type: String,
    #[serde(alias = "pubTime")]
    pub pub_time: String,
    pub epoch: String,
    #[serde(alias = "musicForm")]
    pub music_form: String,
    #[serde(alias = "musicalInstruments")]
    pub musical_instruments: Vec<String>,
    #[serde(alias = "trackTransName")]
    pub track_trans_name: String,
    pub show: i64,
    pub awards: Vec<RelateInfoAward>,
    pub authors: Vec<RelateInfoAuthor>,
}

impl GetRelateInfoResponse {
    /// 按服务端职责码筛出作者名 (0 演唱 / 1 作曲 / 11 作词), 去重保序.
    pub fn author_names(&self, author_type: i64) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for author in self.authors.iter().filter(|a| a.author_type == author_type) {
            if !author.name.is_empty() && !names.contains(&author.name) {
                names.push(author.name.clone());
            }
        }
        names
    }
}

/// 曲风标签 (`GetSongGenre.genres[]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SongGenre {
    pub id: i64,
    pub name: String,
    #[serde(alias = "from_type")]
    pub from_type: i64,
    #[serde(alias = "lp_url")]
    pub lp_url: String,
    pub scheme: String,
}

/// 曲风标签响应 (`music.recommend.TrackRelationServer/GetSongGenre`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetSongGenreResponse {
    pub genres: Vec<SongGenre>,
    pub abt: String,
}

/// 弹幕发送者.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BulletUser {
    pub nick: String,
    pub avatar: String,
    pub uin: i64,
    #[serde(alias = "isVip")]
    pub is_vip: i64,
    #[serde(alias = "vipLevel")]
    pub vip_level: i64,
    #[serde(alias = "isSuperVip")]
    pub is_super_vip: i64,
    #[serde(alias = "hasMedal")]
    pub has_medal: i64,
}

/// 弹幕气泡皮肤 (样式图, 可缺省).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct BulletBubble {
    pub pic: String,
    #[serde(alias = "picBig")]
    pub pic_big: String,
    #[serde(alias = "picSmall")]
    pub pic_small: String,
}

/// 单条弹幕 (`GetFeedBullets.normal[]`).
///
/// `offset` 是相对曲目开头的秒偏移, 可直接用于按播放进度排布.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Bullet {
    pub id: String,
    pub content: String,
    pub offset: i64,
    pub ts: i64,
    pub r#type: i64,
    #[serde(alias = "contentType")]
    pub content_type: i64,
    pub hot: i64,
    #[serde(alias = "isFav")]
    pub is_fav: i64,
    #[serde(alias = "isOper")]
    pub is_oper: i64,
    pub usr: BulletUser,
    pub bubble: BulletBubble,
}

/// 歌曲弹幕响应 (`music.bullet.BulletSrv/GetFeedBullets`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetFeedBulletsResponse {
    #[serde(alias = "subjectId")]
    pub subject_id: String,
    #[serde(alias = "subjectType")]
    pub subject_type: i64,
    #[serde(alias = "startTime")]
    pub start_time: i64,
    #[serde(alias = "endTime")]
    pub end_time: i64,
    pub total: i64,
    #[serde(alias = "hasMore")]
    pub has_more: i64,
    /// 请求的 `startTime` 已到达曲末时服务端会返回 `null`, 按空列表处理.
    #[serde(default, deserialize_with = "null_as_default")]
    pub normal: Vec<Bullet>,
    /// 付费弹幕分组, 未登录时通常为 `null`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub vip: Option<Vec<Bullet>>,
}

/// 弹幕累计互动数 (`music.bullet.BulletSrv/GetBulletsCnt`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct GetBulletsCountResponse {
    pub cnt: i64,
    #[serde(alias = "jumpurl")]
    pub jump_url: String,
    pub msg: String,
}

/// “正在听”里的听众.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListeningUser {
    pub avatar: String,
    #[serde(alias = "eUin")]
    pub e_uin: String,
    pub name: String,
}

/// “正在听”里的留言卡片, 常常只回空对象.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ListeningMessage {
    #[serde(alias = "mID")]
    pub id: String,
    #[serde(alias = "mType")]
    pub m_type: i64,
    pub title: String,
    pub message: String,
    pub user: ListeningUser,
}

/// 正在听入口响应 (`music.listening.ListeningSvr/QueryListeningEntrance`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct QueryListeningEntranceResponse {
    pub cnt: i64,
    #[serde(alias = "cntText")]
    pub cnt_text: String,
    #[serde(alias = "cntMessage")]
    pub cnt_message: String,
    #[serde(alias = "isValid")]
    pub is_valid: i64,
    pub message: ListeningMessage,
    pub users: Vec<ListeningUser>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clear_vkey_item_without_vkey_or_ekey_deserializes() {
        let item: UrlinfoItem = serde_json::from_value(json!({
            "songmid": "001abc",
            "filename": "M500001abc.mp3",
            "purl": "https://example.invalid/M500001abc.mp3",
            "result": 0,
        }))
        .expect("clear vkey item parses without vkey/ekey fields");
        assert_eq!(item.mid, "001abc");
        assert!(item.vkey.is_empty());
        assert!(item.ekey.is_empty());
        assert_eq!(item.result, 0);
    }

    #[test]
    fn relate_info_parses_authors_and_credits() {
        let response: GetRelateInfoResponse = serde_json::from_value(json!({
            "title": "晴天()",
            "subTitle": "()",
            "desc": "《晴天》是一首偏校园怀旧风的歌曲。",
            "background": "《晴天》的创作灵感主要来源于周杰伦对年轻人不主动追求爱情的观察。",
            "company": "杰威尔音乐有限公司",
            "genre": "POP流行",
            "langType": "国语",
            "pubTime": "2003-07-31 00:00:00",
            "show": 1,
            "awards": [{"id": 0, "name": "第十届全球华语音乐榜港台地区最佳歌曲奖（2003）", "url": ""}],
            "authors": [
                {"authorID": 4558, "authorMid": "0025NhlN2yWrP4", "authorType": 0, "name": "周杰伦", "transName": "Jay Chou"},
                {"authorID": 4558, "authorMid": "0025NhlN2yWrP4", "authorType": 1, "name": "周杰伦", "transName": "Jay Chou"},
                {"authorID": 10666779, "authorMid": "0001MSeK0tLpIT", "authorType": 11, "name": "林怡凤", "transName": ""}
            ]
        }))
        .expect("relate info should deserialize");

        assert_eq!(response.genre, "POP流行");
        assert_eq!(response.lang_type, "国语");
        assert_eq!(response.company, "杰威尔音乐有限公司");
        assert_eq!(response.awards.len(), 1);
        assert_eq!(response.author_names(0), vec!["周杰伦".to_owned()]);
        assert_eq!(response.author_names(1), vec!["周杰伦".to_owned()]);
        assert_eq!(response.author_names(11), vec!["林怡凤".to_owned()]);
        assert!(response.author_names(7).is_empty());
    }

    #[test]
    fn song_genre_parses_tags() {
        let response: GetSongGenreResponse = serde_json::from_value(json!({
            "abt": "",
            "genres": [
                {"from_type": 0, "id": 325, "lp_url": "qqmusic://qq.com/ui/similarSongs?p=...", "name": "Ballad Pop", "scheme": ""}
            ]
        }))
        .expect("genre response should deserialize");

        assert_eq!(response.genres.len(), 1);
        assert_eq!(response.genres[0].id, 325);
        assert_eq!(response.genres[0].name, "Ballad Pop");
        assert_eq!(response.genres[0].from_type, 0);
    }

    #[test]
    fn bullets_feed_parses_entries_and_paging() {
        let response: GetFeedBulletsResponse = serde_json::from_value(json!({
            "subjectId": "0039MnYb0qxYhV",
            "subjectType": 0,
            "startTime": 0,
            "endTime": 299,
            "total": 270,
            "hasMore": 1,
            "vip": null,
            "normal": [{
                "id": "68b0069558b24b9fa0835f6a",
                "content": "Tiffany,I love you",
                "offset": 12,
                "ts": 1756366486,
                "type": 0,
                "contentType": 0,
                "hot": 1,
                "isFav": 0,
                "isOper": 0,
                "usr": {"nick": "Vincent", "avatar": "https://example.invalid/a.jpg", "uin": 1152921505264614649i64, "isVip": 0, "vipLevel": 0, "isSuperVip": 0, "hasMedal": 0},
                "bubble": {"pic": "https://example.invalid/b.png", "picBig": "https://example.invalid/b-big.png", "picSmall": "https://example.invalid/b-small.png"}
            }]
        }))
        .expect("bullets response should deserialize");

        assert_eq!(response.total, 270);
        assert_eq!(response.has_more, 1);
        assert_eq!(response.end_time, 299);
        assert!(response.vip.is_none());
        assert_eq!(response.normal.len(), 1);
        let bullet = &response.normal[0];
        assert_eq!(bullet.offset, 12);
        assert_eq!(bullet.hot, 1);
        assert_eq!(bullet.usr.nick, "Vincent");
        assert_eq!(
            bullet.bubble.pic_small,
            "https://example.invalid/b-small.png"
        );
    }

    #[test]
    fn bullets_feed_accepts_null_windows_after_song_end() {
        let response: GetFeedBulletsResponse = serde_json::from_value(json!({
            "subjectId": "0039MnYb0qxYhV",
            "subjectType": 0,
            "startTime": 300,
            "endTime": 599,
            "total": 0,
            "hasMore": 1,
            "normal": null,
            "vip": null
        }))
        .expect("empty late bullets window should deserialize");

        assert!(response.normal.is_empty());
        assert!(response.vip.is_none());
        assert_eq!(response.total, 0);
    }

    #[test]
    fn bullets_count_reports_total_interactions() {
        let response: GetBulletsCountResponse = serde_json::from_value(json!({
            "cnt": 178074,
            "jumpurl": "http://y.qq.com/m/client/v5detail/song_gift_rank.html?_bid=362",
            "msg": ""
        }))
        .expect("bullets count should deserialize");

        assert_eq!(response.cnt, 178074);
        assert!(response.jump_url.contains("song_gift_rank"));
    }

    #[test]
    fn listening_entrance_parses_counter_message_and_users() {
        let response: QueryListeningEntranceResponse = serde_json::from_value(json!({
            "cnt": 20296,
            "cntText": "20296人在听",
            "cntMessage": "",
            "isValid": 1,
            "message": {
                "mID": "1!pWdY9ocguBtMb1cIuNWXP4",
                "mType": 10,
                "title": "雨落心间 刚刚说 ",
                "message": "我怎么看不见",
                "user": {"avatar": "https://example.invalid/u.jpg", "eUin": "oK6kowEAoK4z7Knq7KSqoevqoz**", "name": "雨落心间"}
            },
            "users": [
                {"avatar": "https://example.invalid/1.jpg", "eUin": "oK457iEsNeckNn**", "name": "不语"}
            ]
        }))
        .expect("listening entrance should deserialize");

        assert_eq!(response.cnt, 20296);
        assert_eq!(response.cnt_text, "20296人在听");
        assert_eq!(response.message.m_type, 10);
        assert_eq!(response.message.user.name, "雨落心间");
        assert_eq!(response.users.len(), 1);
        assert_eq!(response.users[0].e_uin, "oK457iEsNeckNn**");
    }

    #[test]
    fn listening_entrance_tolerates_empty_message_object() {
        let response: QueryListeningEntranceResponse = serde_json::from_value(json!({
            "cnt": 12,
            "isValid": 1,
            "message": {},
            "users": []
        }))
        .expect("empty message object should deserialize");

        assert_eq!(response.cnt, 12);
        assert!(response.message.title.is_empty());
        assert!(response.users.is_empty());
    }

    #[test]
    fn other_version_list_keeps_the_version_code() {
        let response: GetOtherVersionResponse = serde_json::from_value(json!({
            "versionList": [
                {"id": 97773, "mid": "0039MnYb0qxYhV", "name": "晴天", "title": "晴天", "version": 0},
                {"id": 123456, "mid": "002mid", "name": "晴天 (Live)", "title": "晴天 (Live)", "version": 3},
                {"id": 123457, "mid": "003mid", "name": "晴天 (女声独唱版)", "title": "晴天 (女声独唱版)", "version": "52"},
                {"id": 123458, "mid": "004mid", "name": "晴天 (温柔女声版)", "title": "晴天 (温柔女声版)"}
            ]
        }))
        .expect("version list should deserialize");

        assert_eq!(response.data.len(), 4);
        assert_eq!(response.data[0].version, 0);
        assert_eq!(response.data[1].version, 3);
        assert_eq!(response.data[2].version, 52, "数字字符串也接受");
        assert_eq!(response.data[3].version, 0, "缺字段回退 0");
        assert_eq!(response.data[1].title, "晴天 (Live)");
    }
}
