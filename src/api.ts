import { invoke } from '@tauri-apps/api/core';
import type {
  Bootstrap,
  ExportPayload,
  GenerateOptions,
  GenerateResult,
  Profile,
  Settings,
  SubscriptionInput,
  TestResult,
} from './types';

// Tauri 命令的参数名与 Rust 形参名一致（camelCase）。
export const api = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  saveProfile: (profile: Profile) => invoke<Profile>('save_profile', { profile }),
  exportProfile: (path: string) => invoke<void>('export_profile', { path }),
  importProfile: (path: string) => invoke<Profile>('import_profile', { path }),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  saveSubscription: (sub: SubscriptionInput) => invoke<Settings>('save_subscription', { sub }),
  deleteSubscription: (id: string) => invoke<Settings>('delete_subscription', { id }),
  setActiveSubscription: (id: string) => invoke<Settings>('set_active_subscription', { id }),
  testSubscription: (sub: SubscriptionInput) => invoke<TestResult>('test_subscription', { sub }),
  listModels: (sub: SubscriptionInput) => invoke<string[]>('list_models', { sub }),
  generate: (jd: string, options: GenerateOptions) => invoke<GenerateResult>('generate', { jd, options }),
  exportResume: (payload: ExportPayload) => invoke<string>('export_resume', { payload }),
  resumeCss: () => invoke<string>('resume_css'),
};
