# Kotoba（原生客户端）

Kotoba 是面向中文母语者的日语阅读 + 生词本 + 语法库 + 间隔复习应用。本仓库是原生客户端：

- `core/`：Rust 共享核心（接口客户端、离线 SQLite、FSRS-6、同步、复习队列、阅读排版模型），用 UniFFI 导出
- `android/`：Kotlin + Jetpack Compose
- `ios/`：Swift + SwiftUI

架构见 [docs/architecture.md](docs/architecture.md)，接口契约见服务器仓库的 `docs/api.md`。
