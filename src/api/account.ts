import { invokeCommand } from './invoke';
import type {
  AccountItem,
  AccountListQuery,
  DeleteAccountInput,
  SaveAccountInput,
  SaveAccountResult,
} from '@/types/account';

export function accountList(query?: AccountListQuery): Promise<AccountItem[]> {
  return invokeCommand<AccountItem[]>('account_list', { query: query ?? null });
}

export function accountGet(id: number): Promise<AccountItem> {
  return invokeCommand<AccountItem>('account_get', { id });
}

export function accountSave(input: SaveAccountInput): Promise<SaveAccountResult> {
  return invokeCommand<SaveAccountResult>('account_save', { input });
}

export function accountDelete(input: DeleteAccountInput): Promise<void> {
  return invokeCommand<void>('account_delete', { input });
}

export function accountRestore(id: number): Promise<AccountItem> {
  return invokeCommand<AccountItem>('account_restore', { id });
}

export function accountRevealPassword(id: number): Promise<string> {
  return invokeCommand<string>('account_reveal_password', { id });
}

export function accountOpenUrl(id: number): Promise<string> {
  return invokeCommand<string>('account_open_url', { id });
}

export function accountLaunchApp(id: number): Promise<string> {
  return invokeCommand<string>('account_launch_app', { id });
}

export function accountCopyUsername(id: number): Promise<void> {
  return invokeCommand<void>('account_copy_username', { id });
}

export function accountCopyPassword(id: number): Promise<number> {
  return invokeCommand<number>('account_copy_password', { id });
}
