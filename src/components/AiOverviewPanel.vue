<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { NButton, NCard, NEmpty, NGrid, NGridItem, NSpace, NTag, NText, useMessage } from 'naive-ui';
import { aiOverview, aiSyncAll } from '@/api/ai';
import { getErrorMessage } from '@/types/error';
import type { AiOverviewCard, SyncStatus } from '@/types/account';

const emit = defineEmits<{
  (e: 'synced'): void;
}>();

const message = useMessage();
const cards = ref<AiOverviewCard[]>([]);
const loading = ref(false);
const syncingAll = ref(false);

function statusTagType(status: SyncStatus): 'success' | 'default' | 'error' {
  if (status === 'success') return 'success';
  if (status === 'unsupported') return 'default';
  return 'error';
}

function statusLabel(status: SyncStatus): string {
  if (status === 'success') return '正常';
  if (status === 'unsupported') return '不支持自动查询';
  return '异常';
}

async function loadOverview(): Promise<void> {
  loading.value = true;
  try {
    cards.value = await aiOverview();
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    loading.value = false;
  }
}

async function handleSyncAll(): Promise<void> {
  syncingAll.value = true;
  try {
    const res = await aiSyncAll();
    message.success(`已完成 ${res.length} 个 AI 账号同步`);
    await loadOverview();
    emit('synced');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    syncingAll.value = false;
  }
}

onMounted(() => {
  void loadOverview();
});

defineExpose({ loadOverview });
</script>

<template>
  <NCard title="AI 平台额度总览看板" size="small" style="margin-bottom: 16px">
    <template #header-extra>
      <NButton size="small" type="primary" :loading="syncingAll" @click="handleSyncAll">
        全部同步
      </NButton>
    </template>

    <NEmpty
      v-if="!loading && cards.length === 0"
      description="暂无 AI 账号，新增或标记 AI 账号后即可在此查看聚合额度"
    />

    <NGrid v-else :cols="3" :x-gap="12" :y-gap="12">
      <NGridItem v-for="card in cards" :key="card.aiPlatform">
        <div class="overview-card">
          <NSpace justify="space-between" align="center">
            <span class="card-title">{{ card.label }} ({{ card.accountCount }})</span>
            <NTag size="tiny" :type="statusTagType(card.status)">
              {{ statusLabel(card.status) }}
            </NTag>
          </NSpace>

          <div class="card-balance">
            <template v-if="card.totalRemaining !== null">
              {{ card.totalRemaining.toFixed(2) }} {{ card.unit ?? '' }}
            </template>
            <template v-else>
              <NText depth="3" style="font-size: 13px">手动记录 / 控制台查看</NText>
            </template>
          </div>

          <NText depth="3" style="font-size: 11px; display: block; margin-top: 4px">
            最近同步：{{ card.latestSyncAt ? card.latestSyncAt.slice(0, 19).replace('T', ' ') : '尚未同步' }}
          </NText>
          <NText
            v-if="card.statusMessage"
            depth="3"
            style="font-size: 11px; display: block; margin-top: 2px"
          >
            {{ card.statusMessage }}
          </NText>
        </div>
      </NGridItem>
    </NGrid>
  </NCard>
</template>

<style scoped>
.overview-card {
  padding: 10px 12px;
  border: 1px solid #e2e8f0;
  border-radius: 8px;
  background: #f8fafc;
}
.card-title {
  font-weight: 600;
  font-size: 13px;
}
.card-balance {
  font-size: 18px;
  font-weight: 700;
  margin-top: 6px;
  color: #0f172a;
}
</style>
