# Kotoba（客户端）

Kotoba 是面向中文母语者的日语阅读 + 生词本 + 语法库 + 间隔复习应用。本仓库是 Expo（React Native + Expo Router）客户端，
支持 iOS、Android 和 Web。

- 服务器（C# .NET 10，Docker 部署在家里的 NAS 上）：<https://github.com/lcisconl/Kotoba-Server>
- 接口契约：服务器仓库的 [`docs/api.md`](https://github.com/lcisconl/Kotoba-Server/blob/main/docs/api.md)，`src/api/types.ts` 与它逐项对应，改接口时两边一起改。

## 运行

需要 Node.js 24 及 npm。

```bash
npm install
npx expo start
```

终端里会显示二维码和快捷键：

- **手机（Expo Go）**：在 iOS / Android 上安装 [Expo Go](https://expo.dev/go)，扫描二维码。手机和电脑需在同一局域网内。
  本项目只使用 Expo Go 自带的原生模块，无需自定义开发构建。
- **Web**：按 `w`，或运行 `npx expo start --web`，在浏览器打开 http://localhost:8081 。
- **模拟器**：按 `a`（Android 模拟器）或 `i`（iOS 模拟器，需 macOS）。

常用脚本：

| 命令 | 作用 |
|---|---|
| `npm run typecheck` | TypeScript 检查（`tsc --noEmit`，strict 模式） |
| `npm run export:web` | 导出静态 Web 版本到 `dist-web/` |

## 服务器地址

首次打开应用时在登录页填写服务器地址，例如 `http://192.168.1.10:8080`（NAS 的局域网 IP + 端口）。
可以省略 `http://`，末尾的 `/` 或 `/api` 会被自动去掉；客户端会请求 `<地址>/api/...`。

- 手机必须能访问这个地址（同一 Wi-Fi，或通过 VPN / 内网穿透）。
- 局域网服务器一般是 `http://`：Android 已允许明文流量（`usesCleartextTraffic`），iOS 已开启
  `NSAllowsLocalNetworking` / `NSAllowsArbitraryLoads`；iOS 首次连接时会请求“本地网络”权限，请允许。
- Web 版从浏览器直接请求服务器，服务器需要为 Web 页面所在的源开启 CORS
  （允许 `Authorization`、`Content-Type`、`X-Timezone` 请求头）。
- 地址保存在本机；退出登录后可在登录页修改。换成其他账号或服务器登录时，本地缓存会被清空。

## Web 与离线复习

复习数据离线优先，保存在本地 SQLite（expo-sqlite）。Web 上的 expo-sqlite 依赖 `SharedArrayBuffer`，
页面必须是跨源隔离的：

- 开发服务器已在 `metro.config.js` 中加上 `Cross-Origin-Opener-Policy: same-origin` 和
  `Cross-Origin-Embedder-Policy: credentialless`。
- 部署导出的 Web 版本时，静态服务器也要返回这两个响应头，并使用 HTTPS（或 localhost）。
- 不满足条件时（例如通过 `http://` 局域网地址访问 Web 版），应用会自动改用内存存储：复习照常进行，
  待同步的复习记录保存在 localStorage，单词和卡片在每次打开页面时重新从服务器完整同步。

## 目录结构

```
app/                Expo Router 路由（页面）
src/api/            接口类型（types.ts）、请求客户端（client.ts）、Query keys
src/auth/           令牌存储与刷新、设备信息
src/db/             本地数据库（SQLite + Web 内存回退）与复习队列
src/sync/           /sync 同步引擎、离线评分 submitReview
src/fsrs/           FSRS-6 调度（ts-fsrs 精确锁定 6.0.1，参数见服务器仓库 docs/api.md，与服务器 Kotoba.Srs 一致）
src/state/          会话 / 用户设置 / 本地偏好（zustand）
src/components/     通用组件（Ruby 注音、LevelBadge、Sheet 等）
src/features/       各功能模块（reading、grammar、image、audio、review …）
src/theme/          颜色与尺寸
src/i18n/zh.ts      界面文案（简体中文）
```

## 数据来源

JMdict / KANJIDIC2 / KRADFILE（© EDRDG，CC BY-SA 4.0）、Tomoshi（Y1Z，CC BY-SA 4.0）、
Wiktionary（经 kaikki.org，CC BY-SA / GFDL）、Tatoeba（CC BY 2.0 FR）、JLPT 词汇表（Jonathan Waller，CC BY，
经 yomitan-jlpt-vocab）、wordfreq（CC BY-SA 4.0）、Kanjium（CC BY-SA 4.0）、hanabira.org 语法（CC BY 4.0）、VOICEVOX（各角色使用条款）。
应用内“关于”页面列出完整信息。
