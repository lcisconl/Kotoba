import type { JlptLevel, WordStatus } from '@/api/types';

/** Colour palettes. Components read them through useTheme(); never hard-code colours. */

export type Palette = {
  background: string;
  surface: string;
  surfaceAlt: string;
  /** Pressed / selected row background. */
  surfacePressed: string;
  text: string;
  textSecondary: string;
  textMuted: string;
  /** Text on `primary`. */
  onPrimary: string;
  border: string;
  divider: string;
  primary: string;
  primaryMuted: string;
  danger: string;
  dangerMuted: string;
  success: string;
  successMuted: string;
  warning: string;
  warningMuted: string;
  overlay: string;
  shadow: string;
  /** Furigana text. */
  ruby: string;
  tabBar: string;
  token: TokenPalette;
  level: Record<JlptLevel, string>;
  status: Record<WordStatus, string>;
  /** Rating buttons 重来/困难/良好/简单. */
  rating: { 1: string; 2: string; 3: string; 4: string };
};

/** Reading-view chunk colours (see docs: new = warm amber highlight, learning = blue). */
export type TokenPalette = {
  /** Unknown word at/above my level. */
  newBg: string;
  newText: string;
  /** Unknown word below my level: only faintly marked. */
  newFaintBg: string;
  newFaintUnderline: string;
  learningBg: string;
  learningUnderline: string;
  learningText: string;
  /** Translucent fills for image overlays (react-native-svg). */
  newOverlay: string;
  newFaintOverlay: string;
  learningOverlay: string;
  overlayStroke: string;
  /** Pressed chunk. */
  pressedBg: string;
};

export const lightPalette: Palette = {
  background: '#F7F5F0',
  surface: '#FFFFFF',
  surfaceAlt: '#F0EDE6',
  surfacePressed: '#E9E5DC',
  text: '#1F1D1A',
  textSecondary: '#5F5A52',
  textMuted: '#8F897F',
  onPrimary: '#FFFFFF',
  border: '#DDD8CD',
  divider: '#E8E4DB',
  primary: '#3157B0',
  primaryMuted: '#E3EAF8',
  danger: '#C8372D',
  dangerMuted: '#FBE7E5',
  success: '#2E8B57',
  successMuted: '#E3F3EA',
  warning: '#B7791F',
  warningMuted: '#FCF1DC',
  overlay: 'rgba(20, 18, 15, 0.45)',
  shadow: '#000000',
  ruby: '#6B655C',
  tabBar: '#FFFFFF',
  token: {
    newBg: '#FCD98A',
    newText: '#1F1D1A',
    newFaintBg: '#FDF3DA',
    newFaintUnderline: '#E9C46A',
    learningBg: '#DCE8FB',
    learningUnderline: '#3B74D9',
    learningText: '#1F1D1A',
    newOverlay: 'rgba(245, 170, 40, 0.38)',
    newFaintOverlay: 'rgba(245, 170, 40, 0.14)',
    learningOverlay: 'rgba(59, 116, 217, 0.30)',
    overlayStroke: 'rgba(31, 29, 26, 0.35)',
    pressedBg: '#F3B94D',
  },
  level: {
    N5: '#2E9B62',
    N4: '#178F8A',
    N3: '#2F6FDB',
    N2: '#7A4FD6',
    N1: '#D14B1F',
    beyond: '#6B6F78',
  },
  status: {
    new: '#B7791F',
    learning: '#3B74D9',
    known: '#2E8B57',
    ignored: '#8F897F',
  },
  rating: { 1: '#C8372D', 2: '#B7791F', 3: '#2E8B57', 4: '#3157B0' },
};

export const darkPalette: Palette = {
  background: '#141311',
  surface: '#1E1C19',
  surfaceAlt: '#282521',
  surfacePressed: '#322E29',
  text: '#F1EEE8',
  textSecondary: '#BDB6AB',
  textMuted: '#8A8379',
  onPrimary: '#0F1420',
  border: '#3A3631',
  divider: '#2E2A26',
  primary: '#86A6F0',
  primaryMuted: '#25304A',
  danger: '#F07167',
  dangerMuted: '#3D2220',
  success: '#5CC98B',
  successMuted: '#1F3529',
  warning: '#E9B04F',
  warningMuted: '#3A2E19',
  overlay: 'rgba(0, 0, 0, 0.6)',
  shadow: '#000000',
  ruby: '#A9A196',
  tabBar: '#1A1816',
  token: {
    newBg: 'rgba(240, 170, 50, 0.42)',
    newText: '#FFF6E5',
    newFaintBg: 'rgba(240, 170, 50, 0.13)',
    newFaintUnderline: 'rgba(240, 170, 50, 0.55)',
    learningBg: 'rgba(96, 150, 240, 0.24)',
    learningUnderline: '#6F9FF0',
    learningText: '#F1EEE8',
    newOverlay: 'rgba(240, 170, 50, 0.42)',
    newFaintOverlay: 'rgba(240, 170, 50, 0.16)',
    learningOverlay: 'rgba(96, 150, 240, 0.34)',
    overlayStroke: 'rgba(255, 255, 255, 0.35)',
    pressedBg: 'rgba(240, 170, 50, 0.65)',
  },
  level: {
    N5: '#5CC98B',
    N4: '#4CC2BC',
    N3: '#6F9FF0',
    N2: '#A889F0',
    N1: '#F0875F',
    beyond: '#9AA0AA',
  },
  status: {
    new: '#E9B04F',
    learning: '#6F9FF0',
    known: '#5CC98B',
    ignored: '#8A8379',
  },
  rating: { 1: '#F07167', 2: '#E9B04F', 3: '#5CC98B', 4: '#86A6F0' },
};
