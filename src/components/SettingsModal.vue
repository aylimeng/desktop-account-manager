<script setup lang="ts">
import { ref, watch } from 'vue';
import {
  NButton,
  NDescriptions,
  NDescriptionsItem,
  NDivider,
  NForm,
  NFormItem,
  NInput,
  NInputNumber,
  NModal,
  NRadio,
  NRadioGroup,
  NSelect,
  NSpace,
  NSwitch,
  NTabPane,
  NTabs,
  NText,
  useMessage,
} from 'naive-ui';
import { open as openFileDialog, save as saveFileDialog } from '@tauri-apps/plugin-dialog';
import {
  backupExportAmbackup,
  backupExportDb,
  backupImportAmbackup,
  settingsGet,
  settingsSave,
  vaultInfo,
  vaultMigratePath,
  vaultOpenFolder,
} from '@/api/system';
import { getErrorMessage } from '@/types/error';
import type { AppSettings, AutoLockMinutes, VaultInfo } from '@/types/account';
import { useVaultStore } from '@/stores/vaultStore';
import { useAccountStore } from '@/stores/accountStore';

const props = defineProps<{
  show: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void;
  (e: 'saved', settings: AppSettings): void;
}>();

const message = useMessage();
const vaultStore = useVaultStore();
const accountStore = useAccountStore();

const closeToTray = ref(true);
const autoLockMinutes = ref<AutoLockMinutes>(5);
const clipboardClearSeconds = ref(30);
const maskUsernameInList = ref(true);
const savingSettings = ref(false);

const oldMasterPw = ref('');
const newMasterPw = ref('');
const confirmMasterPw = ref('');
const changingPw = ref(false);

const info = ref<VaultInfo | null>(null);
const backupPassword = ref('');
const importPassword = ref('');
const overwriteDuplicates = ref(false);
const busyBackup = ref(false);

const autoLockOptions: { label: string; value: AutoLockMinutes }[] = [
  { label: '1 分钟无操作自动锁定', value: 1 },
  { label: '5 分钟无操作自动锁定（默认）', value: 5 },
  { label: '15 分钟无操作自动锁定', value: 15 },
  { label: '30 分钟无操作自动锁定', value: 30 },
  { label: '从不自动锁定', value: 0 },
];

async function refreshVaultInfo(): Promise<void> {
  try {
    info.value = await vaultInfo();
  } catch {
    info.value = null;
  }
}

watch(
  () => props.show,
  async (visible) => {
    if (!visible) return;
    try {
      const [s] = await Promise.all([settingsGet(), refreshVaultInfo()]);
      closeToTray.value = s.closeToTray;
      autoLockMinutes.value = s.autoLockMinutes;
      clipboardClearSeconds.value = s.clipboardClearSeconds;
      maskUsernameInList.value = s.maskUsernameInList;
    } catch (err) {
      message.error(getErrorMessage(err));
    }
  },
);

async function handleSaveSettings(): Promise<void> {
  savingSettings.value = true;
  try {
    const saved = await settingsSave({
      closeToTray: closeToTray.value,
      autoLockMinutes: autoLockMinutes.value,
      clipboardClearSeconds: clipboardClearSeconds.value,
      maskUsernameInList: maskUsernameInList.value,
    });
    emit('saved', saved);
    message.success('设置已保存');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    savingSettings.value = false;
  }
}

async function handleChangeMasterPassword(): Promise<void> {
  if (!oldMasterPw.value || !newMasterPw.value) {
    message.warning('请输入旧密码与新密码');
    return;
  }
  if (newMasterPw.value !== confirmMasterPw.value) {
    message.warning('两次输入的新密码不一致');
    return;
  }
  changingPw.value = true;
  try {
    await vaultStore.changeMasterPassword(oldMasterPw.value, newMasterPw.value);
    oldMasterPw.value = '';
    newMasterPw.value = '';
    confirmMasterPw.value = '';
    message.success('主密码修改成功，数据库已重新加密');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    changingPw.value = false;
  }
}

async function handleOpenFolder(): Promise<void> {
  try {
    await vaultOpenFolder();
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleMigrateVault(): Promise<void> {
  const dir = await openFileDialog({ directory: true, multiple: false });
  if (typeof dir !== 'string') return;
  try {
    const newPath = await vaultMigratePath(dir);
    message.success(`保险箱已备份迁移至：${newPath}`);
  } catch (err) {
    message.error(getErrorMessage(err));
  }
}

async function handleExportDb(): Promise<void> {
  const today = new Date().toISOString().slice(0, 10).replace(/-/g, '');
  const dest = await saveFileDialog({
    defaultPath: `AccountManager_Backup_${today}.db`,
    filters: [{ name: 'SQLCipher 加密数据库', extensions: ['db'] }],
  });
  if (typeof dest !== 'string') return;
  busyBackup.value = true;
  try {
    await backupExportDb(dest);
    message.success('加密数据库备份已导出');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    busyBackup.value = false;
  }
}

async function handleExportAmbackup(): Promise<void> {
  if (backupPassword.value.trim().length < 4) {
    message.warning('请设置至少 4 位的备份密码');
    return;
  }
  const today = new Date().toISOString().slice(0, 10).replace(/-/g, '');
  const dest = await saveFileDialog({
    defaultPath: `AccountManager_Export_${today}.ambackup`,
    filters: [{ name: '加密迁移备份 (.ambackup)', extensions: ['ambackup'] }],
  });
  if (typeof dest !== 'string') return;
  busyBackup.value = true;
  try {
    await backupExportAmbackup(dest, backupPassword.value);
    backupPassword.value = '';
    message.success('加密迁移包 (.ambackup) 已导出');
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    busyBackup.value = false;
  }
}

async function handleImportAmbackup(): Promise<void> {
  if (!importPassword.value) {
    message.warning('请输入备份密码');
    return;
  }
  const src = await openFileDialog({
    multiple: false,
    filters: [{ name: '加密迁移备份 (.ambackup)', extensions: ['ambackup'] }],
  });
  if (typeof src !== 'string') return;
  busyBackup.value = true;
  try {
    const res = await backupImportAmbackup(src, importPassword.value, overwriteDuplicates.value);
    importPassword.value = '';
    await accountStore.refreshAll();
    await refreshVaultInfo();
    message.success(
      `导入完成：新增 ${res.importedCount} 条，更新 ${res.updatedCount} 条，跳过 ${res.skippedCount} 条`,
    );
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    busyBackup.value = false;
  }
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
</script>

<template>
  <NModal
    :show="props.show"
    preset="card"
    title="全局设置与安全策略中心"
    style="width: 600px"
    @update:show="(v) => emit('update:show', v)"
  >
    <NTabs type="line" animated>
      <NTabPane name="security" tab="安全设置">
        <NForm label-placement="top" size="small">
          <NFormItem label="无操作自动锁定时间">
            <NSelect v-model:value="autoLockMinutes" :options="autoLockOptions" />
          </NFormItem>
          <NFormItem label="剪贴板密码自动清理时间（10~120 秒）">
            <NInputNumber v-model:value="clipboardClearSeconds" :min="10" :max="120" style="width: 180px" />
          </NFormItem>
          <NButton type="primary" size="small" :loading="savingSettings" @click="handleSaveSettings">
            保存安全策略
          </NButton>
        </NForm>

        <NDivider>修改主密码</NDivider>
        <NForm label-placement="top" size="small">
          <NFormItem label="当前主密码">
            <NInput v-model:value="oldMasterPw" type="password" show-password-on="click" />
          </NFormItem>
          <NFormItem label="新主密码（≥ 8 位）">
            <NInput v-model:value="newMasterPw" type="password" show-password-on="click" />
          </NFormItem>
          <NFormItem label="确认新主密码">
            <NInput v-model:value="confirmMasterPw" type="password" show-password-on="click" />
          </NFormItem>
          <NButton type="warning" size="small" :loading="changingPw" @click="handleChangeMasterPassword">
            修改主密码并重加密
          </NButton>
        </NForm>
      </NTabPane>

      <NTabPane name="general" tab="常规与托盘">
        <NForm label-placement="top" size="small">
          <NFormItem label="关闭主窗口时行为">
            <NSpace align="center">
              <NSwitch v-model:value="closeToTray" />
              <NText depth="3" style="font-size: 12px">
                {{ closeToTray ? '最小化到系统托盘（推荐）' : '直接退出应用程序' }}
              </NText>
            </NSpace>
          </NFormItem>
          <NFormItem label="账号列表用户名脱敏显示">
            <NSpace align="center">
              <NSwitch v-model:value="maskUsernameInList" />
              <NText depth="3" style="font-size: 12px">
                {{ maskUsernameInList ? '开启（如 ab***@example.com）' : '关闭（列表显示完整用户名）' }}
              </NText>
            </NSpace>
          </NFormItem>
          <NButton type="primary" size="small" :loading="savingSettings" @click="handleSaveSettings">
            保存常规设置
          </NButton>
        </NForm>
      </NTabPane>

      <NTabPane name="vault" tab="保险箱与备份">
        <NDescriptions v-if="info" :column="1" label-placement="left" bordered size="small">
          <NDescriptionsItem label="数据库路径">{{ info.vaultPath }}</NDescriptionsItem>
          <NDescriptionsItem label="文件大小">{{ formatBytes(info.fileSizeBytes) }}</NDescriptionsItem>
          <NDescriptionsItem label="活跃账号总数">{{ info.accountCount }} 条</NDescriptionsItem>
        </NDescriptions>

        <NSpace style="margin-top: 10px">
          <NButton size="small" secondary @click="handleOpenFolder">打开所在文件夹</NButton>
          <NButton size="small" secondary @click="handleMigrateVault">迁移/另存到新目录</NButton>
        </NSpace>

        <NDivider>加密备份导出</NDivider>
        <NSpace vertical :size="10">
          <NSpace align="center" justify="space-between">
            <NText style="font-size: 13px">完整 SQLCipher 加密库（可直接跨设备解锁恢复）</NText>
            <NButton size="small" type="primary" :loading="busyBackup" @click="handleExportDb">
              导出 .db 备份
            </NButton>
          </NSpace>

          <NSpace align="center">
            <NInput
              v-model:value="backupPassword"
              type="password"
              show-password-on="click"
              placeholder="设置 .ambackup 独立备份密码"
              style="width: 260px"
              size="small"
            />
            <NButton size="small" type="info" :loading="busyBackup" @click="handleExportAmbackup">
              导出 .ambackup
            </NButton>
          </NSpace>
        </NSpace>

        <NDivider>加密迁移导入 (.ambackup)</NDivider>
        <NSpace vertical :size="8">
          <NRadioGroup v-model:value="overwriteDuplicates" size="small">
            <NSpace>
              <NRadio :value="false">跳过重复账号</NRadio>
              <NRadio :value="true">覆盖更新重复账号</NRadio>
            </NSpace>
          </NRadioGroup>
          <NSpace align="center">
            <NInput
              v-model:value="importPassword"
              type="password"
              show-password-on="click"
              placeholder="输入 .ambackup 备份密码"
              style="width: 260px"
              size="small"
            />
            <NButton size="small" type="warning" :loading="busyBackup" @click="handleImportAmbackup">
              选择文件并导入
            </NButton>
          </NSpace>
        </NSpace>
      </NTabPane>
    </NTabs>
  </NModal>
</template>
