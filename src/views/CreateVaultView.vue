<script setup lang="ts">
import { ref } from 'vue';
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
import PasswordStrengthBar from '@/components/PasswordStrengthBar.vue';
import { useVaultStore } from '@/stores/vaultStore';
import { AppInvokeError } from '@/types/error';

const vaultStore = useVaultStore();
const message = useMessage();

const password = ref<string>('');
const confirmPassword = ref<string>('');
const errorText = ref<string>('');

async function handleCreate(): Promise<void> {
  errorText.value = '';

  if (password.value.length < 8) {
    errorText.value = '主密码长度至少需要 8 位，建议 12 位以上。';
    return;
  }
  if (password.value !== confirmPassword.value) {
    errorText.value = '两次输入的主密码不一致，请重新核对。';
    return;
  }

  try {
    await vaultStore.createVault(password.value);
    password.value = '';
    confirmPassword.value = '';
    message.success('保险箱已创建并解锁');
  } catch (err: unknown) {
    if (err instanceof AppInvokeError) {
      errorText.value = err.message;
    } else {
      errorText.value = '创建保险箱失败，请重试。';
    }
  }
}
</script>

<template>
  <div class="auth-wrapper">
    <NCard title="创建本地账号保险箱" class="auth-card" :bordered="true">
      <NSpace vertical :size="16">
        <NAlert type="warning" title="重要安全提示">
          主密码用于本地 Argon2id + SQLCipher + AES-256-GCM 加密。
          <strong>主密码丢失后数据不可恢复</strong>，请务必牢记并在录入账号后及时导出一份加密备份。
        </NAlert>

        <NForm label-placement="top" @submit.prevent="handleCreate">
          <NFormItem label="设置主密码（至少 8 位，建议 12 位以上）">
            <NInput
              v-model:value="password"
              type="password"
              show-password-on="click"
              placeholder="请输入高强度主密码"
              :disabled="vaultStore.loading"
              autofocus
            />
          </NFormItem>

          <NFormItem :show-label="false">
            <PasswordStrengthBar :password="password" />
          </NFormItem>

          <NFormItem label="再次确认主密码">
            <NInput
              v-model:value="confirmPassword"
              type="password"
              show-password-on="click"
              placeholder="请再次输入主密码"
              :disabled="vaultStore.loading"
              @keyup.enter="handleCreate"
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
            @click="handleCreate"
          >
            创建并进入保险箱
          </NButton>
        </NForm>

        <NText depth="3" style="font-size: 12px">
          默认存储路径：{{ vaultStore.vaultPath }}
        </NText>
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
  max-width: 460px;
}
</style>
