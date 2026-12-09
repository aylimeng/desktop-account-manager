import { invoke } from '@tauri-apps/api/core';
import { AppInvokeError, isAppErrorPayload } from '@/types/error';

export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err: unknown) {
    if (isAppErrorPayload(err)) {
      throw new AppInvokeError(err);
    }
    if (typeof err === 'string') {
      try {
        const parsed: unknown = JSON.parse(err);
        if (isAppErrorPayload(parsed)) {
          throw new AppInvokeError(parsed);
        }
      } catch {
        // fallback below
      }
      throw new AppInvokeError({
        code: 'INTERNAL_ERROR',
        message: err,
      });
    }
    throw new AppInvokeError({
      code: 'INTERNAL_ERROR',
      message: '调用后端服务失败，请查看日志目录。',
    });
  }
}
