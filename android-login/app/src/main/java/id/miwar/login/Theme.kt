package id.miwar.login

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val XiaomiOrange = Color(0xFFFF6900)
private val OrangeContainer = Color(0xFFFFE0CC)
private val Ink = Color(0xFF1F1F1F)

private val LightColors = lightColorScheme(
    primary = XiaomiOrange,
    onPrimary = Color.White,
    primaryContainer = OrangeContainer,
    onPrimaryContainer = Ink,
    secondary = Color(0xFF6D4C41),
    background = Color(0xFFF8F8F8),
    surface = Color.White,
    onSurface = Ink,
    surfaceVariant = Color(0xFFF1F1F1),
    onSurfaceVariant = Color(0xFF5F6368),
)

@Composable
fun MiwarTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = LightColors, content = content)
}
