export interface AiPlatformPreset {
  key: string;
  label: string;
  url: string;
}

export const AI_PLATFORM_PRESETS: AiPlatformPreset[] = [
  { key: 'openai', label: 'OpenAI', url: 'https://platform.openai.com' },
  { key: 'claude', label: 'Claude', url: 'https://console.anthropic.com' },
  { key: 'gemini', label: 'Gemini', url: 'https://aistudio.google.com' },
  { key: 'deepseek', label: 'DeepSeek', url: 'https://platform.deepseek.com' },
  { key: 'doubao', label: '豆包', url: 'https://console.volcengine.com/ark' },
  { key: 'muse', label: 'Muse', url: 'https://museai.cc' },
];

export const CATEGORY_ICON_OPTIONS: { label: string; value: string }[] = [
  { label: '火花 (AI)', value: 'sparkles' },
  { label: '对话 (社交)', value: 'chatbubbles' },
  { label: '邮箱', value: 'mail' },
  { label: '代码 (开发)', value: 'code-slash' },
  { label: '银行卡 (金融)', value: 'card' },
  { label: '购物车', value: 'cart' },
  { label: '影音 (娱乐)', value: 'film' },
  { label: '游戏手柄', value: 'game-controller' },
  { label: '公文包 (工作)', value: 'briefcase' },
  { label: '文件夹', value: 'folder' },
  { label: '钥匙', value: 'key' },
  { label: '云端', value: 'cloud' },
  { label: '其他', value: 'ellipsis-horizontal' },
];

export const CATEGORY_COLOR_PRESETS: string[] = [
  '#6366F1',
  '#EC4899',
  '#3B82F6',
  '#10B981',
  '#F59E0B',
  '#EF4444',
  '#8B5CF6',
  '#14B8A6',
  '#0EA5E9',
  '#64748B',
];

export function maskUsername(username: string): string {
  const trimmed = username.trim();
  if (!trimmed) return '';
  const atIdx = trimmed.indexOf('@');
  if (atIdx > 0) {
    const local = trimmed.slice(0, atIdx);
    const domain = trimmed.slice(atIdx);
    const prefix = local.slice(0, Math.min(2, local.length));
    return `${prefix}***${domain}`;
  }
  if (trimmed.length <= 3) {
    return `${trimmed[0]}***`;
  }
  return `${trimmed.slice(0, 2)}***${trimmed.slice(-1)}`;
}
