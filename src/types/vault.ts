export interface VaultStatus {
  initialized: boolean;
  unlocked: boolean;
  vaultPath: string;
  deriveElapsedMs?: number;
}
