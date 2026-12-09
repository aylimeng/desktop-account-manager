import { invokeCommand } from './invoke';
import type {
  AiOverviewCard,
  AiSyncConfigItem,
  AiUsageSnapshot,
  SaveAiConfigInput,
} from '@/types/account';

export function aiConfigGet(accountId: number): Promise<AiSyncConfigItem> {
  return invokeCommand<AiSyncConfigItem>('ai_config_get', { accountId });
}

export function aiConfigSave(input: SaveAiConfigInput): Promise<AiSyncConfigItem> {
  return invokeCommand<AiSyncConfigItem>('ai_config_save', { input });
}

export function aiSyncAccount(accountId: number): Promise<AiUsageSnapshot> {
  return invokeCommand<AiUsageSnapshot>('ai_sync_account', { accountId });
}

export function aiSyncAll(): Promise<AiUsageSnapshot[]> {
  return invokeCommand<AiUsageSnapshot[]>('ai_sync_all');
}

export function aiSnapshotHistory(accountId: number): Promise<AiUsageSnapshot[]> {
  return invokeCommand<AiUsageSnapshot[]>('ai_snapshot_history', { accountId });
}

export function aiOverview(): Promise<AiOverviewCard[]> {
  return invokeCommand<AiOverviewCard[]>('ai_overview');
}
