<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import {
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSelect,
  NSpace,
  NText,
  useMessage,
} from 'naive-ui';
import { CATEGORY_COLOR_PRESETS, CATEGORY_ICON_OPTIONS } from '@/constants/presets';
import { getErrorMessage } from '@/types/error';
import type { CategoryItem } from '@/types/account';
import { useAccountStore } from '@/stores/accountStore';

const props = defineProps<{
  show: boolean;
  editingCategory: CategoryItem | null;
}>();

const emit = defineEmits<{
  (e: 'update:show', value: boolean): void;
}>();

const message = useMessage();
const accountStore = useAccountStore();

const name = ref('');
const icon = ref<string>('folder');
const color = ref<string>(CATEGORY_COLOR_PRESETS[0]);
const saving = ref(false);
const deleting = ref(false);
const showDeleteConfirm = ref(false);
const migrateTargetId = ref<number | null>(null);

const migrationOptions = computed(() =>
  accountStore.categories
    .filter((c) => c.id !== props.editingCategory?.id)
    .map((c) => ({ label: c.name, value: c.id })),
);

watch(
  () => props.show,
  (visible) => {
    if (!visible) {
      showDeleteConfirm.value = false;
      return;
    }
    if (props.editingCategory) {
      name.value = props.editingCategory.name;
      icon.value = props.editingCategory.icon ?? 'folder';
      color.value = props.editingCategory.color ?? CATEGORY_COLOR_PRESETS[0];
      const otherCat = accountStore.categories.find((c) => c.name === '其他');
      migrateTargetId.value = otherCat?.id ?? null;
    } else {
      name.value = '';
      icon.value = 'folder';
      color.value = CATEGORY_COLOR_PRESETS[0];
    }
  },
);

async function handleSave(): Promise<void> {
  const trimmed = name.value.trim();
  if (!trimmed) {
    message.warning('请输入分类名称');
    return;
  }
  if ([...trimmed].length > 20) {
    message.warning('分类名称不能超过 20 个字符');
    return;
  }
  saving.value = true;
  try {
    await accountStore.saveCategoryItem({
      id: props.editingCategory?.id ?? null,
      name: trimmed,
      icon: icon.value,
      color: color.value,
    });
    message.success(props.editingCategory ? '分类已更新' : '分类已创建');
    emit('update:show', false);
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    saving.value = false;
  }
}

async function handleDelete(): Promise<void> {
  if (!props.editingCategory) return;
  deleting.value = true;
  try {
    await accountStore.deleteCategoryItem({
      id: props.editingCategory.id,
      targetCategoryId: migrateTargetId.value,
    });
    message.success('分类已删除');
    emit('update:show', false);
  } catch (err) {
    message.error(getErrorMessage(err));
  } finally {
    deleting.value = false;
  }
}
</script>

<template>
  <NModal
    :show="props.show"
    preset="card"
    :title="props.editingCategory ? '编辑分类' : '新建分类'"
    style="width: 440px"
    @update:show="(v) => emit('update:show', v)"
  >
    <NForm label-placement="top">
      <NFormItem label="分类名称（≤ 20 字）" required>
        <NInput v-model:value="name" maxlength="20" show-count placeholder="例如：云服务、海外账号" />
      </NFormItem>

      <NFormItem label="图标">
        <NSelect v-model:value="icon" :options="CATEGORY_ICON_OPTIONS" />
      </NFormItem>

      <NFormItem label="颜色">
        <NSpace :size="8">
          <button
            v-for="c in CATEGORY_COLOR_PRESETS"
            :key="c"
            type="button"
            class="color-dot"
            :class="{ active: color === c }"
            :style="{ backgroundColor: c }"
            @click="color = c"
          />
        </NSpace>
      </NFormItem>
    </NForm>

    <div v-if="showDeleteConfirm && props.editingCategory" class="delete-box">
      <NText type="warning" style="font-size: 13px">
        若该分类下有账号，将批量迁移至所选分类后再删除：
      </NText>
      <NSelect
        v-model:value="migrateTargetId"
        :options="migrationOptions"
        style="margin-top: 8px"
        placeholder="选择目标迁移分类（默认：其他）"
      />
      <NSpace justify="end" style="margin-top: 10px">
        <NButton size="small" @click="showDeleteConfirm = false">取消</NButton>
        <NButton size="small" type="error" :loading="deleting" @click="handleDelete">
          确认迁移并删除
        </NButton>
      </NSpace>
    </div>

    <template #footer>
      <NSpace justify="space-between">
        <div>
          <NButton
            v-if="props.editingCategory && !props.editingCategory.isBuiltin && !showDeleteConfirm"
            type="error"
            ghost
            @click="showDeleteConfirm = true"
          >
            删除分类
          </NButton>
        </div>
        <NSpace>
          <NButton @click="emit('update:show', false)">取消</NButton>
          <NButton type="primary" :loading="saving" @click="handleSave">保存</NButton>
        </NSpace>
      </NSpace>
    </template>
  </NModal>
</template>

<style scoped>
.color-dot {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 2px solid transparent;
  cursor: pointer;
  transition: transform 0.15s ease;
}
.color-dot.active {
  border-color: #0f172a;
  transform: scale(1.12);
}
.delete-box {
  margin-top: 8px;
  padding: 10px;
  border-radius: 8px;
  background: #fffbeb;
  border: 1px solid #fde68a;
}
</style>
