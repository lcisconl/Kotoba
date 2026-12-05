import { useQuery } from '@tanstack/react-query';

import { listVoices } from '@/api/client';
import { qk } from '@/api/queryKeys';
import type { TtsVoice } from '@/api/types';
import { zh } from '@/i18n/zh';
import { useSession, useSettings } from '@/state/session';
import { kv } from '@/utils/kv';

/** VOICEVOX voices (GET /tts/voices), cached for offline credit display. */

const VOICES_KEY = 'kotoba.tts.voices';

export function useVoices() {
  const signedIn = useSession((s) => s.status === 'signedIn');
  return useQuery({
    queryKey: qk.tts.voices,
    queryFn: async () => {
      const voices = await listVoices();
      kv.setJson(VOICES_KEY, voices);
      return voices;
    },
    initialData: () => kv.getJson<TtsVoice[]>(VOICES_KEY) ?? undefined,
    initialDataUpdatedAt: 0,
    staleTime: 24 * 60 * 60_000,
    enabled: signedIn,
  });
}

export function findVoice(voices: readonly TtsVoice[] | undefined, voiceId: number): TtsVoice | null {
  return voices?.find((v) => v.id === voiceId) ?? null;
}

/** "VOICEVOX:四国めたん" for the user's selected voice (null until voices are known). */
export function useVoiceCredit(): string | null {
  const { voiceId } = useSettings();
  const { data } = useVoices();
  const voice = findVoice(data, voiceId);
  return voice ? zh.audio.credit(voice.speaker) : null;
}
