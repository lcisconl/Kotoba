import * as Device from 'expo-device';
import { Platform } from 'react-native';

import { StorageKeys, storageGet, storageSet } from '@/auth/storage';
import { uuid } from '@/utils/uuid';

let deviceIdPromise: Promise<string> | null = null;

/** Stable per-install id used as SyncRequest.deviceId. */
export function getDeviceId(): Promise<string> {
  if (!deviceIdPromise) {
    deviceIdPromise = (async () => {
      const existing = await storageGet(StorageKeys.deviceId);
      if (existing) return existing;
      const id = uuid();
      await storageSet(StorageKeys.deviceId, id);
      return id;
    })().catch((e: unknown) => {
      deviceIdPromise = null;
      throw e;
    });
  }
  return deviceIdPromise;
}

function webBrowserName(): string {
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent : '';
  if (/Edg\//.test(ua)) return 'Edge';
  if (/Firefox\//.test(ua)) return 'Firefox';
  if (/Chrome\//.test(ua)) return 'Chrome';
  if (/Safari\//.test(ua)) return 'Safari';
  return '浏览器';
}

/** Human-readable device name sent at login/register (shown in 登录设备). */
export function getDeviceName(): string {
  if (Platform.OS === 'web') return `Web（${webBrowserName()}）`;
  const name = Device.deviceName ?? Device.modelName ?? null;
  const os = Platform.OS === 'ios' ? 'iOS' : Platform.OS === 'android' ? 'Android' : Platform.OS;
  return name ? `${name}（${os}）` : os;
}
