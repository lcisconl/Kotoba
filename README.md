# Kotoba

Kotoba 是面向中文母语者的日语阅读 + 生词本 + 语法库 + 间隔复习应用。读一篇日语文章、点一下不认识的词就能查释义并加入词库，
阅读中遇到的语法会被自动标出；加入的单词和语法会按 FSRS-6 间隔复习，复习可以完全离线进行。
整本小说或游戏剧本也能导入，自动按章节拆成小节，一节一节读下去。

本仓库是 **原生客户端**：Rust 共享核心 + Android 原生界面（Kotlin / Jetpack Compose）。
服务器（C# .NET 10，Docker 部署在自己的 NAS 或服务器上）在 [lcisconl/Kotoba-Server](https://github.com/lcisconl/Kotoba-Server)。

| 阅读列表 | 阅读（注音 + 语法标记） | 查词 |
|:---:|:---:|:---:|
| <img src="docs/screenshots/reading.png" width="240" alt="阅读列表"> | <img src="docs/screenshots/reader.png" width="240" alt="阅读视图"> | <img src="docs/screenshots/word-sheet.png" width="240" alt="查词面板"> |
| **复习** | **词库** | **图片识别（OCR）** |
| <img src="docs/screenshots/review.png" width="240" alt="复习卡片"> | <img src="docs/screenshots/library.png" width="240" alt="词库"> | <img src="docs/screenshots/image-ocr.png" width="240" alt="图片识别"> |
| **导入作品（.txt）** | **章节目录** | **分节阅读** |
| <img src="docs/screenshots/work-import.png" width="240" alt="导入作品"> | <img src="docs/screenshots/work-toc.png" width="240" alt="章节目录"> | <img src="docs/screenshots/work-part.png" width="240" alt="分节阅读"> |

## 功能

- **导入**：粘贴文本、网页链接（服务器抓取正文）、拍照或相册图片（OCR，支持竖排和漫画模式，可裁剪、旋转）。
- **长篇作品**：整本小说或游戏剧本选 .txt 文件（最大 12 MB，UTF-8 / 带 BOM 的 UTF-16 / Shift_JIS）或直接粘贴导入，全文最多 200 万字；
  服务器按「第N章」、序章、終章、プロローグ、`#` 标题等行自动分章，长章再切成约 4000 字的小节，在后台逐节分析。
  目录按章节分组并标出上次读到的小节；阅读时可上一节 / 下一节翻页，每一节都记住读到的位置。
- **阅读**：分词后显示假名注音；生词按「我的水平」高亮，学习中的词标蓝；长按拆分复合词；文章难度（覆盖率、建议级别、N5–N1 分布）。
- **查词**：中文释义（JMdict / Tomoshi / Wiktionary，缺中文时可让 AI 生成）、汉字信息、Tatoeba 例句、VOICEVOX 发音（离线时用系统语音）。
  加入词库时自动保存所在句子作为例句。
- **语法**：826 个语法点（N5–N1），阅读时自动标出下划线；点开看意思、接续、说明和例句；「这句话的语法」可让本地 AI 解析整句。
- **复习**：单词（认读 / 回忆 / 听力）和语法（用法 / 填空）卡片，FSRS-6 调度，每日新卡上限按单词和语法分别计算；
  评分先写入本地数据库，联网后自动同步，可撤销上一张。
- **词库与统计**：按词性、等级、状态、标签、来源筛选；等级进度；每日复习量、记忆保持率、连续学习天数；导出 CSV / Anki 牌组。
- **账号**：邀请码注册、多设备登录管理；管理员可管理邀请码、用户、配额和任务。

## 安装

Android 8.0（API 26）及以上。在 [Releases](https://github.com/lcisconl/Kotoba/releases) 下载 `kotoba-vX.Y.Z.apk` 安装；
每次推送到 `main` 的 CI 也会生成调试版 APK（Actions 页面的 `kotoba-debug-apk` 附件）。

首次打开填写服务器地址（例如 `http://192.168.1.10:8080`），用管理员给的邀请码注册。服务器的部署方法见
[Kotoba-Server 的 README](https://github.com/lcisconl/Kotoba-Server#readme)。

iOS 版暂未开始（Rust 核心已经可以生成 Swift 绑定）。

## 项目结构

| 目录 | 内容 |
|---|---|
| `core/kotoba-core` | Rust 共享核心：接口客户端（自动刷新登录、错误映射）、离线 SQLite、FSRS-6（与 ts-fsrs 6.0.1 逐位一致）、同步引擎、复习队列与卡面、阅读排版模型（注音、语法下划线、UTF-16 偏移换算）、音频 / 图片 / 导出缓存。通过 UniFFI 导出为 `KotobaCore` 对象 |
| `core/uniffi-bindgen` | 生成 Kotlin（以及以后的 Swift）绑定 |
| `android/` | Kotlin + Jetpack Compose（Material 3）界面，构建时自动用 cargo-ndk 编译核心并生成绑定 |
| `docs/` | [架构](docs/architecture.md)、[FFI 接口说明](docs/ffi.md)、截图 |

界面只负责绘制和平台能力（Keystore 保存令牌、播放音频、相机 / 相册、分享）；所有业务逻辑都在 Rust 核心里，
接口契约以服务器仓库的 [`docs/api.md`](https://github.com/lcisconl/Kotoba-Server/blob/main/docs/api.md) 为准。

## 从源码构建

需要：Rust（stable）、JDK 21+、Android SDK（compileSdk 37）与 NDK `30.0.16248370`、`cargo install cargo-ndk`，
并设置 `ANDROID_HOME`、`ANDROID_NDK_HOME`。

```bash
# Rust 核心测试（离线，用 wiremock 模拟服务器）
cd core && cargo test

# 对着运行中的服务器跑端到端测试（管理员账号用来生成邀请码）
KOTOBA_LIVE_URL=http://127.0.0.1:18090 KOTOBA_LIVE_USER=admin KOTOBA_LIVE_PASSWORD=<管理员密码> \
  cargo test -p kotoba-core --test facade_live -- --ignored

# Android 调试版（编译 arm64-v8a 和 x86_64 两个 ABI，见 android/gradle.properties）
cd android && ./gradlew assembleDebug
```

模拟器里访问电脑上的服务器用 `http://10.0.2.2:<端口>`。

## 发布

推送 `v*` 标签（例如 `v0.2.0`）后，GitHub Actions 构建 release APK 并附加到对应的 Release（版本名取自标签）。

为了让新版本能直接覆盖安装旧版本，在仓库的 Actions secrets 里设置固定的签名密钥：
`KOTOBA_KEYSTORE_BASE64`（.jks / .p12 文件的 base64）、`KOTOBA_KEYSTORE_PASSWORD`、`KOTOBA_KEY_ALIAS`、`KOTOBA_KEY_PASSWORD`。
没有设置时 APK 用一次性的调试密钥签名，每次发布都需要先卸载旧版。

## 历史

这个仓库最初是 Expo（React Native）客户端，2026 年 12 月改写为现在的原生客户端；旧代码保留在 git 历史中。

## 数据来源

释义、汉字、例句、JLPT 等级、语法和语音分别来自 JMdict / KANJIDIC2 / KRADFILE（EDRDG）、Tomoshi、Wiktionary、Tatoeba、
JLPT 词汇表、wordfreq、Kanjium、hanabira.org 和 VOICEVOX，许可与署名见应用内「我的 → 关于 Kotoba」。
