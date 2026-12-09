export interface CategoryItem {
  id: number;
  name: string;
  icon: string | null;
  color: string | null;
  isBuiltin: boolean;
  sort: number;
  accountCount: number;
  createdAt: string;
}

export interface SaveCategoryInput {
  id?: number | null;
  name: string;
  icon?: string | null;
  color?: string | null;
  sort?: number | null;
}

export interface DeleteCategoryInput {
  id: number;
  targetCategoryId?: number | null;
}

export type AccountSortBy = 'default' | 'platform_name' | 'created_at';

export interface AccountListQuery {
  categoryId?: number | null;
  favoriteOnly?: boolean;
  aiOnly?: boolean;
  trashOnly?: boolean;
  search?: string;
  sortBy?: AccountSortBy;
}

export interface AccountItem {
  id: number;
  categoryId: number;
  categoryName: string;
  categoryColor: string | null;
  categoryIcon: string | null;
  platformName: string;
  url: string | null;
  username: string;
  appPath: string | null;
  notes: string | null;
  tags: string | null;
  isFavorite: boolean;
  isAi: boolean;
  aiPlatform: string | null;
  lastLoginAt: string | null;
  deletedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface SaveAccountInput {
  id?: number | null;
  categoryId: number;
  platformName: string;
  url?: string | null;
  username: string;
  password?: string | null;
  appPath?: string | null;
  notes?: string | null;
  tags?: string | null;
  isFavorite: boolean;
  isAi: boolean;
  aiPlatform?: string | null;
}

export interface SaveAccountResult {
  account: AccountItem;
  appPathWarning?: string;
}

export interface DeleteAccountInput {
  id: number;
  permanent?: boolean;
}

export type AutoLockMinutes = 0 | 1 | 5 | 15 | 30;

export interface AppSettings {
  closeToTray: boolean;
  autoLockMinutes: AutoLockMinutes;
  clipboardClearSeconds: number;
  maskUsernameInList: boolean;
}

export interface VaultInfo {
  vaultPath: string;
  fileSizeBytes: number;
  accountCount: number;
}

export interface ImportBackupResult {
  importedCount: number;
  updatedCount: number;
  skippedCount: number;
}

export interface ClipboardStatus {
  remainingSeconds: number;
}

export type BillingMode = 'balance' | 'token' | 'quota' | 'unsupported';
export type SyncStatus = 'success' | 'unsupported' | 'error';

export interface AiUsageSnapshot {
  id: number;
  accountId: number;
  platformName: string;
  aiPlatform: string;
  billingMode: BillingMode;
  usedAmount: number | null;
  remainingAmount: number | null;
  totalAmount: number | null;
  unit: string | null;
  syncStatus: SyncStatus;
  errorMessage: string | null;
  manualNote: string | null;
  syncedAt: string;
}

export interface AiSyncConfigItem {
  accountId: number;
  enabled: boolean;
  hasCredential: boolean;
  manualNote: string | null;
  lastSyncAt: string | null;
  lastSyncStatus: string | null;
  lastSyncError: string | null;
}

export interface SaveAiConfigInput {
  accountId: number;
  enabled: boolean;
  apiKey?: string | null;
  manualNote?: string | null;
}

export interface AiOverviewCard {
  aiPlatform: string;
  label: string;
  accountCount: number;
  totalRemaining: number | null;
  unit: string | null;
  latestSyncAt: string | null;
  status: SyncStatus;
  statusMessage: string | null;
}
