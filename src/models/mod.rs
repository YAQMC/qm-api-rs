//! 模型模块.

pub mod album;
pub mod base;
pub mod comment;
pub mod device_playback;
pub mod discovery;
pub mod helper;
pub mod listen_report;
pub mod login;
pub mod lyric;
pub mod mv;
pub mod play_report;
pub mod private_message;
pub mod recommend;
pub mod request;
pub mod search;
pub mod singer;
pub mod song;
pub mod songlist;
pub mod sound_power;
pub mod top;
pub mod user;

pub use base::{Album, File, Pay, Singer, Song, SongList, MV};
pub use request::Credential;

/// 按提取策略反序列化 JSONPath 字段 (由 `jsonpath_model!` 内部使用).
#[doc(hidden)]
#[macro_export]
macro_rules! jsonpath_extract {
    (strict, $ty:ty, $v:expr, $p:expr) => {
        $crate::jsonpath::extract_strict::<$ty>($v, $p).map_err(::serde::de::Error::custom)?
    };
    (optional, $ty:ty, $v:expr, $p:expr) => {
        $crate::jsonpath::extract_optional::<$ty>($v, $p)
    };
    (default, $ty:ty, $v:expr, $p:expr) => {
        $crate::jsonpath::extract_typed::<$ty>($v, $p)
    };
}

/// 按提取策略推导字段类型 (由 `jsonpath_model!` 内部使用).
#[doc(hidden)]
#[macro_export]
macro_rules! jsonpath_field_ty {
    (optional, $ty:ty) => { Option<$ty> };
    (default, $ty:ty) => { $ty };
    (strict, $ty:ty) => { $ty };
}

/// 定义通过 JSONPath 提取字段的响应模型.
///
/// 每个字段声明 `JSONPath` 表达式与类型; 提取策略三选一:
/// - `field: expr => Ty`            —— lenient, 缺失时用默认值 (仅用于明确可容忍的字段);
/// - `field: expr => optional(Ty)`  —— 缺失时得到 `Option<Ty>` (字段类型即为 `Option<Ty>`);
/// - `field: expr => strict(Ty)`    —— 缺失/类型不符即反序列化报错 (暴露 schema drift).
#[macro_export]
macro_rules! jsonpath_model {
    ($name:ident { $( $(#[$meta:meta])* $field:ident: $path:expr => $ext:ident($ty:ty) ),* $(,)? }) => {
        #[derive(Debug, Clone, Default)]
        #[allow(non_snake_case)]
        pub struct $name {
            $( $(#[$meta])* pub $field: $crate::jsonpath_field_ty!($ext, $ty) ),*
        }
        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                de: D,
            ) -> ::std::result::Result<Self, D::Error> {
                let raw = <::serde_json::Value as ::serde::Deserialize>::deserialize(de)?;
                Ok($name {
                    $($field: $crate::jsonpath_extract!($ext, $ty, &raw, $path)),*
                })
            }
        }
    };
    ($name:ident { $( $(#[$meta:meta])* $field:ident: $path:expr => $ty:ty ),* $(,)? }) => {
        #[derive(Debug, Clone, Default)]
        #[allow(non_snake_case)]
        pub struct $name {
            $( $(#[$meta])* pub $field: $ty ),*
        }
        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                de: D,
            ) -> ::std::result::Result<Self, D::Error> {
                let raw = <::serde_json::Value as ::serde::Deserialize>::deserialize(de)?;
                Ok($name {
                    $($field: $crate::jsonpath_extract!(default, $ty, &raw, $path)),*
                })
            }
        }
    };
}

/// 为任意类型实现 `From<serde_json::Value>` 并返回默认值兜底.
pub fn from_value<T: serde::de::DeserializeOwned>(value: &serde_json::Value) -> Option<T> {
    if value.is_null() {
        None
    } else {
        serde_json::from_value(value.clone()).ok()
    }
}

/// 字段级反序列化辅助 (对应 Python 端 `models/_validator.py`).
pub mod de {
    use serde::de::Deserializer;
    use serde::Deserialize;
    use serde_json::Value;

    /// 将 `null` 规整为该类型的默认值 (如空列表 / 空字典 / 空字符串).
    pub fn null_as_default<'de, T, D>(de: D) -> Result<T, D::Error>
    where
        T: Deserialize<'de> + Default,
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(de)?;
        if value.is_null() {
            Ok(T::default())
        } else {
            T::deserialize(value).map_err(serde::de::Error::custom)
        }
    }

    /// 将 `null` 或 `0` 规整为空字符串 (对应 `NoneOrZeroToEmptyStr`).
    pub fn str_or_zero<'de, D>(de: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(de)?;
        match value {
            Value::Null => Ok(String::new()),
            Value::Number(n) => {
                if n.as_i64() == Some(0) || n.as_u64() == Some(0) {
                    Ok(String::new())
                } else {
                    Ok(n.to_string())
                }
            }
            other => Ok(other.as_str().unwrap_or("").to_string()),
        }
    }

    /// 将数字、数字字符串或 `null` 规整为 `i64`; 无法解析时回退 0.
    ///
    /// 版本号 / 类型码这类字段在不同端会同时以 `3` 和 `"3"` 出现,
    /// 直接声明 `i64` 会让整条响应反序列化失败, 故统一走这里.
    pub fn lenient_int<'de, D>(de: D) -> Result<i64, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(de)?;
        Ok(match value {
            Value::Null => 0,
            Value::Number(number) => number
                .as_i64()
                .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()))
                .or_else(|| number.as_f64().map(|value| value as i64))
                .unwrap_or(0),
            Value::String(text) => text.trim().parse::<i64>().unwrap_or(0),
            _ => 0,
        })
    }

    /// Deserialize an identifier supplied as either a JSON number or decimal string.
    pub fn int_or_string<'de, D>(de: D) -> Result<i64, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(de)?;
        match value {
            Value::Null => Ok(0),
            Value::Number(number) => number
                .as_i64()
                .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()))
                .ok_or_else(|| serde::de::Error::custom("integer identifier is out of range")),
            Value::String(text) => text
                .trim()
                .parse::<i64>()
                .map_err(|_| serde::de::Error::custom("invalid string integer identifier")),
            _ => Err(serde::de::Error::custom(
                "identifier must be a JSON number or decimal string",
            )),
        }
    }
}
