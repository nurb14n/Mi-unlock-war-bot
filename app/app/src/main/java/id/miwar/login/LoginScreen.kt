package id.miwar.login

import android.content.Context
import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MiWarApp(controller: LoginController) {
    val context = LocalContext.current
    val state = controller.state
    val snackbarHostState = remember { SnackbarHostState() }
    val scrollState = rememberScrollState()
    val bringIntoView = remember { BringIntoViewRequester() }
    var confirmLogout by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { controller.restore(context) }

    // Saat form tambah akun dibuka, gulirkan supaya langsung terlihat.
    LaunchedEffect(state.addingSession) {
        if (state.addingSession) {
            runCatching { bringIntoView.bringIntoView() }
        }
    }

    // Umpan balik global: satu pesan terakhir, tanpa menumpuk antrean.
    LaunchedEffect(state.status, state.error, state.loading) {
        if (!state.loading) {
            val message = state.error ?: state.status
            if (message != null) {
                snackbarHostState.showSnackbar(message)
                controller.clearMessage()
            }
        }
    }

    MiwarTheme {
        Scaffold(
            topBar = {
                CenterAlignedTopAppBar(
                    title = {
                        Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Text("Miunlock War")
                            if (state.authToken.isNotEmpty() && state.email.isNotEmpty()) {
                                Text(
                                    state.email,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    },
                    actions = {
                        if (state.authToken.isNotEmpty()) {
                            TextButton(onClick = { confirmLogout = true }) {
                                Text("Keluar")
                            }
                        }
                    },
                )
            },
            snackbarHost = { SnackbarHost(snackbarHostState) },
        ) { padding ->
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(padding)
                    .imePadding()
                    .verticalScroll(scrollState)
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (state.loading || state.dashboardLoading) {
                    LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                }

                if (state.authToken.isEmpty()) {
                    BrandHero()
                    AuthCard(controller)
                } else {
                    DashboardCard(controller)
                    if (state.sessions.isNotEmpty()) {
                        MiAccountsCard(controller)
                    }
                    if (state.sessions.isEmpty() || state.addingSession) {
                        LoginCard(
                            controller,
                            modifier = Modifier.bringIntoViewRequester(bringIntoView),
                        )
                    }
                }
            }
        }

        if (state.captcha != null) {
            CaptchaDialog(controller)
        }
        state.verifyOptions?.let { options -> VerifyDialog(controller, options) }
        if (state.codeSent) {
            CodeDialog(controller)
        }

        if (confirmLogout) {
            AlertDialog(
                onDismissRequest = { confirmLogout = false },
                title = { Text("Keluar akun") },
                text = { Text("Keluar dari akun klien? Sesi Mi di perangkat ini juga akan dihapus.") },
                confirmButton = {
                    TextButton(
                        onClick = {
                            confirmLogout = false
                            controller.logoutClient(context)
                        },
                    ) { Text("Keluar") }
                },
                dismissButton = {
                    TextButton(onClick = { confirmLogout = false }) { Text("Batal") }
                },
            )
        }
    }
}

@Composable
private fun BrandHero() {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 12.dp, bottom = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Surface(
            shape = CircleShape,
            color = MaterialTheme.colorScheme.primaryContainer,
            modifier = Modifier.size(72.dp),
        ) {
            Image(
                painter = painterResource(R.drawable.ic_launcher_foreground),
                contentDescription = null,
                colorFilter = ColorFilter.tint(MaterialTheme.colorScheme.primary),
                modifier = Modifier
                    .padding(12.dp)
                    .fillMaxSize(),
            )
        }
        Text("Miunlock War", style = MaterialTheme.typography.headlineSmall)
        Text(
            "Login akun Mi, kirim sesinya, lalu jadwalkan war.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            "v${BuildConfig.VERSION_NAME}",
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun AuthCard(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    var passwordVisible by remember { mutableStateOf(false) }

    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                if (state.registerMode) "Daftar akun klien" else "Login akun klien",
                style = MaterialTheme.typography.titleMedium,
            )
            OutlinedTextField(
                value = state.authEmail,
                onValueChange = controller::updateAuthEmail,
                label = { Text("Email") },
                singleLine = true,
                enabled = !state.loading,
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Email,
                    imeAction = ImeAction.Next,
                ),
                keyboardActions = KeyboardActions(
                    onNext = { focusManager.moveFocus(FocusDirection.Down) },
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = state.authPassword,
                onValueChange = controller::updateAuthPassword,
                label = { Text("Password") },
                singleLine = true,
                enabled = !state.loading,
                visualTransformation = if (passwordVisible) {
                    VisualTransformation.None
                } else {
                    PasswordVisualTransformation()
                },
                trailingIcon = {
                    TextButton(
                        onClick = { passwordVisible = !passwordVisible },
                        contentPadding = PaddingValues(horizontal = 8.dp),
                    ) {
                        Text(
                            if (passwordVisible) "Sembunyi" else "Lihat",
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                },
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Password,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(
                    onDone = {
                        focusManager.clearFocus()
                        controller.submitAuth(context)
                    },
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = {
                    focusManager.clearFocus()
                    controller.submitAuth(context)
                },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    when {
                        state.loading -> "Memproses..."
                        state.registerMode -> "Daftar"
                        else -> "Masuk"
                    },
                )
            }
            TextButton(
                onClick = { controller.toggleAuthMode() },
                enabled = !state.loading,
                modifier = Modifier.align(Alignment.CenterHorizontally),
            ) {
                Text(
                    if (state.registerMode) {
                        "Sudah punya akun? Masuk"
                    } else {
                        "Belum punya akun? Daftar"
                    },
                )
            }
        }
    }
}

@Composable
private fun LoginCard(controller: LoginController, modifier: Modifier = Modifier) {
    val state = controller.state
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    var passwordVisible by remember { mutableStateOf(false) }

    Card(modifier = modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                if (state.addingSession) "Tambah akun Mi" else "Login akun Mi",
                style = MaterialTheme.typography.titleMedium,
            )
            Text(
                "Kode verifikasi diminta bila akun memakai 2FA.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedTextField(
                value = state.username,
                onValueChange = controller::updateUsername,
                label = { Text("Akun Mi (email/HP/ID)") },
                singleLine = true,
                enabled = !state.loading,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Next),
                keyboardActions = KeyboardActions(
                    onNext = { focusManager.moveFocus(FocusDirection.Down) },
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = state.password,
                onValueChange = controller::updatePassword,
                label = { Text("Password Mi") },
                singleLine = true,
                enabled = !state.loading,
                visualTransformation = if (passwordVisible) {
                    VisualTransformation.None
                } else {
                    PasswordVisualTransformation()
                },
                trailingIcon = {
                    TextButton(
                        onClick = { passwordVisible = !passwordVisible },
                        contentPadding = PaddingValues(horizontal = 8.dp),
                    ) {
                        Text(
                            if (passwordVisible) "Sembunyi" else "Lihat",
                            style = MaterialTheme.typography.labelMedium,
                        )
                    }
                },
                keyboardOptions = KeyboardOptions(
                    keyboardType = KeyboardType.Password,
                    imeAction = ImeAction.Done,
                ),
                keyboardActions = KeyboardActions(
                    onDone = {
                        focusManager.clearFocus()
                        controller.login(context)
                    },
                ),
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = {
                    focusManager.clearFocus()
                    controller.login(context)
                },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(if (state.loading) "Memproses..." else "Masuk akun Mi")
            }
            if (state.addingSession) {
                TextButton(
                    onClick = { controller.cancelAdd() },
                    enabled = !state.loading,
                    modifier = Modifier.align(Alignment.CenterHorizontally),
                ) {
                    Text("Batal")
                }
            }
        }
    }
}

@Composable
private fun MiAccountsCard(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current

    Card(modifier = Modifier.fillMaxWidth().animateContentSize()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Akun Mi di perangkat",
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    "${state.sessions.size}/${state.maxAccounts}",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            state.sessions.forEachIndexed { index, stored ->
                if (index > 0) HorizontalDivider()
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                stored.hint.ifBlank { "ID ${stored.userId}" },
                                style = MaterialTheme.typography.titleSmall,
                            )
                            Text(
                                "Akun ${index + 1}/${state.maxAccounts} · ID ${stored.userId}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        if (stored.sent) {
                            Pill("Terkirim", MaterialTheme.colorScheme.tertiary)
                        } else {
                            Button(
                                onClick = { controller.send(context, stored.userId) },
                                enabled = !state.loading,
                            ) {
                                if (state.sendingUserId == stored.userId) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(16.dp),
                                        strokeWidth = 2.dp,
                                        color = MaterialTheme.colorScheme.onPrimary,
                                    )
                                } else {
                                    Text("Kirim")
                                }
                            }
                        }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            if (stored.sent) {
                                "Sesi sudah dikirim ke server."
                            } else {
                                "Sesi belum dikirim."
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(
                            onClick = { controller.removeSession(context, stored.userId) },
                            enabled = !state.loading,
                            contentPadding = PaddingValues(horizontal = 8.dp),
                        ) {
                            Text(
                                "Hapus",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.error,
                            )
                        }
                    }
                }
            }
            OutlinedButton(
                onClick = { controller.addAccount() },
                enabled = state.sessions.size < state.maxAccounts &&
                    !state.loading && !state.addingSession,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    if (state.sessions.size < state.maxAccounts) {
                        "Tambah akun Mi"
                    } else {
                        "Batas ${state.maxAccounts} akun tercapai"
                    },
                )
            }
        }
    }
}

@Composable
private fun DashboardCard(controller: LoginController) {
    val state = controller.state
    var warTarget by remember { mutableStateOf<String?>(null) }
    var renameTarget by remember { mutableStateOf<ClientAccount?>(null) }
    var deleteTarget by remember { mutableStateOf<ClientAccount?>(null) }

    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        "Saldo credit",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        "${state.credits} credit",
                        style = MaterialTheme.typography.headlineSmall,
                        color = if (state.credits > 0) {
                            MaterialTheme.colorScheme.primary
                        } else {
                            MaterialTheme.colorScheme.onSurface
                        },
                    )
                }
                TextButton(
                    onClick = { controller.refreshDashboard() },
                    enabled = !state.dashboardLoading,
                ) {
                    Text(if (state.dashboardLoading) "Memuat..." else "Muat ulang")
                }
            }
            if (state.credits <= 0) {
                Text(
                    "Credit diisi admin. Setiap war memakai 1 credit.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            HorizontalDivider()
            Text("Akun Mi", style = MaterialTheme.typography.titleMedium)
            if (state.accounts.isEmpty()) {
                Text(
                    "Belum ada akun terhubung. Login akun Mi di bawah lalu kirim sesinya.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            state.accounts.forEachIndexed { index, account ->
                if (index > 0) HorizontalDivider()
                AccountRow(
                    account = account,
                    canWar = state.credits > 0,
                    busy = state.dashboardLoading,
                    onWar = { warTarget = account.label },
                    onRename = { renameTarget = account },
                    onDelete = { deleteTarget = account },
                )
            }

            Text(
                "War berjalan pukul 00:00 GMT+8 (23:00 WIB).",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }

    warTarget?.let { label ->
        AlertDialog(
            onDismissRequest = { warTarget = null },
            title = { Text("Jadwalkan war") },
            text = { Text("Jalankan war untuk akun \"$label\" malam ini? 1 credit akan ditahan.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        warTarget = null
                        controller.startWar(label)
                    },
                ) { Text("Jadwalkan") }
            },
            dismissButton = {
                TextButton(onClick = { warTarget = null }) { Text("Batal") }
            },
        )
    }

    renameTarget?.let { account ->
        var name by remember(account.label) { mutableStateOf(account.label) }
        AlertDialog(
            onDismissRequest = { renameTarget = null },
            title = { Text("Ganti nama akun") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = name,
                        onValueChange = { name = it },
                        label = { Text("Nama akun") },
                        singleLine = true,
                    )
                    Text(
                        "Maksimal 32 karakter. Kirim ulang sesi Mi akan menyinkronkan label dengan email/HP/ID akun.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val target = account.label
                        renameTarget = null
                        controller.renameAccount(target, name)
                    },
                    enabled = name.isNotBlank() && name.trim() != account.label,
                ) { Text("Simpan") }
            },
            dismissButton = {
                TextButton(onClick = { renameTarget = null }) { Text("Batal") }
            },
        )
    }

    deleteTarget?.let { account ->
        AlertDialog(
            onDismissRequest = { deleteTarget = null },
            title = { Text("Hapus akun") },
            text = {
                Text(
                    "Hapus akun \"${account.label}\"? Sesi tersimpan dan riwayat war akun ini ikut terhapus. " +
                        "Akun Mi bisa ditautkan ulang nanti.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val target = account.label
                        deleteTarget = null
                        controller.removeAccount(target)
                    },
                ) { Text("Hapus", color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = {
                TextButton(onClick = { deleteTarget = null }) { Text("Batal") }
            },
        )
    }
}

@Composable
private fun AccountRow(
    account: ClientAccount,
    canWar: Boolean,
    busy: Boolean,
    onWar: () -> Unit,
    onRename: () -> Unit,
    onDelete: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    account.label,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    account.xiaomiUserId?.let { "ID $it" } ?: "Belum tertaut",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            val warActive = account.lastStatus == "reserved" ||
                account.lastStatus == "sent" ||
                account.lastStatus == "unknown"
            Button(onClick = onWar, enabled = !busy && canWar && !warActive) {
                Text("War")
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            TextButton(
                onClick = onRename,
                enabled = !busy,
                contentPadding = PaddingValues(horizontal = 8.dp),
            ) { Text("Ganti nama", style = MaterialTheme.typography.labelMedium) }
            TextButton(
                onClick = onDelete,
                enabled = !busy,
                contentPadding = PaddingValues(horizontal = 8.dp),
            ) {
                Text(
                    "Hapus",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
        account.lastStatus?.let { status ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                StatusPill(status)
                formatWarDate(account.warDate)?.let {
                    Text(
                        it,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        account.lastMessage?.takeIf { it.isNotBlank() }?.let { message ->
            Text(
                message.take(200),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun Pill(text: String, color: Color) {
    Surface(shape = MaterialTheme.shapes.small, color = color.copy(alpha = 0.12f)) {
        Text(
            text,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp),
            style = MaterialTheme.typography.labelSmall,
            color = color,
        )
    }
}

@Composable
private fun StatusPill(status: String) {
    val color = when (status) {
        "reserved", "sent" -> MaterialTheme.colorScheme.primary
        "success" -> MaterialTheme.colorScheme.tertiary
        "failed" -> MaterialTheme.colorScheme.error
        else -> MaterialTheme.colorScheme.outline
    }
    val label = when (status) {
        "reserved" -> "Terjadwal"
        "sent" -> "Terkirim"
        "success" -> "Berhasil"
        "failed" -> "Gagal"
        "unknown" -> "Tidak pasti"
        else -> status
    }
    Pill(label, color)
}

private fun formatWarDate(date: String?): String? {
    val parts = date?.split('-') ?: return null
    if (parts.size != 3) return date
    val months = listOf(
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun",
        "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    )
    val month = parts[1].toIntOrNull()?.minus(1)?.let(months::getOrNull) ?: return date
    return "${parts[2].toIntOrNull() ?: parts[2]} $month ${parts[0]}"
}

@Composable
private fun CaptchaDialog(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current
    val focusRequester = remember { FocusRequester() }
    var code by remember { mutableStateOf("") }

    LaunchedEffect(Unit) { focusRequester.requestFocus() }

    AlertDialog(
        onDismissRequest = { if (!state.loading) controller.dismissCaptcha() },
        title = { Text("Kode captcha") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                state.captcha?.let { bitmap ->
                    Image(
                        bitmap = bitmap,
                        contentDescription = "Gambar captcha",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(96.dp),
                    )
                }
                if (state.captchaError) {
                    Text(
                        "Kode salah, coba lagi.",
                        color = MaterialTheme.colorScheme.error,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text("Kode captcha") },
                    singleLine = true,
                    enabled = !state.loading,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(
                        onDone = { controller.submitCaptcha(context, code) },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(focusRequester),
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = { controller.submitCaptcha(context, code) },
                enabled = code.isNotBlank() && !state.loading,
            ) { Text("Kirim") }
        },
        dismissButton = {
            TextButton(
                onClick = { controller.dismissCaptcha() },
                enabled = !state.loading,
            ) { Text("Batal") }
        },
    )
}

@Composable
private fun VerifyDialog(controller: LoginController, options: List<Int>) {
    val state = controller.state
    val context = LocalContext.current

    AlertDialog(
        onDismissRequest = { if (!state.loading) controller.dismissVerify() },
        title = { Text("Verifikasi 2 langkah") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (options.isEmpty()) {
                    Text("Tidak ada metode verifikasi yang didukung.")
                } else {
                    Text("Pilih metode untuk menerima kode:")
                    options.forEach { option ->
                        val label = when (option) {
                            4 -> "SMS ke HP"
                            8 -> "Email"
                            else -> "Metode $option"
                        }
                        TextButton(
                            onClick = { controller.chooseVerify(context, option) },
                            enabled = !state.loading,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(label)
                        }
                    }
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(
                onClick = { controller.dismissVerify() },
                enabled = !state.loading,
            ) { Text("Batal") }
        },
    )
}

@Composable
private fun CodeDialog(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current
    val focusRequester = remember { FocusRequester() }
    var code by remember { mutableStateOf("") }
    var seconds by remember { mutableIntStateOf(state.remaining ?: 0) }
    val label = if (state.addressType == "EM") "email" else "HP"

    LaunchedEffect(Unit) { focusRequester.requestFocus() }
    LaunchedEffect(state.remaining) {
        seconds = state.remaining ?: 0
        while (seconds > 0) {
            delay(1000)
            seconds--
        }
    }

    AlertDialog(
        onDismissRequest = { if (!state.loading) controller.dismissCode() },
        title = { Text("Kode verifikasi") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Masukkan kode yang dikirim ke $label.")
                state.error?.let {
                    Text(
                        it,
                        color = MaterialTheme.colorScheme.error,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text("Kode") },
                    singleLine = true,
                    enabled = !state.loading,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Number,
                        imeAction = ImeAction.Done,
                    ),
                    keyboardActions = KeyboardActions(
                        onDone = { controller.submitVerifyCode(context, code) },
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .focusRequester(focusRequester),
                )
            }
        },
        confirmButton = {
            TextButton(
                onClick = { controller.submitVerifyCode(context, code) },
                enabled = code.isNotBlank() && !state.loading,
            ) { Text("Kirim") }
        },
        dismissButton = {
            TextButton(
                onClick = { controller.resendCode(context) },
                enabled = seconds <= 0 && !state.loading,
            ) {
                Text(if (seconds > 0) "Kirim ulang (${seconds}s)" else "Kirim ulang")
            }
        },
    )
}
