import { invokeCommand } from './invoke';
import type { CategoryItem, DeleteCategoryInput, SaveCategoryInput } from '@/types/account';

export function categoryList(): Promise<CategoryItem[]> {
  return invokeCommand<CategoryItem[]>('category_list');
}

export function categorySave(input: SaveCategoryInput): Promise<CategoryItem> {
  return invokeCommand<CategoryItem>('category_save', { input });
}

export function categoryDelete(input: DeleteCategoryInput): Promise<void> {
  return invokeCommand<void>('category_delete', { input });
}
