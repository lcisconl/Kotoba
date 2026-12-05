import { Platform } from 'react-native';

/**
 * Press handler props for react-native-svg shapes. On the web, `onPress` makes react-native-svg
 * attach touch-responder props to the DOM element (React then warns about unknown event
 * handlers). Its web `prepare()` also sets `onClick = props.onPress` unless onPress is exactly
 * null, so on the web pass `onPress: null` with our own `onClick`.
 *
 *   <Rect {...svgPress(() => select(i))} />
 */
export function svgPress(handler: () => void): { onPress?: () => void } {
  return Platform.OS === 'web'
    ? ({ onPress: null, onClick: handler } as unknown as { onPress?: () => void })
    : { onPress: handler };
}
