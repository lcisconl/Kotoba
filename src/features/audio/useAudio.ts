import { createAudioPlayer, setAudioModeAsync, type AudioPlayer, type AudioStatus } from 'expo-audio';
import * as Speech from 'expo-speech';
import { useCallback } from 'react';
import { Platform } from 'react-native';
import { create } from 'zustand';

import { ttsExamplePath, ttsTextRequest, ttsWordPath } from '@/api/client';
import type { Query } from '@/api/http';
import { TTS_TEXT_MAX_LENGTH } from '@/api/types';
import { getCachedAudioUri, hashKey } from '@/features/audio/audioCache';
import { useVoiceCredit } from '@/features/audio/voices';
import { getSettings } from '@/state/session';

export { clearAudioCache, audioCacheSize, isAudioCached } from '@/features/audio/audioCache';
export { findVoice, useVoiceCredit, useVoices } from '@/features/audio/voices';

/**
 * Audio playback for words, examples and arbitrary text.
 * 1. VOICEVOX wav from /tts/* (Authorization header), cached on disk (native) / in memory (web).
 * 2. When the server cannot be reached (offline) or fails: expo-speech with ja-JP.
 * One sound plays at a time app-wide. Show the VOICEVOX credit (`credit`) wherever audio plays.
 *
 *   const audio = useAudio();
 *   <Button title="播放" onPress={() => audio.play({ kind: 'word', wordId: w.id, text: w.lemma, reading: w.reading })} />
 *   {audio.credit ? <AppText variant="caption">{audio.credit}</AppText> : null}
 */

export type AudioTarget =
  /** A word in my library: GET /tts/word/{wordId} (uses its reading + pitch). */
  | { kind: 'word'; wordId: number; text: string; reading?: string | null }
  /** An example sentence: GET /tts/example/{exampleId}. */
  | { kind: 'example'; exampleId: number; text: string }
  /** Dictionary word / any text not in the library: GET /tts/text (≤ 200 chars). */
  | { kind: 'text'; text: string; reading?: string | null; /** Override the user's voice (previews). */ voiceId?: number };

export type AudioSourceKind = 'voicevox' | 'speech';

type AudioStore = {
  /** Key of the target currently playing (see audioKey). */
  playingKey: string | null;
  /** Key of the target being downloaded. */
  loadingKey: string | null;
  /** What produced the last sound. */
  lastSource: AudioSourceKind | null;
};

const useAudioStore = create<AudioStore>()(() => ({ playingKey: null, loadingKey: null, lastSource: null }));

/** Stable identity of a target (also part of the cache file name). */
export function audioKey(target: AudioTarget, voiceId: number = getSettings().voiceId): string {
  switch (target.kind) {
    case 'word':
      return `word-${target.wordId}-v${voiceId}-${hashKey(target.reading ?? '')}`;
    case 'example':
      return `example-${target.exampleId}-v${voiceId}-${hashKey(target.text)}`;
    case 'text':
      return `text-${hashKey(`${target.text}|${target.reading ?? ''}`)}-v${target.voiceId ?? voiceId}`;
  }
}

function requestFor(target: AudioTarget, voiceId: number): { path: string; query?: Query } {
  switch (target.kind) {
    case 'word':
      return { path: ttsWordPath(target.wordId) };
    case 'example':
      return { path: ttsExamplePath(target.exampleId) };
    case 'text':
      return ttsTextRequest(target.text.slice(0, TTS_TEXT_MAX_LENGTH), target.reading, target.voiceId ?? voiceId);
  }
}

/** What expo-speech should say (readings are more reliable than kanji for single words). */
function speechText(target: AudioTarget): string {
  if (target.kind === 'example') return target.text;
  return target.reading || target.text;
}

let player: AudioPlayer | null = null;
let audioModeSet = false;
let requestSeq = 0;

function getPlayer(): AudioPlayer {
  if (!player) {
    player = createAudioPlayer(null);
    player.addListener('playbackStatusUpdate', (status: AudioStatus) => {
      if (status.didJustFinish) useAudioStore.setState({ playingKey: null });
    });
  }
  return player;
}

async function ensureAudioMode(): Promise<void> {
  if (audioModeSet || Platform.OS === 'web') return;
  audioModeSet = true;
  try {
    await setAudioModeAsync({ playsInSilentMode: true, interruptionMode: 'duckOthers' });
  } catch (e) {
    console.warn('[audio] setAudioModeAsync failed', e);
  }
}

/** Stops whatever is playing (VOICEVOX or speech). */
export function stopAudio(): void {
  requestSeq += 1;
  try {
    player?.pause();
  } catch {
    // player not ready
  }
  void Speech.stop();
  useAudioStore.setState({ playingKey: null, loadingKey: null });
}

function speak(target: AudioTarget, key: string, seq: number): Promise<void> {
  return new Promise((resolve) => {
    const finish = () => {
      if (seq === requestSeq) useAudioStore.setState({ playingKey: null });
      resolve();
    };
    useAudioStore.setState({ playingKey: key, loadingKey: null, lastSource: 'speech' });
    Speech.speak(speechText(target), { language: 'ja-JP', onDone: finish, onStopped: finish, onError: finish });
  });
}

/**
 * Plays a target (stopping anything else). Resolves when playback has started (VOICEVOX) or
 * finished (speech fallback). Never rejects.
 */
export async function playAudio(target: AudioTarget): Promise<void> {
  stopAudio();
  const seq = requestSeq;
  const { voiceId } = getSettings();
  const key = audioKey(target, voiceId);
  useAudioStore.setState({ loadingKey: key });
  await ensureAudioMode();
  let uri: string;
  try {
    const req = requestFor(target, voiceId);
    uri = await getCachedAudioUri(key, req.path, req.query);
  } catch (e) {
    if (seq !== requestSeq) return;
    console.warn('[audio] VOICEVOX audio unavailable, using system speech', e);
    await speak(target, key, seq);
    return;
  }
  if (seq !== requestSeq) return;
  try {
    const p = getPlayer();
    p.replace({ uri });
    await p.seekTo(0);
    p.play();
    useAudioStore.setState({ playingKey: key, loadingKey: null, lastSource: 'voicevox' });
  } catch (e) {
    console.warn('[audio] playback failed, using system speech', e);
    await speak(target, key, seq);
  }
}

export type UseAudio = {
  play: (target: AudioTarget) => Promise<void>;
  stop: () => void;
  /** Key of the playing target, compare with audioKey(target) or use isPlaying(). */
  playingKey: string | null;
  loadingKey: string | null;
  isPlaying: (target: AudioTarget) => boolean;
  isLoading: (target: AudioTarget) => boolean;
  /** "VOICEVOX:<speaker>" for the selected voice; show it wherever audio is played. */
  credit: string | null;
  /** 'speech' when the last sound came from the offline system voice. */
  lastSource: AudioSourceKind | null;
};

export function useAudio(): UseAudio {
  const playingKey = useAudioStore((s) => s.playingKey);
  const loadingKey = useAudioStore((s) => s.loadingKey);
  const lastSource = useAudioStore((s) => s.lastSource);
  const credit = useVoiceCredit();
  const isPlaying = useCallback((t: AudioTarget) => playingKey !== null && playingKey === audioKey(t), [playingKey]);
  const isLoading = useCallback((t: AudioTarget) => loadingKey !== null && loadingKey === audioKey(t), [loadingKey]);
  return { play: playAudio, stop: stopAudio, playingKey, loadingKey, isPlaying, isLoading, credit, lastSource };
}

export default useAudio;
