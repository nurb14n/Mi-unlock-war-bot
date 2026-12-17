package id.miwar.login

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

// Orange brand Xiaomi dipakai pada container; warna primary light digelapkan
// agar teks putih di atasnya tetap lolos kontras WCAG AA (>= 4.5:1).
private val OrangeContainer = Color(0xFFFFE0CC)
private val Ink = Color(0xFF1F1F1F)

private val LightColors = lightColorScheme(
    primary = Color(0xFFC45000),
    onPrimary = Color.White,
    primaryContainer = OrangeContainer,
    onPrimaryContainer = Ink,
    secondary = Color(0xFF6D4C41),
    tertiary = Color(0xFF2E7D32),
    tertiaryContainer = Color(0xFFD7F0D8),
    background = Color(0xFFF8F8F8),
    surface = Color.White,
    onSurface = Ink,
    surfaceVariant = Color(0xFFF1F1F1),
    onSurfaceVariant = Color(0xFF5F6368),
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFFFFB68A),
    onPrimary = Color(0xFF4A2000),
    primaryContainer = Color(0xFF6B2E00),
    onPrimaryContainer = OrangeContainer,
    secondary = Color(0xFFD7B8AD),
    tertiary = Color(0xFF8BD48F),
    tertiaryContainer = Color(0xFF1B4D1F),
    background = Color(0xFF121212),
    surface = Color(0xFF1C1C1C),
    onSurface = Color(0xFFEDEDED),
    surfaceVariant = Color(0xFF2A2A2A),
    onSurfaceVariant = Color(0xFFB9BEC4),
)

@Composable
fun MiwarTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) DarkColors else LightColors,
        shapes = Shapes(
            extraSmall = RoundedCornerShape(6.dp),
            small = RoundedCornerShape(8.dp),
            medium = RoundedCornerShape(12.dp),
            large = RoundedCornerShape(16.dp),
            extraLarge = RoundedCornerShape(24.dp),
        ),
        content = content,
    )
}
