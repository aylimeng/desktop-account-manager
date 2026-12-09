<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import {
  NConfigProvider,
  NMessageProvider,
  NSpin,
  dateZhCN,
  zhCN,
} from 'naive-ui';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { settingsGet } from '@/api/system';
import { useAccountStore } from '@/stores/accountStore';
import { useVaultStore } from '@/stores/vaultStore';
import type { AppSettings, AutoLockMinutes } from '@/types/account';
import CreateVaultView from '@/views/CreateVaultView.vue';
import UnlockView from '@/views/UnlockView.vue';
import MainShellView from '@/views/MainShellView.vue';

const vaultStore = useVaultStore();
const accountStore = useAccountStore();

const autoLockMinutes = ref<AutoLockMinutes>(5);
const maskUsernameInList = ref(true);
let lastActivityAt = Date.now();
let idleTimer: number | null = null;
let unlistenVaultLocked: UnlistenFn | null = null;
let unlistenClipboardCleared: UnlistenFn | null = null;

function markActivity(): void {
  lastActivityAt = Date.now();
}

async function loadSettings(): Promise<void> {
  try {
    const s = await settingsGet();
    autoLockMinutes.value = s.autoLockMinutes;
    maskUsernameInList.value = s.maskUsernameInList;
  } catch {
    // 使用默认值
  }
}

function handleSettingsUpdated(s: AppSettings): void {
  autoLockMinutes.value = s.autoLockMinutes;
  maskUsernameInList.value = s.maskUsernameInList;
  markActivity();
}

onMounted(async () => {
  void vaultStore.refreshStatus();
  void loadSettings();

  window.addEventListener('mousemove', markActivity);
  window.addEventListener('keydown', markActivity);
  window.addEventListener('mousedown', markActivity);
  window.addEventListener('wheel', markActivity);

  unlistenVaultLocked = await listen('vault-locked', () => {
    accountStore.resetAll();
    void vaultStore.refreshStatus();
  });

  unlistenClipboardCleared = await listen('clipboard-cleared', () => {
    accountStore.clearClipboardCountdown();
  });

  idleTimer = window.setInterval(() => {
    if (!vaultStore.unlocked || autoLockMinutes.value === 0) return;
    const elapsedMs = Date.now() - lastActivityAt;
    if (elapsedMs >= autoLockMinutes.value * 60_000) {
      accountStore.resetAll();
      void vaultStore.lockVault();
      lastActivityAt = Date.now();
    }
  }, 5000);
});

onUnmounted(() => {
  window.removeEventListener('mousemove', markActivity);
  window.removeEventListener('keydown', markActivity);
  window.removeEventListener('mousedown', markActivity);
  window.removeEventListener('wheel', markActivity);
  if (idleTimer !== null) window.clearInterval(idleTimer);
  if (unlistenVaultLocked) unlistenVaultLocked();
  if (unlistenClipboardCleared) unlistenClipboardCleared();
});
</script>

<template>
  <NConfigProvider :locale="zhCN" :date-locale="dateZhCN">
    <NMessageProvider>
      <div v-if="!vaultStore.ready" class="boot-loading">
        <NSpin size="large" description="正在检查本地保险箱..." />
      </div>
      <CreateVaultView v-else-if="!vaultStore.initialized" />
      <UnlockView v-else-if="!vaultStore.unlocked" />
      <MainShellView
        v-else
        :mask-username="maskUsernameInList"
        @settings-updated="handleSettingsUpdated"
      />
    </NMessageProvider>
  </NConfigProvider>
</template>

<style>
html,
body,
#app {
  margin: 0;
  padding: 0;
  height: 100%;
  font-family: 'Microsoft YaHei UI', 'Segoe UI', system-ui, sans-serif;
}

.boot-loading {
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
}
</style>
