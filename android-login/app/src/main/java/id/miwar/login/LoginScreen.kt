package id.miwar.login

import android.content.Context
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MiWarApp(controller: LoginController) {
    val context = LocalContext.current
    LaunchedEffect(Unit) { controller.restore(context) }

    MiwarTheme {
        Scaffold(
            topBar = { CenterAlignedTopAppBar(title = { Text("Miunlock War") }) },
        ) { padding ->
            val state = controller.state
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(padding)
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    "Login akun Mi di perangkat ini, lalu kirim sesinya ke server.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )

                if (state.authToken.isNotEmpty()) {
                    DashboardCard(controller)
                }

                when {
                    state.authToken.isEmpty() -> AuthCard(controller)
                    state.session == null -> LoginCard(controller)
                    else -> ConnectedCards(controller, context)
                }

                if (state.loading) {
                    LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                }
                state.status?.let {
                    Text(it, style = MaterialTheme.typography.bodySmall)
                }
                state.error?.let {
                    Text(
                        it,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
        }

        val state = controller.state
        if (state.captcha != null) {
            CaptchaDialog(controller, context)
        }
        state.verifyOptions?.let { options ->
            VerifyDialog(controller, context, options)
        }
        if (state.codeSent) {
            CodeDialog(controller, context)
        }
    }
}

@Composable
private fun AuthCard(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current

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
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = state.authPassword,
                onValueChange = controller::updateAuthPassword,
                label = { Text("Password") },
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = { controller.submitAuth(context) },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(if (state.registerMode) "Daftar" else "Login")
            }
            TextButton(onClick = { controller.toggleAuthMode() }) {
                Text(
                    if (state.registerMode) {
                        "Sudah punya akun? Login"
                    } else {
                        "Belum punya akun? Daftar"
                    },
                )
            }
        }
    }
}

@Composable
private fun LoginCard(controller: LoginController) {
    val state = controller.state
    val context = LocalContext.current

    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Login akun Mi", style = MaterialTheme.typography.titleMedium)
            OutlinedTextField(
                value = state.username,
                onValueChange = controller::updateUsername,
                label = { Text("Akun Mi (email/HP/ID)") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = state.password,
                onValueChange = controller::updatePassword,
                label = { Text("Password") },
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = { controller.login(context) },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Login")
            }
        }
    }
}

@Composable
private fun ConnectedCards(controller: LoginController, context: Context) {
    val state = controller.state
    val userId = state.session?.userId ?: "-"

    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Surface(
                    shape = CircleShape,
                    color = MaterialTheme.colorScheme.primaryContainer,
                    modifier = Modifier.size(48.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(
                            "✓",
                            style = MaterialTheme.typography.titleLarge,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                }
                Column {
                    Text("Akun Mi terhubung", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "ID $userId · sesi siap dikirim",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Text(
                "Akun klien: ${state.email}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { controller.logout(context) }) {
                    Text("Ganti akun Mi")
                }
                TextButton(onClick = { controller.logoutClient(context) }) {
                    Text("Keluar")
                }
            }
        }
    }

    Card(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Kirim sesi", style = MaterialTheme.typography.titleMedium)
            Text(
                "Sesi Mi dikirim ke server. Admin memakai data ini untuk credit dan war.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Button(
                onClick = { controller.send() },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(if (state.loading) "Mengirim..." else "Kirim sesi ke server")
            }
        }
    }
}

@Composable
private fun DashboardCard(controller: LoginController) {
    val state = controller.state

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
                    )
                }
                TextButton(
                    onClick = { controller.refreshDashboard() },
                    enabled = !state.dashboardLoading,
                ) {
                    Text("Muat ulang")
                }
            }

            Text("Akun Mi", style = MaterialTheme.typography.titleMedium)
            if (state.accounts.isEmpty()) {
                Text(
                    "Belum ada akun. Login Mi lalu kirim sesi di atas.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            state.accounts.forEach { account ->
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(account.label, style = MaterialTheme.typography.titleSmall)
                            Text(
                                account.xiaomiUserId?.let { "ID $it" } ?: "Belum tertaut",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Button(
                            onClick = { controller.startWar(account.label) },
                            enabled = !state.dashboardLoading,
                        ) {
                            Text("War")
                        }
                    }
                    account.lastStatus?.let { status ->
                        Text(
                            "War terakhir: $status",
                            style = MaterialTheme.typography.bodySmall,
                        )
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

            Text(
                "War dijalankan pukul 00:00 GMT+8 (23:00 WIB).",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun CaptchaDialog(controller: LoginController, context: Context) {
    val state = controller.state
    var code by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = { controller.dismissCaptcha() },
        title = { Text("Kode captcha") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                state.captcha?.let { bitmap ->
                    Image(
                        bitmap = bitmap,
                        contentDescription = "Gambar captcha",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxWidth().height(80.dp),
                    )
                }
                if (state.captchaError) {
                    Text("Kode salah, coba lagi.", color = MaterialTheme.colorScheme.error)
                }
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text("Kode captcha") },
                    singleLine = true,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { controller.submitCaptcha(context, code) }) {
                Text("Kirim")
            }
        },
        dismissButton = {
            TextButton(onClick = { controller.dismissCaptcha() }) {
                Text("Batal")
            }
        },
    )
}

@Composable
private fun VerifyDialog(
    controller: LoginController,
    context: Context,
    options: List<Int>,
) {
    AlertDialog(
        onDismissRequest = { controller.dismissVerify() },
        title = { Text("Verifikasi 2 langkah") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Pilih metode verifikasi:")
                options.forEach { option ->
                    val label = when (option) {
                        4 -> "SMS ke HP"
                        8 -> "Email"
                        else -> "Metode $option"
                    }
                    OutlinedButton(
                        onClick = { controller.chooseVerify(context, option) },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(label)
                    }
                }
                if (options.isEmpty()) {
                    Text("Tidak ada metode verifikasi yang didukung.")
                }
            }
        },
        confirmButton = {},
        dismissButton = {
            TextButton(onClick = { controller.dismissVerify() }) {
                Text("Batal")
            }
        },
    )
}

@Composable
private fun CodeDialog(controller: LoginController, context: Context) {
    val state = controller.state
    var code by remember { mutableStateOf("") }
    val label = if (state.addressType == "EM") "email" else "HP"

    AlertDialog(
        onDismissRequest = { controller.dismissCode() },
        title = { Text("Kode verifikasi") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Masukkan kode yang dikirim ke $label.")
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text("Kode") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { controller.submitVerifyCode(context, code) }) {
                Text("Kirim")
            }
        },
        dismissButton = {
            TextButton(onClick = { controller.resendCode(context) }) {
                Text("Kirim ulang")
            }
        },
    )
}
