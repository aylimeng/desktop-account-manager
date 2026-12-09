export type ErrorCode =
  | 'VAULT_WRONG_PASSWORD'
  | 'VAULT_LOCKED'
  | 'VAULT_ALREADY_EXISTS'
  | 'VAULT_NOT_FOUND'
  | 'APP_PATH_NOT_FOUND'
  | 'APP_LAUNCH_FAILED'
  | 'URL_INVALID'
  | 'AI_CREDENTIAL_INVALID'
  | 'AI_SYNC_NETWORK'
  | 'AI_SYNC_API'
  | 'BACKUP_BAD_PASSWORD'
  | 'BACKUP_CORRUPT'
  | 'DATA_DECRYPT_FAILED'
  | 'VALIDATION_FAILED'
  | 'DATABASE_ERROR'
  | 'IO_ERROR'
  | 'INTERNAL_ERROR';

export interface AppErrorPayload {
  code: ErrorCode;
  message: string;
  detail?: string;
}

export class AppInvokeError extends Error {
  public readonly code: ErrorCode;
  public readonly detail?: string;

  constructor(payload: AppErrorPayload) {
    super(payload.message);
    this.name = 'AppInvokeError';
    this.code = payload.code;
    this.detail = payload.detail;
  }
}

export function isAppErrorPayload(value: unknown): value is AppErrorPayload {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const record = value as Record<string, unknown>;
  return typeof record.code === 'string' && typeof record.message === 'string';
}

export function getErrorMessage(err: unknown): string {
  if (err instanceof AppInvokeError) {
    return err.message;
  }
  if (isAppErrorPayload(err)) {
    return err.message;
  }
  if (err instanceof Error) {
    return err.message;
  }
  return typeof err === 'string' ? err : '操作失败，请稍后重试';
}
