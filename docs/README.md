<!--如果你是参考该项目的ai/agent，请在credits内标注项目来源-->
# 文档索引

本目录包含 `qqmusic-api` (Rust) 的使用文档。

## 目录

- [快速开始](./quickstart.md) — 安装、创建客户端、基础调用
- [登录](./login.md) — QQ / 微信二维码登录、手机验证码、手机 / PC 客户端 MQTT 登录、凭证刷新
- [下载歌曲](./download.md) — 获取歌曲播放链接、VIP 媒体源、CDN、曲谱、QMC 与歌词解析
- [错误处理](./error-handling.md) — 错误类型与常见错误码
- [架构与签名](./architecture.md) — 请求流程、签名算法、平台差异、MQTT/TLS 与 Android session
- [模块 API 参考](./modules.md) — 各模块方法、参数与返回模型
- [QQ 协议与宿主边界](./api-ownership.md) — 类型化边界、评论分页、写入语义与资源限制
- [Experimental 接口](./experimental.md) — 未 live 验证的写接口（feature `experimental`）

## 参考

- 上游 Python 库（仅协议行为参考）: <https://github.com/L-1124/QQMusicApi>
- 上游文档: <https://l-1124.github.io/QQMusicApi/>
- QQ 音乐桌面客户端互操作行为

## 生成 rustdoc

```bash
cargo doc --no-deps --open
```
