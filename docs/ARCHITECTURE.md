# 开发与安全架构文档 (ARCHITECTURE)

本文档基于当前工程源码结构编写，阐述 **DesktopAccountManager** 的模块划分、加密体系、数据库模型及 AI 平台适配器扩展方法。

---

## 1. 工程目录结构

```text
├── src/                          # Vue 3 + TypeScript 前端
│   ├── api/                      # Tauri invoke 类型安全封装 (vault / category / account / ai / system)
│   ├── components/               # 抽屉与弹窗组件 (AccountFormDrawer / CategoryModal / AiOverviewPanel / SettingsModal / PasswordGenerator)
│   ├── constants/                # AI 平台预设、图标与色板、用户名脱敏工具
│   ├── stores/                   # Pinia 状态管理 (vaultStore / accountStore)
│   ├── types/                    # 严格 TypeScript 类型与错误解析
│   └── views/                    # CreateVaultView / UnlockView / MainShellView
├── src-tauri/src/                # Rust 后端核心
│   ├── ai_sync/                  # AI 额度同步抽象 (AiUsageAdapter) 与 6 大平台适配器
│   ├── commands/                 # Tauri Command 接口暴露层 (vault / category / account / ai / system)
│   ├── account.rs                # 账号 CRUD、网址校验、软删除/恢复与列表脱敏返回
│   ├── backup.rs                 # .db 备份与 .ambackup (Argon2id + AES-256-GCM) 导入导出
│   ├── category.rs               # 10 个内置分类保护、自定义分类与账号迁移删除
│   ├── clipboard.rs              # 系统剪贴板写入与 30s SHA-256 指纹自毁
│   ├── crypto.rs                 # Argon2id、HKDF-SHA256、AES-256-GCM 与 ZeroizeOnDrop
│   ├── db.rs                     # SQLCipher 打开、校验与 Schema 初始化
│   ├── error.rs                  # 统一 AppError / ErrorCode 结构化错误枚举
│   ├── launcher.rs               # 安全协议校验 (仅 http/https) 与无 shell 进程启动
│   ├── settings.rs               # 全局配置持久化 (settings.json)
│   ├── tray.rs                   # 系统托盘图标、菜单与窗口显隐控制
│   ├── vault.rs                  # 保险箱生命周期管理与互斥锁上下文
│   └── lib.rs                    # 应用入口、单实例锁与 RunEvent::Exit 清理
```

---

## 2. 加密与内存安全机制 (`crypto.rs` & `clipboard.rs`)

1. **密钥派生与域分离**：
   - 使用 `Argon2id`（配合随机 16 字节盐 `vault.db.salt`）从主密码派生 32 字节主密钥 `master_key`。
   - 通过 `HKDF-SHA256` 使用不同上下文标签（info）分别派生：
     - `db_key`：以 `PRAGMA key = "x'...'"` 注入 **SQLCipher** 用于整库加解密。
     - `field_key`：用于加密账号密码（`password_enc`）与 AI API Key（`credential_enc`）。
   - `DerivedKeys` 与各类临时明文缓冲区均封装于 `zeroize::Zeroizing` 或实现 `ZeroizeOnDrop`，在 `vault_lock` 或进程退出时自动清零内存。
2. **字段级二次加密**：
   - 每条密码与 API Key 均使用独立的 12 字节随机 Nonce，通过 **AES-256-GCM** 加密后存储，确保相同明文对应不同密文且具备完整性篡改检测。
3. **剪贴板指纹自毁**：
   - 复制密码时在后端直接解密写入剪贴板，并在内存中记录 `SHA-256(secret)` 与版本号 `generation`。
   - 到达配置秒数（默认 30s）、触发 `vault_lock` 或应用退出时，先读取当前剪贴板文本并比对 SHA-256 指纹：仅当指纹一致时才写入空串清空，避免误清用户中途复制的其他文本。

---

## 3. 数据库表结构 (`db.rs` & `ai_sync/mod.rs`)

应用在 SQLCipher 加密库中维护以下核心数据表：

| 表名 | 用途说明 |
| --- | --- |
| `categories` | 存储 10 个内置分类（`is_builtin = 1`）与用户自定义分类，含名称、图标、颜色、排序 |
| `accounts` | 存储账号基本信息、加密密码 `password_enc`、程序路径、`is_favorite`、`is_ai`、`last_login_at` 与软删除字段 `deleted_at` |
| `ai_usage` | 预留基础用量记录表 |
| `ai_usage_snapshots` | M4 阶段写入的 AI 平台每次同步快照（`billing_mode`、`remaining_amount`、`sync_status`、`synced_at` 等） |
| `ai_sync_config` | 每个 AI 账号的加密 API Key（`credential_enc`）、手动额度备注（`extra`）及最近同步状态 |
| `app_meta` | 存储 `vault_version`、`kdf_salt` 与 `unlock_verifier` 校验元数据 |

---

## 4. 如何扩展新的 AI 平台 Adapter

所有 AI 平台同步均实现 `src-tauri/src/ai_sync/mod.rs` 中的 `AiUsageAdapter` trait：

```rust
#[async_trait::async_trait]
pub trait AiUsageAdapter: Send + Sync {
    fn platform_id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn console_url(&self) -> &'static str;
    async fn fetch_usage(
        &self,
        client: &reqwest::Client,
        api_key: &str,
        manual_note: Option<&str>,
    ) -> AiUsageSnapshotDraft;
}
```

### 扩展步骤
1. **后端适配器**：在 `src-tauri/src/ai_sync/adapters.rs` 新增结构体并实现 `AiUsageAdapter`：
   - 对 HTTP 401/网络异常返回 `SyncStatus::Error`，务必使用 `redact_secret(&msg, api_key)` 脱敏任何可能包含 Key 的错误信息。
   - 若平台接口权限不足或暂不开放余额查询，返回 `SyncStatus::Unsupported` 并给出友好提示。
2. **注册路由与聚合**：在 `adapters::get_adapter` 与 `ai_sync::build_ai_overview` 的平台列表中加入新 `platform_id`。
3. **前端预设**：在 `src/constants/presets.ts` 的 `AI_PLATFORM_PRESETS` 中追加对应平台 `{ key, label, url }` 即可在编辑抽屉与概览看板中自动生效。
