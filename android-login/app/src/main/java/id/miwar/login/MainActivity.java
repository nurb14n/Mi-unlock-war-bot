package id.miwar.login;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.os.Bundle;
import android.text.InputType;
import android.util.Base64;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.CookieHandler;
import java.net.CookiePolicy;
import java.net.CookieStore;
import java.net.HttpCookie;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.HashMap;
import java.util.Map;

import javax.crypto.Cipher;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/**
 * Login akun Mi di WebView lokal, ambil service token dari HP, lalu kirim
 * keduanya (terenkripsi) ke bot Telegram.
 *
 * <p>Format ciphertext sama dengan SessionCipher di server Rust:
 * {@code [versi=1][nonce 12 byte][AES-GCM ciphertext+tag]}.
 */
public class MainActivity extends Activity {
    private static final String LOGIN_URL =
            "https://account.xiaomi.com/pass/serviceLogin?sid=18n_bbs_global";
    private static final String COOKIE_URL = "https://account.xiaomi.com/";
    private static final String KEY_CONTEXT = "miwar-pair:v1:";
    private static final String PREFS = "miwar";
    private static final int PAIR_ID_LENGTH = 6;

    private WebView webView;
    private EditText codeInput;
    private TextView status;
    private Button sendButton;
    private SharedPreferences prefs;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = dp(12);
        root.setPadding(pad, pad, pad, pad);

        TextView title = new TextView(this);
        title.setText("MiWar Login");
        title.setTextSize(20);
        title.setTextColor(Color.BLACK);
        root.addView(title);

        codeInput = new EditText(this);
        codeInput.setHint("Kode pairing dari bot (/pair)");
        codeInput.setSingleLine(true);
        codeInput.setInputType(InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        codeInput.setText(prefs.getString("code", ""));
        root.addView(codeInput, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        status = new TextView(this);
        status.setText("Login akun Mi di bawah, lalu tekan Kirim sesi.");
        root.addView(status);

        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);

        Button checkButton = new Button(this);
        checkButton.setText("Cek sesi");
        checkButton.setOnClickListener(v -> refreshSessionState(true));
        buttons.addView(checkButton);

        sendButton = new Button(this);
        sendButton.setText("Kirim sesi");
        sendButton.setEnabled(false);
        sendButton.setOnClickListener(v -> sendSession());
        buttons.addView(sendButton);

        Button logoutButton = new Button(this);
        logoutButton.setText("Logout");
        logoutButton.setOnClickListener(v -> {
            CookieManager.getInstance().removeAllCookies(null);
            CookieManager.getInstance().flush();
            webView.loadUrl(LOGIN_URL);
            refreshSessionState(false);
        });
        buttons.addView(logoutButton);

        root.addView(buttons);

        webView = new WebView(this);
        webView.getSettings().setJavaScriptEnabled(true);
        webView.getSettings().setDomStorageEnabled(true);
        // Hilangkan penanda "wv" agar halaman login tidak menolak WebView.
        webView.getSettings().setUserAgentString(
                "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 "
                        + "(KHTML, like Gecko) Chrome/126.0.0.0 Mobile Safari/537.36");
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                refreshSessionState(false);
            }
        });
        root.addView(webView, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);

        CookieManager cookieManager = CookieManager.getInstance();
        cookieManager.setAcceptCookie(true);
        cookieManager.setAcceptThirdPartyCookies(webView, true);
        webView.loadUrl(LOGIN_URL);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private Map<String, String> cookies() {
        String header = CookieManager.getInstance().getCookie(COOKIE_URL);
        Map<String, String> result = new HashMap<>();
        if (header == null) {
            return result;
        }
        for (String pair : header.split(";")) {
            int index = pair.indexOf('=');
            if (index > 0) {
                result.put(pair.substring(0, index).trim(), pair.substring(index + 1).trim());
            }
        }
        return result;
    }

    /** @return {userId, passToken, deviceId} atau null bila belum lengkap. */
    private String[] sessionValues() {
        Map<String, String> cookies = cookies();
        String userId = cookies.get("userId");
        String passToken = cookies.get("passToken");
        String deviceId = cookies.get("deviceId");
        if (userId == null || passToken == null || deviceId == null) {
            return null;
        }
        return new String[] {userId, passToken, deviceId};
    }

    private void refreshSessionState(boolean notify) {
        boolean ready = sessionValues() != null;
        sendButton.setEnabled(ready);
        if (ready) {
            status.setText("Sesi terdeteksi. Masukkan kode pairing lalu kirim.");
        } else {
            status.setText("Belum login. Selesaikan login akun Mi di halaman atas.");
            if (notify) {
                Toast.makeText(this, "Cookie login belum lengkap", Toast.LENGTH_SHORT).show();
            }
        }
    }

    private void sendSession() {
        final String[] values = sessionValues();
        if (values == null) {
            refreshSessionState(true);
            return;
        }

        String code = codeInput.getText().toString().trim();
        String normalized = code.replaceAll("[^A-Za-z0-9]", "").toUpperCase();
        if (normalized.length() < PAIR_ID_LENGTH + 1) {
            Toast.makeText(this, "Kode pairing belum diisi", Toast.LENGTH_SHORT).show();
            return;
        }
        final String pairId = normalized.substring(0, PAIR_ID_LENGTH);
        final String normalizedCode = normalized;
        prefs.edit().putString("code", code).apply();

        sendButton.setEnabled(false);
        status.setText("Mengambil service token dari server Mi...");
        new Thread(() -> {
            Map<String, String> serviceCookies = new HashMap<>();
            String warning = "";
            try {
                serviceCookies = fetchServiceCookies(values[0], values[1], values[2]);
            } catch (Exception error) {
                warning = error.getMessage() == null ? error.toString() : error.getMessage();
            }
            final Map<String, String> cookies = serviceCookies;
            final String serviceWarning = warning;
            runOnUiThread(() -> shareSession(
                    values, pairId, normalizedCode, cookies, serviceWarning));
        }).start();
    }

    /**
     * Tukar passtoken menjadi service token langsung dari HP, memakai cookie
     * store java.net agar Set-Cookie dari setiap redirect tertangkap.
     */
    private Map<String, String> fetchServiceCookies(
            String userId, String passToken, String deviceId) throws Exception {
        java.net.CookieManager cookieManager =
                new java.net.CookieManager(null, CookiePolicy.ACCEPT_ALL);
        CookieHandler.setDefault(cookieManager);

        URI account = URI.create("https://account.xiaomi.com/");
        CookieStore store = cookieManager.getCookieStore();
        store.add(account, new HttpCookie("deviceId", deviceId));
        store.add(account, new HttpCookie("passToken", passToken));
        store.add(account, new HttpCookie("userId", userId));

        String loginBody = httpGet(
                "https://account.xiaomi.com/pass/serviceLogin?sid=18n_bbs_global&_json=true");
        JSONObject login = new JSONObject(stripPrefix(loginBody));
        String nonce = login.getString("nonce");
        String ssecurity = login.getString("ssecurity");
        String location = login.getString("location");

        String sign = percentEncode(Base64.encodeToString(
                MessageDigest.getInstance("SHA-1")
                        .digest(("nonce=" + nonce + "&" + ssecurity)
                                .getBytes(StandardCharsets.UTF_8)),
                Base64.NO_WRAP));
        httpGet(location + (location.contains("?") ? "&" : "?") + "clientSign=" + sign);

        Map<String, String> result = new HashMap<>();
        for (HttpCookie cookie : store.getCookies()) {
            result.put(cookie.getName(), cookie.getValue());
        }
        return result;
    }

    private static String httpGet(String url) throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setRequestMethod("GET");
        connection.setConnectTimeout(15000);
        connection.setReadTimeout(20000);
        connection.setInstanceFollowRedirects(true);
        connection.setRequestProperty("Accept", "application/json;charset=UTF-8");
        connection.setRequestProperty("Accept-Language", "en-US,en;q=0.9");

        try (InputStream input = connection.getInputStream()) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            int read;
            while ((read = input.read(buffer)) != -1) {
                output.write(buffer, 0, read);
            }
            return output.toString("UTF-8");
        } finally {
            connection.disconnect();
        }
    }

    private static String stripPrefix(String body) {
        String prefix = "&&&START&&&";
        return body.startsWith(prefix) ? body.substring(prefix.length()) : body;
    }

    private static String percentEncode(String input) {
        StringBuilder out = new StringBuilder();
        for (byte raw : input.getBytes(StandardCharsets.UTF_8)) {
            int value = raw & 0xff;
            boolean safe = (value >= 'A' && value <= 'Z')
                    || (value >= 'a' && value <= 'z')
                    || (value >= '0' && value <= '9')
                    || value == '-' || value == '_' || value == '.' || value == '~'
                    || value == '/';
            if (safe) {
                out.append((char) value);
            } else {
                out.append('%').append(String.format("%02X", value));
            }
        }
        return out.toString();
    }

    private void shareSession(
            String[] values,
            String pairId,
            String normalizedCode,
            Map<String, String> serviceCookies,
            String serviceWarning) {
        sendButton.setEnabled(true);

        try {
            JSONObject session = new JSONObject();
            session.put("user_id", values[0]);
            session.put("pass_token", values[1]);
            session.put("device_id", values[2]);

            JSONObject bundle = new JSONObject();
            bundle.put("session", session);
            bundle.put("service_cookies", new JSONObject(serviceCookies));
            bundle.put("service_obtained_at_ms", System.currentTimeMillis());

            byte[] key = MessageDigest.getInstance("SHA-256")
                    .digest((KEY_CONTEXT + normalizedCode).getBytes(StandardCharsets.UTF_8));
            byte[] nonce = new byte[12];
            new SecureRandom().nextBytes(nonce);

            Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, new SecretKeySpec(key, "AES"),
                    new GCMParameterSpec(128, nonce));
            byte[] ciphertext = cipher.doFinal(
                    bundle.toString().getBytes(StandardCharsets.UTF_8));

            byte[] payload = new byte[1 + nonce.length + ciphertext.length];
            payload[0] = 1;
            System.arraycopy(nonce, 0, payload, 1, nonce.length);
            System.arraycopy(ciphertext, 0, payload, 1 + nonce.length, ciphertext.length);

            String message = "MISESSION:" + pairId + ":"
                    + Base64.encodeToString(payload, Base64.NO_WRAP);

            if (!serviceWarning.isEmpty()) {
                status.setText("Service token gagal diambil (" + serviceWarning
                        + "). Sesi passtoken tetap dikirim.");
            } else if (serviceCookies.isEmpty()) {
                status.setText("Service token kosong. Hanya sesi passtoken yang dikirim.");
            } else {
                status.setText("Service token diterima. Pilih chat bot Telegram.");
            }

            Intent share = new Intent(Intent.ACTION_SEND);
            share.setType("text/plain");
            share.putExtra(Intent.EXTRA_TEXT, message);
            startActivity(Intent.createChooser(share, "Kirim sesi ke bot Telegram"));
        } catch (Exception error) {
            Toast.makeText(this, "Gagal menyiapkan sesi: " + error.getMessage(),
                    Toast.LENGTH_LONG).show();
        }
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.destroy();
        }
        super.onDestroy();
    }
}
