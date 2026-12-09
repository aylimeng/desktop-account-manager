use serde::Serialize;
use thiserror::Error;

/// 统一错误码（严格对应开发文档第 13 章）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    VaultWrongPassword,
    VaultLocked,
    VaultAlreadyExists,
    VaultNotFound,
    AppPathNotFound,
    AppLaunchFailed,
    UrlInvalid,
    AiCredentialInvalid,
    AiSyncNetwork,
    AiSyncApi,
    BackupBadPassword,
    BackupCorrupt,
    DataDecryptFailed,
    ValidationFailed,
    DatabaseError,
    IoError,
    InternalError,
}

/// 序列化给前端的结构化错误载荷
#[derive(Debug, Clone, Serialize)]
pub struct ErrorPayload {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// 后端统一错误枚举
#[derive(Debug, Error)]
pub enum AppError {
    #[error("主密码不正确，请重试。")]
    VaultWrongPassword,

    #[error("保险箱已锁定，请先解锁。")]
    VaultLocked,

    #[error("保险箱文件已存在，请直接解锁或选择其他路径。")]
    VaultAlreadyExists,

    #[error("未找到保险箱文件，请先创建或选择已有文件。")]
    VaultNotFound,

    #[error("程序路径不存在：{0}，请重新选择。")]
    AppPathNotFound(String),

    #[error("程序启动失败（系统原因），路径已保留，可稍后重试。")]
    AppLaunchFailed(String),

    #[error("网址格式不正确，请检查后保存。")]
    UrlInvalid,

    #[error("该平台凭证无效或无用量读取权限，已保留上次数据。")]
    AiCredentialInvalid,

    #[error("同步失败：网络不可达（{0}）。")]
    AiSyncNetwork(String),

    #[error("同步失败：平台接口返回错误（{0}）。")]
    AiSyncApi(String),

    #[error("备份密码不正确，无法导入。")]
    BackupBadPassword,

    #[error("备份文件已损坏，无法导入。")]
    BackupCorrupt,

    #[error("某条数据解密失败，可能已损坏。建议从备份恢复该条目。")]
    DataDecryptFailed,

    #[error("{0}")]
    ValidationFailed(String),

    #[error("数据库操作失败，请稍后重试。")]
    DatabaseError(String),

    #[error("文件读写失败，请检查目录权限。")]
    IoError(String),

    #[error("系统内部错误，请查看日志目录。")]
    InternalError(String),
}

impl AppError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::VaultWrongPassword => ErrorCode::VaultWrongPassword,
            Self::VaultLocked => ErrorCode::VaultLocked,
            Self::VaultAlreadyExists => ErrorCode::VaultAlreadyExists,
            Self::VaultNotFound => ErrorCode::VaultNotFound,
            Self::AppPathNotFound(_) => ErrorCode::AppPathNotFound,
            Self::AppLaunchFailed(_) => ErrorCode::AppLaunchFailed,
            Self::UrlInvalid => ErrorCode::UrlInvalid,
            Self::AiCredentialInvalid => ErrorCode::AiCredentialInvalid,
            Self::AiSyncNetwork(_) => ErrorCode::AiSyncNetwork,
            Self::AiSyncApi(_) => ErrorCode::AiSyncApi,
            Self::BackupBadPassword => ErrorCode::BackupBadPassword,
            Self::BackupCorrupt => ErrorCode::BackupCorrupt,
            Self::DataDecryptFailed => ErrorCode::DataDecryptFailed,
            Self::ValidationFailed(_) => ErrorCode::ValidationFailed,
            Self::DatabaseError(_) => ErrorCode::DatabaseError,
            Self::IoError(_) => ErrorCode::IoError,
            Self::InternalError(_) => ErrorCode::InternalError,
        }
    }

    pub fn safe_detail(&self) -> Option<String> {
        match self {
            Self::AppPathNotFound(p) => Some(p.clone()),
            Self::AppLaunchFailed(r) => Some(r.clone()),
            Self::AiSyncNetwork(r) => Some(r.clone()),
            Self::AiSyncApi(r) => Some(r.clone()),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let payload = ErrorPayload {
            code: self.code(),
            message: self.to_string(),
            detail: self.safe_detail(),
        };
        payload.serialize(serializer)
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        tracing::error!(error_kind = ?err.kind(), "IO error occurred");
        Self::IoError(err.kind().to_string())
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        tracing::error!(sqlite_err = %err, "Database error occurred");
        Self::DatabaseError("sqlite_operation_failed".to_string())
    }
}

impl From<AppError> for ErrorPayload {
    fn from(err: AppError) -> Self {
        Self {
            code: err.code(),
            message: err.to_string(),
            detail: err.safe_detail(),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
