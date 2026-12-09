import { invokeCommand } from '@/api/invoke';
import type { VaultStatus } from '@/types/vault';

export function apiVaultStatus(): Promise<VaultStatus> {
  return invokeCommand<VaultStatus>('vault_status');
}

export function apiVaultCreate(
  masterPassword: string,
  customPath?: string,
): Promise<VaultStatus> {
  return invokeCommand<VaultStatus>('vault_create', {
    masterPassword,
    customPath: customPath ?? null,
  });
}

export function apiVaultUnlock(
  masterPassword: string,
  customPath?: string,
): Promise<VaultStatus> {
  return invokeCommand<VaultStatus>('vault_unlock', {
    masterPassword,
    customPath: customPath ?? null,
  });
}

export function apiVaultLock(): Promise<VaultStatus> {
  return invokeCommand<VaultStatus>('vault_lock');
}

export function apiVaultChangePassword(
  oldPassword: string,
  newPassword: string,
): Promise<void> {
  return invokeCommand<void>('vault_change_password', {
    oldPassword,
    newPassword,
  });
}
