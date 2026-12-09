<script setup lang="ts">
import { ref } from 'vue';
import { NButton, NCheckbox, NInputNumber, NSpace, NText } from 'naive-ui';
import PasswordStrengthBar from './PasswordStrengthBar.vue';

const props = defineProps<{
  password: string;
}>();

const emit = defineEmits<{
  (e: 'generated', value: string): void;
}>();

const length = ref(16);
const useUpper = ref(true);
const useLower = ref(true);
const useDigits = ref(true);
const useSymbols = ref(true);

function generatePassword(): void {
  let charset = '';
  if (useUpper.value) charset += 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  if (useLower.value) charset += 'abcdefghijklmnopqrstuvwxyz';
  if (useDigits.value) charset += '0123456789';
  if (useSymbols.value) charset += '!@#$%^&*()-_=+[]{}|;:,.<>?';

  if (!charset) {
    charset = 'abcdefghijklmnopqrstuvwxyz0123456789';
  }

  const targetLen = Math.max(8, Math.min(64, length.value || 16));
  const array = new Uint32Array(targetLen);
  crypto.getRandomValues(array);

  let result = '';
  for (let i = 0; i < targetLen; i += 1) {
    result += charset[array[i] % charset.length];
  }
  emit('generated', result);
}
</script>

<template>
  <div class="pw-gen-box">
    <PasswordStrengthBar :password="props.password" />
    <NSpace align="center" justify="space-between" style="margin-top: 8px">
      <NSpace align="center" :size="8">
        <NText depth="3" style="font-size: 12px">长度</NText>
        <NInputNumber v-model:value="length" :min="8" :max="64" size="tiny" style="width: 82px" />
        <NCheckbox v-model:checked="useUpper" size="small">A-Z</NCheckbox>
        <NCheckbox v-model:checked="useLower" size="small">a-z</NCheckbox>
        <NCheckbox v-model:checked="useDigits" size="small">0-9</NCheckbox>
        <NCheckbox v-model:checked="useSymbols" size="small">符号</NCheckbox>
      </NSpace>
      <NButton size="tiny" type="primary" secondary @click="generatePassword">
        随机生成
      </NButton>
    </NSpace>
  </div>
</template>

<style scoped>
.pw-gen-box {
  width: 100%;
  padding: 8px 10px;
  background: #f8fafc;
  border: 1px solid #e2e8f0;
  border-radius: 8px;
}
</style>
