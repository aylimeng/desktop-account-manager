<script setup lang="ts">
import { computed } from 'vue';
import { NProgress, NSpace, NText } from 'naive-ui';

const props = defineProps<{
  password: string;
}>();

interface StrengthResult {
  score: number;
  label: string;
  status: 'error' | 'warning' | 'success';
}

const strength = computed<StrengthResult>(() => {
  const pwd = props.password;
  if (pwd.length === 0) {
    return { score: 0, label: '未输入', status: 'error' };
  }

  let points = 0;
  if (pwd.length >= 8) points += 25;
  if (pwd.length >= 12) points += 20;
  if (/[a-z]/.test(pwd)) points += 15;
  if (/[A-Z]/.test(pwd)) points += 15;
  if (/\d/.test(pwd)) points += 10;
  if (/[^A-Za-z0-9]/.test(pwd)) points += 15;

  if (points < 45) {
    return { score: Math.max(points, 20), label: '弱（建议至少 12 位并混合字符）', status: 'error' };
  }
  if (points < 75) {
    return { score: points, label: '中（可增加长度或符号）', status: 'warning' };
  }
  return { score: 100, label: '强', status: 'success' };
});
</script>

<template>
  <NSpace vertical :size="4" style="width: 100%">
    <NProgress
      type="line"
      :percentage="strength.score"
      :status="strength.status"
      :show-indicator="false"
      :height="6"
    />
    <NText depth="3" style="font-size: 12px">
      密码强度：{{ strength.label }}
    </NText>
  </NSpace>
</template>
