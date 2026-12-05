package app.kotoba.client.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.kotoba.core.JlptLevel
import app.kotoba.core.ReviewRating
import app.kotoba.core.WordStatus

/** Reading-view chunk colours (new = warm amber highlight, learning = blue). */
@Immutable
data class TokenPalette(
    val newBg: Color,
    val newText: Color,
    val newFaintBg: Color,
    val newFaintUnderline: Color,
    val learningBg: Color,
    val learningUnderline: Color,
    val learningText: Color,
    val newOverlay: Color,
    val newFaintOverlay: Color,
    val learningOverlay: Color,
    val overlayStroke: Color,
    val pressedBg: Color,
)

/** The app palette (same values as the Expo app's `src/theme/colors.ts`). */
@Immutable
data class Palette(
    val dark: Boolean,
    val background: Color,
    val surface: Color,
    val surfaceAlt: Color,
    val surfacePressed: Color,
    val text: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val onPrimary: Color,
    val border: Color,
    val divider: Color,
    val primary: Color,
    val primaryMuted: Color,
    val danger: Color,
    val dangerMuted: Color,
    val success: Color,
    val successMuted: Color,
    val warning: Color,
    val warningMuted: Color,
    val overlay: Color,
    val ruby: Color,
    val tabBar: Color,
    val token: TokenPalette,
    private val levels: List<Color>,
    private val statuses: List<Color>,
    private val ratings: List<Color>,
) {
    fun level(level: JlptLevel?): Color = levels[(level ?: JlptLevel.BEYOND).ordinal]
    fun status(status: WordStatus): Color = statuses[status.ordinal]
    fun rating(rating: ReviewRating): Color = ratings[rating.ordinal]
}

private fun rgba(r: Int, g: Int, b: Int, a: Float) = Color(r, g, b, (a * 255).toInt())

val LightPalette = Palette(
    dark = false,
    background = Color(0xFFF7F5F0),
    surface = Color(0xFFFFFFFF),
    surfaceAlt = Color(0xFFF0EDE6),
    surfacePressed = Color(0xFFE9E5DC),
    text = Color(0xFF1F1D1A),
    textSecondary = Color(0xFF5F5A52),
    textMuted = Color(0xFF8F897F),
    onPrimary = Color(0xFFFFFFFF),
    border = Color(0xFFDDD8CD),
    divider = Color(0xFFE8E4DB),
    primary = Color(0xFF3157B0),
    primaryMuted = Color(0xFFE3EAF8),
    danger = Color(0xFFC8372D),
    dangerMuted = Color(0xFFFBE7E5),
    success = Color(0xFF2E8B57),
    successMuted = Color(0xFFE3F3EA),
    warning = Color(0xFFB7791F),
    warningMuted = Color(0xFFFCF1DC),
    overlay = rgba(20, 18, 15, 0.45f),
    ruby = Color(0xFF6B655C),
    tabBar = Color(0xFFFFFFFF),
    token = TokenPalette(
        newBg = Color(0xFFFCD98A),
        newText = Color(0xFF1F1D1A),
        newFaintBg = Color(0xFFFDF3DA),
        newFaintUnderline = Color(0xFFE9C46A),
        learningBg = Color(0xFFDCE8FB),
        learningUnderline = Color(0xFF3B74D9),
        learningText = Color(0xFF1F1D1A),
        newOverlay = rgba(245, 170, 40, 0.38f),
        newFaintOverlay = rgba(245, 170, 40, 0.14f),
        learningOverlay = rgba(59, 116, 217, 0.30f),
        overlayStroke = rgba(31, 29, 26, 0.35f),
        pressedBg = Color(0xFFF3B94D),
    ),
    levels = listOf(Color(0xFF2E9B62), Color(0xFF178F8A), Color(0xFF2F6FDB), Color(0xFF7A4FD6), Color(0xFFD14B1F), Color(0xFF6B6F78)),
    statuses = listOf(Color(0xFFB7791F), Color(0xFF3B74D9), Color(0xFF2E8B57), Color(0xFF8F897F)),
    ratings = listOf(Color(0xFFC8372D), Color(0xFFB7791F), Color(0xFF2E8B57), Color(0xFF3157B0)),
)

val DarkPalette = Palette(
    dark = true,
    background = Color(0xFF141311),
    surface = Color(0xFF1E1C19),
    surfaceAlt = Color(0xFF282521),
    surfacePressed = Color(0xFF322E29),
    text = Color(0xFFF1EEE8),
    textSecondary = Color(0xFFBDB6AB),
    textMuted = Color(0xFF8A8379),
    onPrimary = Color(0xFF0F1420),
    border = Color(0xFF3A3631),
    divider = Color(0xFF2E2A26),
    primary = Color(0xFF86A6F0),
    primaryMuted = Color(0xFF25304A),
    danger = Color(0xFFF07167),
    dangerMuted = Color(0xFF3D2220),
    success = Color(0xFF5CC98B),
    successMuted = Color(0xFF1F3529),
    warning = Color(0xFFE9B04F),
    warningMuted = Color(0xFF3A2E19),
    overlay = rgba(0, 0, 0, 0.6f),
    ruby = Color(0xFFA9A196),
    tabBar = Color(0xFF1A1816),
    token = TokenPalette(
        newBg = rgba(240, 170, 50, 0.42f),
        newText = Color(0xFFFFF6E5),
        newFaintBg = rgba(240, 170, 50, 0.13f),
        newFaintUnderline = rgba(240, 170, 50, 0.55f),
        learningBg = rgba(96, 150, 240, 0.24f),
        learningUnderline = Color(0xFF6F9FF0),
        learningText = Color(0xFFF1EEE8),
        newOverlay = rgba(240, 170, 50, 0.42f),
        newFaintOverlay = rgba(240, 170, 50, 0.16f),
        learningOverlay = rgba(96, 150, 240, 0.34f),
        overlayStroke = rgba(255, 255, 255, 0.35f),
        pressedBg = rgba(240, 170, 50, 0.65f),
    ),
    levels = listOf(Color(0xFF5CC98B), Color(0xFF4CC2BC), Color(0xFF6F9FF0), Color(0xFFA889F0), Color(0xFFF0875F), Color(0xFF9AA0AA)),
    statuses = listOf(Color(0xFFE9B04F), Color(0xFF6F9FF0), Color(0xFF5CC98B), Color(0xFF8A8379)),
    ratings = listOf(Color(0xFFF07167), Color(0xFFE9B04F), Color(0xFF5CC98B), Color(0xFF86A6F0)),
)

/** Spacing scale (dp). */
object Space {
    val xxs = 2.dp
    val xs = 4.dp
    val sm = 8.dp
    val md = 12.dp
    val lg = 16.dp
    val xl = 24.dp
    val xxl = 32.dp
}

/** Corner radii. */
object Radius {
    val sm = 6.dp
    val md = 10.dp
    val lg = 16.dp
}

val LocalPalette = staticCompositionLocalOf { LightPalette }

/** The current palette (`Kotoba.colors.primary`…). */
object Kotoba {
    val colors: Palette
        @Composable @ReadOnlyComposable get() = LocalPalette.current
}

@Composable
fun KotobaTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val p = if (dark) DarkPalette else LightPalette
    val scheme = if (dark) {
        darkColorScheme(
            primary = p.primary, onPrimary = p.onPrimary, primaryContainer = p.primaryMuted, onPrimaryContainer = p.text,
            secondary = p.primary, onSecondary = p.onPrimary, secondaryContainer = p.primaryMuted, onSecondaryContainer = p.text,
            background = p.background, onBackground = p.text, surface = p.surface, onSurface = p.text,
            surfaceVariant = p.surfaceAlt, onSurfaceVariant = p.textSecondary, surfaceContainer = p.surface,
            surfaceContainerHigh = p.surfaceAlt, surfaceContainerHighest = p.surfacePressed, surfaceContainerLow = p.surface,
            surfaceContainerLowest = p.background, outline = p.border, outlineVariant = p.divider,
            error = p.danger, onError = p.onPrimary, errorContainer = p.dangerMuted, onErrorContainer = p.text,
        )
    } else {
        lightColorScheme(
            primary = p.primary, onPrimary = p.onPrimary, primaryContainer = p.primaryMuted, onPrimaryContainer = p.text,
            secondary = p.primary, onSecondary = p.onPrimary, secondaryContainer = p.primaryMuted, onSecondaryContainer = p.text,
            background = p.background, onBackground = p.text, surface = p.surface, onSurface = p.text,
            surfaceVariant = p.surfaceAlt, onSurfaceVariant = p.textSecondary, surfaceContainer = p.surface,
            surfaceContainerHigh = p.surfaceAlt, surfaceContainerHighest = p.surfacePressed, surfaceContainerLow = p.surface,
            surfaceContainerLowest = p.background, outline = p.border, outlineVariant = p.divider,
            error = p.danger, onError = p.onPrimary, errorContainer = p.dangerMuted, onErrorContainer = p.text,
        )
    }
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
