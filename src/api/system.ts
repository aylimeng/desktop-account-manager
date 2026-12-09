import { invokeCommand } from './invoke';
import type {
  AppSettings,
  ClipboardStatus,
  ImportBackupResult,
  VaultInfo,
} from '@/types/account';

export function clipboardStatus(): Promise<ClipboardStatus> {
  return invokeCommand<ClipboardStatus>('clipboard_status');
}

export function clipboardClearNow(): Promise<boolean> {
  return invokeCommand<boolean>('clipboard_clear_now');
}

export function settingsGet(): Promise<AppSettings> {
  return invokeCommand<AppSettings>('settings_get');
}

export function settingsSave(input: AppSettings): Promise<AppSettings> {
  return invokeCommand<AppSettings>('settings_save', { input });
}

export function vaultInfo(): Promise<VaultInfo> {
  return invokeCommand<VaultInfo>('vault_info');
}

export function vaultOpenFolder(): Promise<void> {
  return invokeCommand<void>('vault_open_folder');
}

export function vaultMigratePath(targetDir: string): Promise<string> {
  return invokeCommand<string>('vault_migrate_path', { targetDir });
}

export function backupExportDb(destPath: string): Promise<void> {
  return invokeCommand<void>('backup_export_db', { destPath });
}

export function backupExportAmbackup(destPath: string, backupPassword: string): Promise<void> {
  return invokeCommand<void>('backup_export_ambackup', { destPath, backupPassword });
}

export function backupImportAmbackup(
  srcPath: string,
  backupPassword: string,
  overwriteDuplicates: boolean,
): Promise<ImportBackupResult> {
  return invokeCommand<ImportBackupResult>('backup_import_ambackup', {
    srcPath,
    backupPassword,
    overwriteDuplicates,
  });
}
