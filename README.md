# 桌面账号管理器 (DesktopAccountManager)

> 💡 **快速使用**：普通用户无需配置开发环境，直接前往右侧 **Releases** 页面下载 `setup.exe` 安装包即可使用。

一款面向 Windows 的**本地单机、离线加密**桌面账号管理器，基于 **Tauri v2 + Vue 3 + TypeScript + Rust + SQLCipher** 构建。所有敏感数据仅保存在本地加密数据库与内存中，不依赖任何云端服务器。

---

## 核心特性

- **三层本地加密防护**
  - 主密码经 **Argon2id** 派生主密钥，再通过 **HKDF-SHA256** 域分离出独立的数据库密钥（`db_key`）与字段加密密钥（`field_key`），所有密钥结构实现 `ZeroizeOnDrop` 内存清零。
  - 本地数据库使用 **SQLCipher**（256-bit 原始 Hex 密钥）全库加密，密码与 AI API Key 等高敏字段额外使用 **AES-256-GCM**（独立随机 Nonce）二次加密。
- **分类与账号管理**
  - 内置 10 个分类（AI、社交、邮箱、开发工具、金融、购物、娱乐、游戏、工作、其他），支持自定义分类（图标/10 色可选）与删除时批量迁移账号。
  - 列表接口严格禁止返回 `password_enc` 或明文密码；支持 200ms 防抖搜索、虚拟滚动、用户名脱敏显示、软删除回收站（30 天保留可恢复）以及 8~64 位随机密码生成器。
- **快捷操作与剪贴板安全**
  - 一键在默认浏览器打开网页（严格拦截 `file://`、`javascript:` 等非 `http/https` 高危协议）或无 shell 拼接启动本地桌面程序，并自动更新登录时间戳。
  - 复制密码不触发明文展示，默认 30 秒（10~120 秒可配）后后台校验 **SHA-256 指纹**：仅当剪贴板内容仍为该密码时才自动清空，绝不误清用户新复制的数据；锁屏或退出应用时立即触发指纹清理。
- **系统托盘与单实例锁**
  - 集成 `tauri-plugin-single-instance` 防止多开，支持关闭最小化到托盘、托盘状态提示、全局无操作自动锁定（1/5/15/30 分钟或从不）。
- **6 大 AI 平台额度同步与概览看板**
  - 统一 `AiUsageAdapter` 抽象，覆盖 **OpenAI、Claude、Gemini、DeepSeek、豆包、Muse**。
  - 全部 HTTP 请求均在 Rust 后端通过 `reqwest`（`rustls-tls` 证书校验、10 秒超时）发起，支持权限不足时优雅降级为 `unsupported`、历史快照留存与「AI 平台额度总览看板」。
- **安全备份与迁移**
  - 支持直接导出完整的 SQLCipher 加密数据库（`.db` + `.salt`），或导出使用独立备份密码（Argon2id + AES-256-GCM）加密的 `.ambackup` 迁移包，导入时支持「跳过重复」或「覆盖更新」。

---

## 技术栈架构

| 层级 | 技术选型 |
| --- | --- |
| 桌面容器 | Tauri v2 (`tray-icon`, `tauri-plugin-dialog`, `tauri-plugin-single-instance`) |
| 前端界面 | Vue 3 + TypeScript (严格模式) + Pinia + Naive UI + Vite 6 |
| 后端核心 | Rust (2021 Edition) + `rusqlite` (`bundled-sqlcipher-vendored-openssl`) |
| 密码学与安全 | `argon2` + `hkdf` + `aes-gcm` + `sha2` + `zeroize` + `arboard` |
| 网络请求 | `reqwest` (`rustls-tls`, `json`, 10s timeout) |

---

## 安装与使用指南

### 1. 安装使用
- 前往 Releases 下载 Windows 安装包（`.msi` 或 `.exe`）安装，或自行编译生成安装包。
- 首次启动时设置主密码（≥ 8 位），应用会在 `%APPDATA%\AccountManager\` 下创建 `vault.db` 与 `vault.db.salt`（亦可在创建或解锁时选择自定义目录）。

### 2. 常用快捷键
- `Ctrl + K`：快速聚焦中间账号搜索框
- `Esc`：清空当前搜索关键词
- `Ctrl + N`：打开新增账号抽屉

### 3. 备份与迁移建议
1. **同设备/跨设备原样恢复（推荐）**：在「设置 → 保险箱与备份」点击 **导出 `.db` 备份**，将会同时导出 `.db` 与 `.salt` 文件；在新设备上启动应用，点击「选择其他保险箱」并输入原主密码即可恢复。
2. **加密迁移导出（`.ambackup`）**：设置独立备份密码导出 `.ambackup` 文件；在目标保险箱中导入时输入该备份密码，并选择「跳过重复账号」或「覆盖更新重复账号」。

---

## Windows 本地开发环境搭建与编译

### 前置依赖
- Node.js 20+
- Rust (`stable-x86_64-pc-windows-msvc`)
- Visual Studio 2022 Build Tools（勾选 **使用 C++ 的桌面开发** / `VCTools` 与 Windows SDK）
- Strawberry Perl 与 NASM（用于编译 `bundled-sqlcipher-vendored-openssl`）

### 本地开发与测试
```powershell
# 1. 安装前端依赖与类型检查
npm.cmd install
npm.cmd run typecheck

# 2. 建议配置纯英文构建缓存目录（规避路径含非 ASCII 字符导致的 OpenSSL 构建异常）
$env:CARGO_TARGET_DIR = "D:\cargo-target-m1"

# 3. 运行 Rust 全套单元测试与安全审计测试
cd src-tauri
cargo test -- --nocapture
cd ..

# 4. 启动桌面开发窗口
npm.cmd run tauri dev
```

### 正式版打包
```powershell
$env:CARGO_TARGET_DIR = "D:\cargo-target-m1"
npm.cmd run tauri build
```
生成的 `.msi` 与 NSIS `.exe` 安装包位于 `$env:CARGO_TARGET_DIR\release\bundle\`。

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
