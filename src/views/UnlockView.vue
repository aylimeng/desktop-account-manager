<script setup lang="ts">
import { ref } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import {
  NAlert,
  NButton,
  NCard,
  NForm,
  NFormItem,
  NInput,
  NSpace,
  NText,
  useMessage,
} from 'naive-ui';
import { useVaultStore } from '@/stores/vaultStore';
import { AppInvokeError } from '@/types/error';

const vaultStore = useVaultStore();
const message = useMessage();

const password = ref<string>('');
const customVaultPath = ref<string>('');
const errorText = ref<string>('');

async function handleSelectOtherVault(): Promise<void> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: '选择保险箱数据库文件 (.db)',
    filters: [{ name: 'Vault Database', extensions: ['db'] }],
  });

  if (typeof selected === 'string' && selected.length > 0) {
    customVaultPath.value = selected;
    errorText.value = '';
  }
}

async function handleUnlock(): Promise<void> {
  errorText.value = '';
  if (password.value.length === 0) {
    errorText.value = '请输入主密码。';
    return;
  }

  try {
    await vaultStore.unlockVault(
      password.value,
      customVaultPath.value || undefined,
    );
    password.value = '';
    message.success('保险箱已解锁');
  } catch (err: unknown) {
    password.value = '';
    if (err instanceof AppInvokeError) {
      errorText.value = err.message;
    } else {
      errorText.value = '主密码不正确，请重试。';
    }
  }
}
</script>

<template>
  <div class="auth-wrapper">
    <NCard title="解锁账号保险箱" class="auth-card" :bordered="true">
      <NSpace vertical :size="16">
        <NForm label-placement="top" @submit.prevent="handleUnlock">
          <NFormItem label="主密码">
            <NInput
              v-model:value="password"
              type="password"
              show-password-on="click"
              placeholder="请输入主密码"
              :disabled="vaultStore.loading"
              autofocus
              @keyup.enter="handleUnlock"
            />
          </NFormItem>

          <NAlert v-if="errorText" type="error" :show-icon="true" style="margin-bottom: 12px">
            {{ errorText }}
          </NAlert>

          <NButton
            type="primary"
            block
            size="large"
            :loading="vaultStore.loading"
            @click="handleUnlock"
          >
            解锁
          </NButton>
        </NForm>

        <NSpace justify="space-between" align="center">
          <NText depth="3" style="font-size: 12px; max-width: 280px" ellipsis>
            当前文件：{{ customVaultPath || vaultStore.vaultPath }}
          </NText>
          <NButton text type="primary" size="small" @click="handleSelectOtherVault">
            选择其他保险箱
          </NButton>
        </NSpace>
      </NSpace>
    </NCard>
  </div>
</template>

<style scoped>
.auth-wrapper {
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background: #f5f7fa;
  padding: 24px;
}

.auth-card {
  width: 100%;
  max-width: 420px;
}
</style>
