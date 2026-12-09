<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  NButton,
  NDrawer,
  NDrawerContent,
  NForm,
  NFormItem,
  NInput,
  NSelect,
  NSpace,
  NSwitch,
  useMessage,
} from 'naive-ui';
import { open as openFileDialog } from '@tauri-apps/plugin-dialog';
import { aiConfigGet, aiConfigSave } from '@/api/ai';
import { AI_PLATFORM_PRESETS } from '@/constants/presets';
import { getErrorMessage } from '@/types/error';
import type { AccountItem } from '@/types/account';
import { useAccountStore } from '@/stores/accountStore';
import PasswordGenerator from './PasswordGenerator.vue';

const props = defineProps<{
  show: boolean;
  editingAccount: AccountItem | null;
}>();

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void;
}>();

const message = useMessage();
const accountStore = useAccountStore();

const categoryId = ref<number | null>(null);
const platformName = ref('');
const url = ref('');
const username = ref('');
const password = ref('');
const appPath = ref('');
const notes = ref('');
const tags = ref('');
const isFavorite = ref(false);
const isAi = ref(false);
const aiPlatform = ref<string | null>(null);
const apiKey = ref('');
const hasSavedApiKey = ref(false);
const manualNote = ref('');
const saving = ref(false);

const categoryOptions = computed(() =>
  accountStore.categories.map((c) => ({ label: c.name, value: c.id })),
);

const aiPresetOptions = AI_PLATFORM_PRESETS.map((p) => ({
  label: p.label,
  value: p.key,
}));

watch(
  () => props.show,
  async (visible) => {
    if (!visible) return;
    if (props.editingAccount) {
      categoryId.value = props.editingAccount.categoryId;
      platformName.value = props.editingAccount.platformName;
      url.value = props.editingAccount.url ?? '';
      username.value = props.editingAccount.username;
      password.value = '';
      appPath.value = props.editingAccount.appPath ?? '';
      notes.value = props.editingAccount.notes ?? '';
      tags.value = props.editingAccount.tags ?? '';
      isFavorite.value = props.editingAccount.isFavorite;
      isAi.value = props.editingAccount.isAi;
      aiPlatform.value = props.editingAccount.aiPlatform;
      apiKey.value = '';
      hasSavedApiKey.value = false;
      manualNote.value = '';
      if (props.editingAccount.isAi) {
        try {
          const cfg = await aiConfigGet(props.editingAccount.id);
          hasSavedApiKey.value = cfg.hasCredential;
          manualNote.value = cfg.manualNote ?? '';
        } catch {
          // ignore
        }
      }
    } else {
      const defaultCat =
        accountStore.navFilter.type === 'category'
          ? accountStore.navFilter.categoryId
          : (accountStore.categories[0]?.id ?? null);
      categoryId.value = defaultCat;
      platformName.value = '';
      url.value = '';
      username.value = '';
      password.value = '';
      appPath.value = '';
      notes.value = '';
      tags.value = '';
      isFavorite.value = false;
      isAi.value = accountStore.navFilter.type === 'ai';
      aiPlatform.value = null;
      apiKey.value = '';
      hasSavedApiKey.value = false;
      manualNote.value = '';
    }
  },
);

function handleSelectAiPreset(key: string | null): void {
  aiPlatform.value = key;
  if (!key) return;
  const preset = AI_PLATFORM_PRESETS.find((p) => p.key === key);
  if (preset) {
    isAi.value = true;
    if (!platformName.value.trim()) {
      platformName.value = preset.label;
    }
    if (!url.value.trim()) {
      url.value = preset.url;
    }
    const aiCat = accountStore.categories.find((c) => c.name === 'AI');
    if (aiCat) {
      categoryId.value = aiCat.id;
    }
  }
}

async function handleBrowseAppPath(): Promise<void> {
  const selected = await openFileDialog({
    multiple: false,
    filters: [{ name: '可执行文件', extensions: ['exe', 'lnk', 'bat', 'cmd'] }],
  });
  if (typeof selected === 'string') {
    appPath.value = selected;
  }
}

async function handleSave(): Promise<void> {
  if (!categoryId.value) {
    message.warning('请选择所属分类');
    return;
  }
  if (!platformName.value.trim()) {
    message.warning('请输入平台名称');
    return;
  }
  if (!username.value.trim()) {
    message.warning('请输入用户名/账号');
    return;
  }
  if (!props.editingAccount && !password.value) {
    message.warning('新增账号时密码不能为空');
    return;
  }
  if (!url.value.trim() && !appPath.value.trim()) {
    message.warning('网址和桌面程序路径至少填写一项');
    return;
  }

  saving.value = true;
  try {
    const res = await accountStore.saveAccountItem({
      id: props.editingAccount?.id ?? null,
      categoryId: categoryId.value,
      platformName: platformName.value.trim(),
      url: url.value.trim() || null,
      username: username.value.trim(),
      password: password.value || null,
      appPath: appPath.value.trim() || null,
      notes: notes.value.trim() || null,
      tags: tags.value.trim() || null,
      isFavorite: isFavorite.value,
      isAi: isAi.value,
      aiPlatform: aiPlatform.value,
    });
    if (res.appPathWarning) {
      message.warning(res.appPathWarning);
    } else {
      message.success(props.editingAccount ? '账号已更新' : '账号已保存');
    }
    if (isAi.value) {
      await aiConfigSave({
        accountId: res.account.id,
        enabled: true,
        apiKey: apiKey.value.trim() || null,
        manualNote: manualNote.value.trim() || null,
      });
    }
    emit('update:show', false);
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <NDrawer
    :show="props.show"
    :width="480"
    placement="right"
    @update:show="(v) => emit('update:show', v)"
  >
    <NDrawerContent :title="props.editingAccount ? '编辑账号' : '新增账号'">
      <NForm label-placement="top" size="small">
        <NFormItem label="AI 平台预设（可选，自动填充网址与分类）">
          <NSelect
            :value="aiPlatform"
            :options="aiPresetOptions"
            clearable
            placeholder="选择常见 AI 平台快速填充"
            @update:value="handleSelectAiPreset"
          />
        </NFormItem>

        <NFormItem label="所属分类" required>
          <NSelect v-model:value="categoryId" :options="categoryOptions" placeholder="选择分类" />
        </NFormItem>

        <NFormItem label="平台名称" required>
          <NInput v-model:value="platformName" placeholder="例如：GitHub、OpenAI、招商银行" />
        </NFormItem>

        <NFormItem label="用户名 / 邮箱 / 手机号" required>
          <NInput v-model:value="username" placeholder="输入登录账号" />
        </NFormItem>

        <NFormItem :label="props.editingAccount ? '密码（留空则保持原密码不变）' : '密码'" :required="!props.editingAccount">
          <NSpace vertical style="width: 100%" :size="8">
            <NInput
              v-model:value="password"
              type="password"
              show-password-on="click"
              placeholder="输入或使用下方生成器随机生成"
            />
            <PasswordGenerator :password="password" @generated="(pw) => (password = pw)" />
          </NSpace>
        </NFormItem>

        <NFormItem label="网址（自动补全 https://，与程序路径至少填一项）">
          <NInput v-model:value="url" placeholder="例如：github.com 或 https://platform.openai.com" />
        </NFormItem>

        <NFormItem label="桌面程序路径（可选）">
          <NSpace style="width: 100%" :wrap="false">
            <NInput v-model:value="appPath" placeholder="例如：C:\Program Files\App\app.exe" />
            <NButton @click="handleBrowseAppPath">浏览</NButton>
          </NSpace>
        </NFormItem>

        <NFormItem label="标签（逗号分隔，可选）">
          <NInput v-model:value="tags" placeholder="例如：工作,常用,API" />
        </NFormItem>

        <NFormItem label="备注（可选）">
          <NInput v-model:value="notes" type="textarea" :rows="2" placeholder="记录安全提示或用途说明" />
        </NFormItem>

        <NSpace :size="24">
          <NFormItem label="收藏置顶">
            <NSwitch v-model:value="isFavorite" />
          </NFormItem>
          <NFormItem label="标记为 AI 账号">
            <NSwitch v-model:value="isAi" />
          </NFormItem>
        </NSpace>

        <template v-if="isAi">
          <NFormItem label="AI 平台（用于额度同步）">
            <NSelect
              :value="aiPlatform"
              :options="aiPresetOptions"
              clearable
              placeholder="选择 OpenAI / Claude / Gemini / DeepSeek / 豆包 / Muse"
              @update:value="handleSelectAiPreset"
            />
          </NFormItem>
          <NFormItem :label="hasSavedApiKey ? 'API Key（已加密保存，留空保持不变）' : 'API Key（AES-256-GCM 加密存储）'">
            <NInput
              v-model:value="apiKey"
              type="password"
              show-password-on="click"
              placeholder="输入 API Key 或管理员查询 Key（可选）"
            />
          </NFormItem>
          <NFormItem label="手动额度 / 套餐备注（不支持自动查询的平台可在此记录）">
            <NInput
              v-model:value="manualNote"
              placeholder="例如：Pro 套餐 $20/月，剩余约 $12"
            />
          </NFormItem>
        </template>
      </NForm>

      <template #footer>
        <NSpace justify="end">
          <NButton @click="emit('update:show', false)">取消</NButton>
          <NButton type="primary" :loading="saving" @click="handleSave">保存</NButton>
        </NSpace>
      </template>
    </NDrawerContent>
  </NDrawer>
</template>
