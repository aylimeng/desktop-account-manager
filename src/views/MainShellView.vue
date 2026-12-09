<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import {
  NBadge,
  NButton,
  NCard,
  NDescriptions,
  NDescriptionsItem,
  NEmpty,
  NInput,
  NList,
  NListItem,
  NPopconfirm,
  NSelect,
  NSpace,
  NSpin,
  NTag,
  NText,
  NVirtualList,
  useMessage,
} from 'naive-ui';
import { aiConfigGet, aiSnapshotHistory, aiSyncAccount } from '@/api/ai';
import { maskUsername } from '@/constants/presets';
import { getErrorMessage } from '@/types/error';
import type {
  AccountItem,
  AccountSortBy,
  AiSyncConfigItem,
  AiUsageSnapshot,
  AppSettings,
  CategoryItem,
  SyncStatus,
} from '@/types/account';
import { useAccountStore, type NavFilter } from '@/stores/accountStore';
import { useVaultStore } from '@/stores/vaultStore';
import CategoryModal from '@/components/CategoryModal.vue';
import AccountFormDrawer from '@/components/AccountFormDrawer.vue';
import SettingsModal from '@/components/SettingsModal.vue';
import AiOverviewPanel from '@/components/AiOverviewPanel.vue';

const props = withDefaults(
  defineProps<{
    maskUsername?: boolean;
  }>(),
  { maskUsername: true },
);

const emit = defineEmits<{
  (e: 'settings-updated', settings: AppSettings): void;
}>();

const message = useMessage();
const vaultStore = useVaultStore();
const accountStore = useAccountStore();

const searchInputRef = ref<{ focus: () => void } | null>(null);
const localSearch = ref('');
let searchDebounceTimer: number | null = null;

const showCategoryModal = ref(false);
const editingCategory = ref<CategoryItem | null>(null);

const showAccountDrawer = ref(false);
const editingAccount = ref<AccountItem | null>(null);
const showSettingsModal = ref(false);
const aiOverviewRef = ref<{ loadOverview: () => Promise<void> } | null>(null);
const aiSnapshots = ref<AiUsageSnapshot[]>([]);
const aiConfig = ref<AiSyncConfigItem | null>(null);
const syncingSingle = ref(false);

watch(
  () => accountStore.selectedAccount,
  async (acc) => {
    if (!acc || !acc.isAi) {
      aiSnapshots.value = [];
      aiConfig.value = null;
      return;
    }
    try {
      const [hist, cfg] = await Promise.all([
        aiSnapshotHistory(acc.id),
        aiConfigGet(acc.id),
      ]);
      aiSnapshots.value = hist;
      aiConfig.value = cfg;
    } catch {
      aiSnapshots.value = [];
    }
  },
  { immediate: true },
);

function aiStatusTagType(status: SyncStatus): 'success' | 'default' | 'error' {
  if (status === 'success') return 'success';
  if (status === 'unsupported') return 'default';
  return 'error';
}

function aiStatusLabel(status: SyncStatus): string {
  if (status === 'success') return '正常';
  if (status === 'unsupported') return '不支持自动查询';
  return '异常';
}

async function handleSyncSingleAi(id: number): Promise<void> {
  syncingSingle.value = true;
  try {
    await aiSyncAccount(id);
    const [hist, cfg] = await Promise.all([aiSnapshotHistory(id), aiConfigGet(id)]);
    aiSnapshots.value = hist;
    aiConfig.value = cfg;
    await aiOverviewRef.value?.loadOverview();
    message.success('已完成额度同步');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    syncingSingle.value = false;
  }
}

async function handleRefreshAiOverview(): Promise<void> {
  if (accountStore.selectedAccount?.isAi) {
    aiSnapshots.value = await aiSnapshotHistory(accountStore.selectedAccount.id);
  }
}

const sortOptions: { label: string; value: AccountSortBy }[] = [
  { label: '默认（收藏 + 最近登录）', value: 'default' },
  { label: '平台名 A-Z', value: 'platform_name' },
  { label: '创建时间倒序', value: 'created_at' },
];

const isTrashMode = computed(() => accountStore.navFilter.type === 'trash');

const totalActiveCount = computed(() =>
  accountStore.categories.reduce((sum, c) => sum + c.accountCount, 0),
);

watch(localSearch, (val) => {
  if (searchDebounceTimer !== null) {
    window.clearTimeout(searchDebounceTimer);
  }
  searchDebounceTimer = window.setTimeout(() => {
    accountStore.searchQuery = val;
    void accountStore.loadAccounts();
  }, 200);
});

function handleKeydown(e: KeyboardEvent): void {
  if (e.ctrlKey && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    searchInputRef.value?.focus();
  } else if (e.ctrlKey && e.key.toLowerCase() === 'n') {
    e.preventDefault();
    openNewAccount();
  } else if (e.key === 'Escape' && localSearch.value) {
    localSearch.value = '';
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown);
  void accountStore.refreshAll();
});

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown);
  if (searchDebounceTimer !== null) {
    window.clearTimeout(searchDebounceTimer);
  }
  accountStore.clearRevealedPassword();
});

function isFilterActive(f: NavFilter): boolean {
  const cur = accountStore.navFilter;
  if (cur.type !== f.type) return false;
  if (cur.type === 'category' && f.type === 'category') {
    return cur.categoryId === f.categoryId;
  }
  return true;
}

function openNewCategory(): void {
  editingCategory.value = null;
  showCategoryModal.value = true;
}

function openEditCategory(cat: CategoryItem): void {
  editingCategory.value = cat;
  showCategoryModal.value = true;
}

function openNewAccount(): void {
  editingAccount.value = null;
  showAccountDrawer.value = true;
}

function openEditAccount(acc: AccountItem): void {
  editingAccount.value = acc;
  showAccountDrawer.value = true;
}

async function handleToggleReveal(id: number): Promise<void> {
  if (accountStore.revealedAccountId === id) {
    accountStore.clearRevealedPassword();
    return;
  }
  try {
    await accountStore.revealPassword(id);
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleCopyUsername(id: number): Promise<void> {
  try {
    await accountStore.copyUsername(id);
    message.success('账号已复制到剪贴板');
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleCopyPassword(id: number): Promise<void> {
  try {
    const ttl = await accountStore.copyPassword(id);
    message.success(`密码已复制到剪贴板，${ttl} 秒后自动指纹清理`);
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleOpenUrl(id: number): Promise<void> {
  try {
    await accountStore.openUrl(id);
    message.success('已在默认浏览器打开');
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleLaunchApp(id: number): Promise<void> {
  try {
    await accountStore.launchApp(id);
    message.success('已启动本地程序');
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

function handleSettingsSaved(s: AppSettings): void {
  emit('settings-updated', s);
}

async function handleDeleteAccount(id: number, permanent = false): Promise<void> {
  try {
    await accountStore.deleteAccountItem(id, permanent);
    message.success(permanent ? '账号已彻底删除' : '账号已移入回收站（保留 30 天）');
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleRestoreAccount(id: number): Promise<void> {
  try {
    await accountStore.restoreAccountItem(id);
    message.success('账号已从回收站恢复');
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleLock(): Promise<void> {
  accountStore.resetAll();
  await vaultStore.lockVault();
  message.info('保险箱已锁定');
}
</script>

<template>
  <div class="shell-layout">
    <!-- 左侧分类栏 -->
    <aside class="left-sidebar">
      <div class="sidebar-header">
        <div class="brand-title">桌面账号管理器</div>
        <NSpace :size="6">
          <NButton size="tiny" secondary @click="showSettingsModal = true">设置</NButton>
          <NButton size="tiny" secondary type="warning" @click="handleLock">锁定</NButton>
        </NSpace>
      </div>

      <div class="nav-section">
        <button
          type="button"
          class="nav-item"
          :class="{ active: isFilterActive({ type: 'all' }) }"
          @click="accountStore.setFilter({ type: 'all' })"
        >
          <span>全部账号</span>
          <NBadge :value="totalActiveCount" :max="999" type="info" />
        </button>
        <button
          type="button"
          class="nav-item"
          :class="{ active: isFilterActive({ type: 'favorite' }) }"
          @click="accountStore.setFilter({ type: 'favorite' })"
        >
          <span>收藏</span>
        </button>
        <button
          type="button"
          class="nav-item"
          :class="{ active: isFilterActive({ type: 'ai' }) }"
          @click="accountStore.setFilter({ type: 'ai' })"
        >
          <span>AI 账号</span>
        </button>
      </div>

      <div class="cat-header">
        <NText depth="3" style="font-size: 12px">分类</NText>
        <NButton size="tiny" text type="primary" @click="openNewCategory">+ 新建</NButton>
      </div>

      <div class="cat-list">
        <div
          v-for="cat in accountStore.categories"
          :key="cat.id"
          class="nav-item cat-row"
          :class="{ active: isFilterActive({ type: 'category', categoryId: cat.id }) }"
          @click="accountStore.setFilter({ type: 'category', categoryId: cat.id })"
        >
          <span class="cat-name-wrap">
            <span class="cat-dot" :style="{ backgroundColor: cat.color ?? '#64748B' }" />
            <span class="cat-name">{{ cat.name }}</span>
          </span>
          <span class="cat-actions">
            <NText depth="3" style="font-size: 12px">{{ cat.accountCount }}</NText>
            <NButton size="tiny" text @click.stop="openEditCategory(cat)">改</NButton>
          </span>
        </div>
      </div>

      <div class="sidebar-footer">
        <button
          type="button"
          class="nav-item"
          :class="{ active: isFilterActive({ type: 'trash' }) }"
          @click="accountStore.setFilter({ type: 'trash' })"
        >
          <span>回收站</span>
        </button>
      </div>
    </aside>

    <!-- 中间账号列表 -->
    <section class="middle-pane">
      <div class="list-toolbar">
        <NInput
          ref="searchInputRef"
          v-model:value="localSearch"
          clearable
          placeholder="搜索平台、用户名、备注、标签 (Ctrl+K)"
        />
        <NSpace justify="space-between" align="center" style="margin-top: 8px">
          <NSelect
            v-model:value="accountStore.sortBy"
            :options="sortOptions"
            size="small"
            style="width: 190px"
            @update:value="() => accountStore.loadAccounts()"
          />
          <NButton type="primary" size="small" :disabled="isTrashMode" @click="openNewAccount">
            + 新增 (Ctrl+N)
          </NButton>
        </NSpace>
      </div>

      <div class="list-body">
        <NSpin :show="accountStore.loading" style="height: 100%">
          <NEmpty
            v-if="!accountStore.loading && accountStore.accounts.length === 0"
            :description="isTrashMode ? '回收站暂无账号' : '暂无匹配账号，点击右上角新增'"
            style="margin-top: 64px"
          />
          <NVirtualList
            v-else
            style="height: 100%"
            :item-size="76"
            :items="accountStore.accounts"
          >
            <template #default="{ item }">
              <div
                class="account-row"
                :class="{ selected: accountStore.selectedId === item.id }"
                @click="accountStore.selectAccount(item.id)"
              >
                <div class="row-top">
                  <span class="row-title">
                    <span v-if="item.isFavorite" class="fav-star">★</span>
                    {{ item.platformName }}
                  </span>
                  <NTag size="tiny" :bordered="false" type="info">{{ item.categoryName }}</NTag>
                </div>
                <div class="row-sub">
                  <span>{{ props.maskUsername ? maskUsername(item.username) : item.username }}</span>
                  <span class="row-login">
                    {{ item.lastLoginAt ? item.lastLoginAt.slice(0, 10) : '尚未通过本应用打开' }}
                  </span>
                </div>
              </div>
            </template>
          </NVirtualList>
        </NSpin>
      </div>
    </section>

    <!-- 右侧详情与提示 -->
    <main class="right-pane">
      <AiOverviewPanel
        v-if="accountStore.navFilter.type === 'ai'"
        ref="aiOverviewRef"
        @synced="handleRefreshAiOverview"
      />
      <template v-if="accountStore.selectedAccount">
        <NCard :title="accountStore.selectedAccount.platformName" :bordered="false">
          <template #header-extra>
            <NSpace>
              <NButton
                v-if="!isTrashMode && accountStore.selectedAccount.url"
                size="small"
                type="primary"
                secondary
                @click="handleOpenUrl(accountStore.selectedAccount.id)"
              >
                打开网页
              </NButton>
              <NButton
                v-if="!isTrashMode && accountStore.selectedAccount.appPath"
                size="small"
                type="info"
                secondary
                @click="handleLaunchApp(accountStore.selectedAccount.id)"
              >
                启动程序
              </NButton>
              <NButton
                v-if="!isTrashMode"
                size="small"
                @click="openEditAccount(accountStore.selectedAccount)"
              >
                编辑
              </NButton>
              <NButton
                v-if="isTrashMode"
                size="small"
                type="primary"
                @click="handleRestoreAccount(accountStore.selectedAccount.id)"
              >
                恢复
              </NButton>
              <NPopconfirm
                @positive-click="handleDeleteAccount(accountStore.selectedAccount.id, isTrashMode)"
              >
                <template #trigger>
                  <NButton size="small" type="error" ghost>
                    {{ isTrashMode ? '彻底删除' : '删除' }}
                  </NButton>
                </template>
                {{ isTrashMode ? '确定彻底删除？此操作不可恢复。' : '确定移入回收站？（保留 30 天）' }}
              </NPopconfirm>
            </NSpace>
          </template>

          <NDescriptions :column="1" label-placement="left" bordered size="small">
            <NDescriptionsItem label="分类">
              <NTag size="small" :bordered="false">{{ accountStore.selectedAccount.categoryName }}</NTag>
              <NTag v-if="accountStore.selectedAccount.isAi" size="small" type="success" style="margin-left: 6px">
                AI 账号
              </NTag>
            </NDescriptionsItem>

            <NDescriptionsItem label="用户名">
              <NSpace align="center" justify="space-between">
                <span>{{ accountStore.selectedAccount.username }}</span>
                <NButton
                  size="tiny"
                  secondary
                  @click="handleCopyUsername(accountStore.selectedAccount.id)"
                >
                  复制账号
                </NButton>
              </NSpace>
            </NDescriptionsItem>

            <NDescriptionsItem label="密码">
              <NSpace align="center" justify="space-between">
                <span class="mono-text">
                  {{
                    accountStore.revealedAccountId === accountStore.selectedAccount.id &&
                    accountStore.revealedPassword !== null
                      ? accountStore.revealedPassword
                      : '••••••••••••'
                  }}
                </span>
                <NSpace :size="6" align="center">
                  <NTag v-if="accountStore.clipboardCountdown > 0" size="tiny" type="warning">
                    剪贴板 {{ accountStore.clipboardCountdown }}s 后清理
                  </NTag>
                  <NButton
                    size="tiny"
                    @click="handleToggleReveal(accountStore.selectedAccount.id)"
                  >
                    {{ accountStore.revealedAccountId === accountStore.selectedAccount.id ? '隐藏' : '👁 查看(10s)' }}
                  </NButton>
                  <NButton
                    size="tiny"
                    type="primary"
                    secondary
                    @click="handleCopyPassword(accountStore.selectedAccount.id)"
                  >
                    复制密码
                  </NButton>
                </NSpace>
              </NSpace>
            </NDescriptionsItem>

            <NDescriptionsItem label="网址">
              {{ accountStore.selectedAccount.url ?? '未填写' }}
            </NDescriptionsItem>

            <NDescriptionsItem label="桌面程序">
              {{ accountStore.selectedAccount.appPath ?? '未填写' }}
            </NDescriptionsItem>

            <NDescriptionsItem label="上次登录">
              {{ accountStore.selectedAccount.lastLoginAt ?? '尚未通过本应用打开' }}
            </NDescriptionsItem>

            <NDescriptionsItem label="标签">
              {{ accountStore.selectedAccount.tags ?? '无' }}
            </NDescriptionsItem>

            <NDescriptionsItem label="备注">
              {{ accountStore.selectedAccount.notes ?? '无' }}
            </NDescriptionsItem>
          </NDescriptions>
        </NCard>

        <NCard
          v-if="accountStore.selectedAccount.isAi"
          title="AI 额度快照与同步记录"
          size="small"
          style="margin-top: 16px"
        >
          <template #header-extra>
            <NSpace :size="8">
              <NButton
                v-if="accountStore.selectedAccount.url"
                size="tiny"
                secondary
                @click="handleOpenUrl(accountStore.selectedAccount.id)"
              >
                打开官方控制台
              </NButton>
              <NButton
                size="tiny"
                type="primary"
                :loading="syncingSingle"
                @click="handleSyncSingleAi(accountStore.selectedAccount.id)"
              >
                立即同步
              </NButton>
            </NSpace>
          </template>

          <NText v-if="aiConfig?.manualNote" depth="2" style="display: block; margin-bottom: 8px; font-size: 13px">
            手动额度备注：{{ aiConfig.manualNote }}
          </NText>

          <NEmpty v-if="aiSnapshots.length === 0" description="尚未执行同步，点击右上角「立即同步」" />

          <NList v-else size="small" bordered>
            <NListItem v-for="snap in aiSnapshots" :key="snap.id">
              <NSpace justify="space-between" align="center">
                <NSpace align="center" :size="8">
                  <NTag size="tiny" :type="aiStatusTagType(snap.syncStatus)">
                    {{ aiStatusLabel(snap.syncStatus) }}
                  </NTag>
                  <span v-if="snap.remainingAmount !== null" style="font-weight: 600">
                    剩余 {{ snap.remainingAmount.toFixed(2) }} {{ snap.unit ?? '' }}
                  </span>
                  <span v-else style="font-size: 12px; color: #64748b">
                    {{ snap.errorMessage ?? '不支持自动查询' }}
                  </span>
                </NSpace>
                <NText depth="3" style="font-size: 11px">
                  {{ snap.syncedAt.slice(0, 19).replace('T', ' ') }}
                </NText>
              </NSpace>
            </NListItem>
          </NList>
        </NCard>
      </template>

      <template v-else>
        <div class="empty-guide">
          <NCard title="快速使用提示" size="small" style="margin-bottom: 16px">
            <ul class="guide-list">
              <li>按 <kbd>Ctrl+K</kbd> 快速聚焦搜索框，按 <kbd>Esc</kbd> 清空搜索。</li>
              <li>按 <kbd>Ctrl+N</kbd> 快速新增账号，内置 8~64 位随机密码生成器。</li>
              <li>列表默认脱敏显示用户名，密码仅在点击「查看」后临时明文展示 10 秒。</li>
            </ul>
          </NCard>

          <NCard title="最近使用的账号（Top 5）" size="small">
            <NEmpty v-if="accountStore.recentAccounts.length === 0" description="暂无账号记录" />
            <NList v-else hoverable clickable>
              <NListItem
                v-for="acc in accountStore.recentAccounts"
                :key="acc.id"
                @click="accountStore.selectAccount(acc.id)"
              >
                <NSpace justify="space-between" align="center">
                  <span>{{ acc.platformName }}</span>
                  <NText depth="3" style="font-size: 12px">{{ maskUsername(acc.username) }}</NText>
                </NSpace>
              </NListItem>
            </NList>
          </NCard>
        </div>
      </template>
    </main>

    <CategoryModal v-model:show="showCategoryModal" :editing-category="editingCategory" />
    <AccountFormDrawer v-model:show="showAccountDrawer" :editing-account="editingAccount" />
    <SettingsModal v-model:show="showSettingsModal" @saved="handleSettingsSaved" />
  </div>
</template>

<style scoped>
.shell-layout {
  height: 100vh;
  display: grid;
  grid-template-columns: 220px 340px 1fr;
  background: #f8fafc;
  color: #0f172a;
}
.left-sidebar {
  display: flex;
  flex-direction: column;
  border-right: 1px solid #e2e8f0;
  background: #ffffff;
  padding: 12px;
  overflow: hidden;
}
.sidebar-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}
.brand-title {
  font-weight: 700;
  font-size: 14px;
}
.nav-section {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.nav-item {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 10px;
  border: none;
  border-radius: 6px;
  background: transparent;
  cursor: pointer;
  font-size: 13px;
  color: #334155;
  text-align: left;
}
.nav-item:hover {
  background: #f1f5f9;
}
.nav-item.active {
  background: #e0e7ff;
  color: #3730a3;
  font-weight: 600;
}
.cat-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin: 14px 4px 6px;
}
.cat-list {
  flex: 1;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.cat-name-wrap {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.cat-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}
.cat-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.cat-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}
.sidebar-footer {
  padding-top: 8px;
  border-top: 1px solid #e2e8f0;
}
.middle-pane {
  display: flex;
  flex-direction: column;
  border-right: 1px solid #e2e8f0;
  background: #ffffff;
  overflow: hidden;
}
.list-toolbar {
  padding: 12px;
  border-bottom: 1px solid #e2e8f0;
}
.list-body {
  flex: 1;
  overflow: hidden;
}
.account-row {
  padding: 12px 14px;
  border-bottom: 1px solid #f1f5f9;
  cursor: pointer;
}
.account-row:hover {
  background: #f8fafc;
}
.account-row.selected {
  background: #eff6ff;
}
.row-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.row-title {
  font-weight: 600;
  font-size: 14px;
}
.fav-star {
  color: #f59e0b;
  margin-right: 4px;
}
.row-sub {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  color: #64748b;
}
.row-login {
  font-size: 11px;
  color: #94a3b8;
}
.right-pane {
  padding: 16px;
  overflow-y: auto;
}
.empty-guide {
  max-width: 560px;
}
.guide-list {
  margin: 0;
  padding-left: 18px;
  line-height: 1.8;
  font-size: 13px;
  color: #475569;
}
.mono-text {
  font-family: Consolas, monospace;
}
</style>
