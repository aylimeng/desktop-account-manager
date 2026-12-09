import { computed, ref } from 'vue';
import { defineStore } from 'pinia';
import { categoryDelete, categoryList, categorySave } from '@/api/category';
import {
  accountCopyPassword,
  accountCopyUsername,
  accountDelete,
  accountLaunchApp,
  accountList,
  accountOpenUrl,
  accountRestore,
  accountRevealPassword,
  accountSave,
} from '@/api/account';
import { clipboardClearNow } from '@/api/system';
import type {
  AccountItem,
  AccountSortBy,
  CategoryItem,
  DeleteCategoryInput,
  SaveAccountInput,
  SaveAccountResult,
  SaveCategoryInput,
} from '@/types/account';

export type NavFilter =
  | { type: 'all' }
  | { type: 'favorite' }
  | { type: 'ai' }
  | { type: 'trash' }
  | { type: 'category'; categoryId: number };

const REVEAL_TIMEOUT_MS = 10_000;

export const useAccountStore = defineStore('account', () => {
  const categories = ref<CategoryItem[]>([]);
  const accounts = ref<AccountItem[]>([]);
  const navFilter = ref<NavFilter>({ type: 'all' });
  const searchQuery = ref('');
  const sortBy = ref<AccountSortBy>('default');
  const selectedId = ref<number | null>(null);
  const loading = ref(false);

  const revealedPassword = ref<string | null>(null);
  const revealedAccountId = ref<number | null>(null);
  let revealTimer: number | null = null;

  const clipboardCountdown = ref(0);
  let clipboardInterval: number | null = null;

  const selectedAccount = computed(
    () => accounts.value.find((a) => a.id === selectedId.value) ?? null,
  );

  const recentAccounts = computed(() => {
    const withLogin = accounts.value
      .filter((a) => !a.deletedAt && a.lastLoginAt)
      .sort((a, b) => (b.lastLoginAt ?? '').localeCompare(a.lastLoginAt ?? ''));
    if (withLogin.length >= 5) return withLogin.slice(0, 5);
    const ids = new Set(withLogin.map((a) => a.id));
    const fallback = accounts.value.filter((a) => !a.deletedAt && !ids.has(a.id));
    return [...withLogin, ...fallback].slice(0, 5);
  });

  function clearRevealedPassword(): void {
    if (revealTimer !== null) {
      window.clearTimeout(revealTimer);
      revealTimer = null;
    }
    revealedPassword.value = null;
    revealedAccountId.value = null;
  }

  function selectAccount(id: number | null): void {
    if (selectedId.value !== id) {
      clearRevealedPassword();
    }
    selectedId.value = id;
  }

  async function revealPassword(id: number): Promise<void> {
    clearRevealedPassword();
    const plain = await accountRevealPassword(id);
    revealedPassword.value = plain;
    revealedAccountId.value = id;
    revealTimer = window.setTimeout(() => {
      clearRevealedPassword();
    }, REVEAL_TIMEOUT_MS);
  }

  async function loadCategories(): Promise<void> {
    categories.value = await categoryList();
  }

  async function loadAccounts(): Promise<void> {
    loading.value = true;
    try {
      const f = navFilter.value;
      const list = await accountList({
        categoryId: f.type === 'category' ? f.categoryId : null,
        favoriteOnly: f.type === 'favorite',
        aiOnly: f.type === 'ai',
        trashOnly: f.type === 'trash',
        search: searchQuery.value,
        sortBy: sortBy.value,
      });
      accounts.value = list;
      if (selectedId.value !== null && !list.some((a) => a.id === selectedId.value)) {
        selectAccount(null);
      }
    } finally {
      loading.value = false;
    }
  }

  async function refreshAll(): Promise<void> {
    await Promise.all([loadCategories(), loadAccounts()]);
  }

  async function setFilter(next: NavFilter): Promise<void> {
    navFilter.value = next;
    selectAccount(null);
    await loadAccounts();
  }

  async function saveCategoryItem(input: SaveCategoryInput): Promise<CategoryItem> {
    const saved = await categorySave(input);
    await refreshAll();
    return saved;
  }

  async function deleteCategoryItem(input: DeleteCategoryInput): Promise<void> {
    await categoryDelete(input);
    if (navFilter.value.type === 'category' && navFilter.value.categoryId === input.id) {
      navFilter.value = { type: 'all' };
    }
    await refreshAll();
  }

  async function saveAccountItem(input: SaveAccountInput): Promise<SaveAccountResult> {
    const res = await accountSave(input);
    clearRevealedPassword();
    await refreshAll();
    selectedId.value = res.account.id;
    return res;
  }

  async function deleteAccountItem(id: number, permanent = false): Promise<void> {
    await accountDelete({ id, permanent });
    clearRevealedPassword();
    if (selectedId.value === id) {
      selectedId.value = null;
    }
    await refreshAll();
  }

  async function restoreAccountItem(id: number): Promise<void> {
    await accountRestore(id);
    clearRevealedPassword();
    await refreshAll();
  }

  function clearClipboardCountdown(): void {
    if (clipboardInterval !== null) {
      window.clearInterval(clipboardInterval);
      clipboardInterval = null;
    }
    clipboardCountdown.value = 0;
  }

  function startClipboardCountdown(seconds: number): void {
    clearClipboardCountdown();
    clipboardCountdown.value = seconds;
    clipboardInterval = window.setInterval(() => {
      if (clipboardCountdown.value <= 1) {
        clearClipboardCountdown();
      } else {
        clipboardCountdown.value -= 1;
      }
    }, 1000);
  }

  async function openUrl(id: number): Promise<void> {
    await accountOpenUrl(id);
    await loadAccounts();
  }

  async function launchApp(id: number): Promise<void> {
    await accountLaunchApp(id);
    await loadAccounts();
  }

  async function copyUsername(id: number): Promise<void> {
    await accountCopyUsername(id);
  }

  async function copyPassword(id: number): Promise<number> {
    const ttl = await accountCopyPassword(id);
    startClipboardCountdown(ttl);
    return ttl;
  }

  async function clearClipboardNow(): Promise<void> {
    await clipboardClearNow();
    clearClipboardCountdown();
  }

  function resetAll(): void {
    clearRevealedPassword();
    clearClipboardCountdown();
    categories.value = [];
    accounts.value = [];
    navFilter.value = { type: 'all' };
    searchQuery.value = '';
    sortBy.value = 'default';
    selectedId.value = null;
  }

  return {
    categories,
    accounts,
    navFilter,
    searchQuery,
    sortBy,
    selectedId,
    loading,
    revealedPassword,
    revealedAccountId,
    clipboardCountdown,
    selectedAccount,
    recentAccounts,
    clearRevealedPassword,
    clearClipboardCountdown,
    selectAccount,
    revealPassword,
    openUrl,
    launchApp,
    copyUsername,
    copyPassword,
    clearClipboardNow,
    loadCategories,
    loadAccounts,
    refreshAll,
    setFilter,
    saveCategoryItem,
    deleteCategoryItem,
    saveAccountItem,
    deleteAccountItem,
    restoreAccountItem,
    resetAll,
  };
});
