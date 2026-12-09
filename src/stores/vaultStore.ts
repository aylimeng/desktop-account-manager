import { defineStore } from 'pinia';
import { ref } from 'vue';
import {
  apiVaultChangePassword,
  apiVaultCreate,
  apiVaultLock,
  apiVaultStatus,
  apiVaultUnlock,
} from '@/api/vault';
import type { VaultStatus } from '@/types/vault';

export const useVaultStore = defineStore('vault', () => {
  const initialized = ref<boolean>(false);
  const unlocked = ref<boolean>(false);
  const vaultPath = ref<string>('');
  const lastDeriveMs = ref<number | null>(null);
  const loading = ref<boolean>(false);
  const ready = ref<boolean>(false);

  function applyStatus(status: VaultStatus): void {
    initialized.value = status.initialized;
    unlocked.value = status.unlocked;
    vaultPath.value = status.vaultPath;
    if (typeof status.deriveElapsedMs === 'number') {
      lastDeriveMs.value = status.deriveElapsedMs;
    }
  }

  async function refreshStatus(): Promise<void> {
    loading.value = true;
    try {
      const status = await apiVaultStatus();
      applyStatus(status);
    } finally {
      loading.value = false;
      ready.value = true;
    }
  }

  async function createVault(
    masterPassword: string,
    customPath?: string,
  ): Promise<void> {
    loading.value = true;
    try {
      const status = await apiVaultCreate(masterPassword, customPath);
      applyStatus(status);
    } finally {
      loading.value = false;
    }
  }

  async function unlockVault(
    masterPassword: string,
    customPath?: string,
  ): Promise<void> {
    loading.value = true;
    try {
      const status = await apiVaultUnlock(masterPassword, customPath);
      applyStatus(status);
    } finally {
      loading.value = false;
    }
  }

  async function lockVault(): Promise<void> {
    loading.value = true;
    try {
      const status = await apiVaultLock();
      applyStatus(status);
    } finally {
      loading.value = false;
    }
  }

  async function changeMasterPassword(
    oldPassword: string,
    newPassword: string,
  ): Promise<void> {
    loading.value = true;
    try {
      await apiVaultChangePassword(oldPassword, newPassword);
    } finally {
      loading.value = false;
    }
  }

  return {
    initialized,
    unlocked,
    vaultPath,
    lastDeriveMs,
    loading,
    ready,
    refreshStatus,
    createVault,
    unlockVault,
    lockVault,
    changeMasterPassword,
  };
});
