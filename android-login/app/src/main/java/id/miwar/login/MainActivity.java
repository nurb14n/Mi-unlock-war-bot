package id.miwar.login;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.util.Base64;
import android.util.Log;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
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
    private static final String TAG = "MiWarLogin";
    private static final String BOT_USERNAME = "miunlockara_bot";
    private static final String SGP_URL = "https://sgp-api.buy.mi.com/";
    private static final String SERVICE_LOGIN_JSON =
            "https://account.xiaomi.com/pass/serviceLogin?sid=18n_bbs_global&_json=true";
    private static final int PAIR_ID_LENGTH = 6;

    private boolean showingSuccess = false;
    private WebView webView;
    private String capturedServiceToken = null;
    /** 0 idle, 1 ambil location dari JSON, 2 tunggu cookie token. */
    private int webViewTokenState = 0;
    private boolean pendingStateTest = false;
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
        // Hasil tes bisa diseleksi dan di-copy.
        status.setTextIsSelectable(true);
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
            showingSuccess = false;
            webView.loadUrl(LOGIN_URL);
            refreshSessionState(false);
        });
        buttons.addView(logoutButton);

        root.addView(buttons);

        LinearLayout debugButtons = new LinearLayout(this);
        debugButtons.setOrientation(LinearLayout.HORIZONTAL);
        Button testTokenButton = new Button(this);
        testTokenButton.setText("Tes token");
        testTokenButton.setOnClickListener(v -> testServiceToken());
        debugButtons.addView(testTokenButton);

        Button fetchTokenButton = new Button(this);
        fetchTokenButton.setText("Ambil token");
        fetchTokenButton.setOnClickListener(v -> {
            webViewTokenState = 1;
            webView.loadUrl(SERVICE_LOGIN_JSON);
        });
        debugButtons.addView(fetchTokenButton);

        Button testStateButton = new Button(this);
        testStateButton.setText("Tes state");
        testStateButton.setOnClickListener(v -> {
            pendingStateTest = true;
            webView.loadUrl(
                    "https://sgp-api.buy.mi.com/bbs/api/global/user/bl-switch/state");
        });
        debugButtons.addView(testStateButton);
        root.addView(debugButtons);

        webView = new WebView(this);
        webView.getSettings().setJavaScriptEnabled(true);
        webView.getSettings().setDomStorageEnabled(true);
        // Hilangkan penanda "wv" agar halaman login tidak menolak WebView.
        webView.getSettings().setUserAgentString(
                "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 "
                        + "(KHTML, like Gecko) Chrome/126.0.0.0 Mobile Safari/537.36");
        webView.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                String scheme = request.getUrl().getScheme();
                return !("http".equals(scheme) || "https".equals(scheme));
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                Log.i(TAG, "onPageFinished: " + url + " cookies=[" + String.join(
                        ",", cookies().keySet()) + "]");
                if (webViewTokenState == 1) {
                    captureLoginLocation();
                    return;
                }
                if (pendingStateTest) {
                    pendingStateTest = false;
                    captureStateTest();
                    return;
                }
                if (url.startsWith("data:") || webViewTokenState == 2) {
                    return;
                }
                if (sessionValues() != null) {
                    if (!showingSuccess) {
                        showingSuccess = true;
                        view.stopLoading();
                        view.loadData(
                                "<html><body><h3>Login berhasil</h3>"
                                        + "<p>Sesi terdeteksi. Masukkan kode pairing di atas "
                                        + "lalu tekan Kirim sesi.</p></body></html>",
                                "text/html", "utf-8");
                    }
                    status.setText("Login berhasil: sesi terdeteksi.");
                    sendButton.setEnabled(true);
                } else {
                    status.setText("Halaman terakhir: " + url
                            + "\nSesi belum lengkap; lanjutkan login.");
                    refreshSessionState(false);
                }
            }

            @Override
            public void onReceivedError(
                    WebView view, WebResourceRequest request, WebResourceError error) {
                if (request.isForMainFrame()) {
                    Log.w(TAG, "error " + error.getErrorCode() + " di " + request.getUrl());
                }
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
        return cookiesFor(COOKIE_URL);
    }

    private Map<String, String> cookiesFor(String url) {
        String header = CookieManager.getInstance().getCookie(url);
        Map<String, String> result = new HashMap<>();
        if (header == null) {
            return result;
        }
        Map<String, Integer> counts = new HashMap<>();
        for (String pair : header.split(";")) {
            int index = pair.indexOf('=');
            if (index > 0) {
                String name = pair.substring(0, index).trim();
                result.put(name, pair.substring(index + 1).trim());
                counts.merge(name, 1, Integer::sum);
            }
        }
        StringBuilder duplicates = new StringBuilder();
        for (Map.Entry<String, Integer> entry : counts.entrySet()) {
            if (entry.getValue() > 1) {
                duplicates.append(entry.getKey()).append(':')
                        .append(entry.getValue()).append(',');
            }
        }
        if (duplicates.length() > 0) {
            Log.w(TAG, "cookie duplikat=[" + duplicates + "] untuk " + url);
        }
        return result;
    }

    /** Ambil field `location` dari respons JSON serviceLogin di WebView. */
    private void captureLoginLocation() {
        webViewTokenState = 0;
        webView.evaluateJavascript(
                "(function(){var t=document.body?document.body.innerText:'';"
                        + "t=t.replace(/^&&&START&&&/,'');"
                        + "try{var o=JSON.parse(t);return o.location||'';}"
                        + "catch(e){return '';}})()",
                value -> {
                    String location = "";
                    try {
                        location = String.valueOf(new org.json.JSONTokener(value).nextValue());
                    } catch (Exception ignored) {
                        // biarkan kosong
                    }
                    if (location.isEmpty() || "null".equals(location)) {
                        Log.w(TAG, "location kosong dari serviceLogin WebView");
                        status.setText("Gagal membaca location dari serviceLogin.");
                        return;
                    }
                    Log.i(TAG, "mengikuti location WebView untuk mengambil token");
                    webViewTokenState = 2;
                    webView.loadUrl(location);
                    awaitToken(20);
                });
    }

    /** Cek apakah cookie sesi web bisa memanggil API Mi Community. */
    private void captureStateTest() {
        webView.evaluateJavascript(
                "(function(){var t=document.body?document.body.innerText:'';"
                        + "try{var o=JSON.parse(t);var d=o.data||{};"
                        + "return 'code='+o.code+' is_pass='+d.is_pass"
                        + "+' button_state='+d.button_state"
                        + "+' keys='+Object.keys(o).join(',')"
                        + "+' dataKeys='+Object.keys(d).join(',');}"
                        + "catch(e){return 'non-json len='+t.length;}})()",
                value -> {
                    String summary;
                    try {
                        summary = String.valueOf(new org.json.JSONTokener(value).nextValue());
                    } catch (Exception error) {
                        summary = "tidak bisa dibaca";
                    }
                    Log.i(TAG, "state WebView " + summary);
                    status.setText("Tes state: " + summary);
                });
    }

    /** Poll cookie token dari WebView maksimal 20 detik. */
    private void awaitToken(int attemptsLeft) {
        String token = cookiesFor(SGP_URL).get("new_bbs_serviceToken");
        if (token == null) {
            token = cookiesFor(COOKIE_URL).get("new_bbs_serviceToken");
        }
        if (token != null) {
            capturedServiceToken = token;
            webViewTokenState = 0;
            Log.i(TAG, "new_bbs_serviceToken didapat dari WebView");
            status.setText("Token didapat. Tekan Kirim sesi.");
            return;
        }
        if (attemptsLeft <= 0) {
            webViewTokenState = 0;
            Log.w(TAG, "token tidak ditemukan; cookie sgp=["
                    + String.join(",", cookiesFor(SGP_URL).keySet()) + "] cookie account=["
                    + String.join(",", cookiesFor(COOKIE_URL).keySet()) + "]");
            status.setText("Token tidak ditemukan. Coba login ulang lewat WebView.");
            return;
        }
        new android.os.Handler(android.os.Looper.getMainLooper())
                .postDelayed(() -> awaitToken(attemptsLeft - 1), 1000);
    }

    /** Uji serviceLogin tanpa mengirim apa pun ke bot. */
    private void testServiceToken() {
        String[] values = sessionValues();
        if (values == null) {
            refreshSessionState(true);
            return;
        }
        status.setText("Menguji service token... lihat logcat.");
        final String userAgent = webView.getSettings().getUserAgentString();
        new Thread(() -> {
            String result;
            try {
                Map<String, String> cookies =
                        fetchServiceCookies(values[0], values[1], values[2], userAgent);
                result = cookies.containsKey("new_bbs_serviceToken")
                        ? "Tes token: berhasil (new_bbs_serviceToken didapat)."
                        : "Tes token: gagal, cookie=[" + String.join(",", cookies.keySet()) + "].";
            } catch (Exception error) {
                result = "Tes token gagal: " + error.getMessage();
            }
            final String text = result;
            Log.i(TAG, text);
            runOnUiThread(() -> status.setText(text));
        }).start();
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

        Map<String, String> bbsCookies = cookiesFor(SGP_URL);
        Log.i(TAG, "cookie sgp-api=[" + String.join(",", bbsCookies.keySet()) + "]");
        final String directToken = bbsCookies.get("new_bbs_serviceToken");
        final String webViewToken = capturedServiceToken;

        final String userAgent = webView.getSettings().getUserAgentString();

        sendButton.setEnabled(false);
        status.setText("Mengambil service token dari server Mi...");
        new Thread(() -> {
            Map<String, String> serviceCookies = new HashMap<>();
            String warning = "";
            if (directToken != null) {
                serviceCookies.put("new_bbs_serviceToken", directToken);
                Log.i(TAG, "service token dipakai langsung dari WebView");
            } else if (webViewToken != null) {
                serviceCookies.put("new_bbs_serviceToken", webViewToken);
                Log.i(TAG, "service token dipakai dari tombol Ambil token");
            } else {
                try {
                    serviceCookies = fetchServiceCookies(
                            values[0], values[1], values[2], userAgent);
                } catch (Exception error) {
                    warning = error.getMessage() == null ? error.toString() : error.getMessage();
                }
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
            String userId, String passToken, String deviceId, String userAgent) throws Exception {
        java.net.CookieManager cookieManager =
                new java.net.CookieManager(null, CookiePolicy.ACCEPT_ALL);
        CookieHandler.setDefault(cookieManager);

        URI account = URI.create("https://account.xiaomi.com/");
        CookieStore store = cookieManager.getCookieStore();

        // Samakan dengan sesi WebView: teruskan semua cookie yang ada.
        for (Map.Entry<String, String> entry : cookies().entrySet()) {
            try {
                addCookie(store, account, entry.getKey(), entry.getValue());
            } catch (Exception error) {
                Log.w(TAG, "lewati cookie " + entry.getKey());
            }
        }
        addCookie(store, account, "deviceId", deviceId);
        addCookie(store, account, "passToken", passToken);
        addCookie(store, account, "userId", userId);

        StringBuilder sent = new StringBuilder();
        for (HttpCookie cookie : store.getCookies()) {
            sent.append(cookie.getName()).append(',');
        }
        Log.i(TAG, "cookie dikirim=[" + sent + "]");
        Log.i(TAG, "sesi: userId=" + userId + " passTokenLen=" + passToken.length()
                + " deviceIdLen=" + deviceId.length());

        String rawCookie = "deviceId=" + deviceId
                + "; passToken=" + passToken
                + "; userId=" + userId;
        CookieHandler.setDefault(null);
        String loginBody;
        try {
            loginBody = httpGet(
                    "https://account.xiaomi.com/pass/serviceLogin?sid=18n_bbs_global&_json=true",
                    userAgent, rawCookie);
        } finally {
            CookieHandler.setDefault(cookieManager);
        }
        JSONObject login = new JSONObject(stripPrefix(loginBody));
        Log.i(TAG, "serviceLogin code=" + login.optString("code")
                + " msg=" + login.optString("msg") + " keys=" + login.names());
        Log.i(TAG, "serviceLogin desc=" + login.optString("desc")
                + " pwd=" + login.optString("pwd")
                + " securityStatus=" + login.optString("securityStatus")
                + " captcha=" + login.has("captchaUrl"));
        if (!login.has("location")) {
            throw new IllegalStateException("serviceLogin tanpa location (code="
                    + login.optString("code") + ")");
        }
        String location = login.getString("location");
        Log.i(TAG, "service location host=" + Uri.parse(location).getHost());

        String tokenUrl = location;
        if (login.has("ssecurity")) {
            String nonce = login.getString("nonce");
            String ssecurity = login.getString("ssecurity");
            String sign = percentEncode(Base64.encodeToString(
                    MessageDigest.getInstance("SHA-1")
                            .digest(("nonce=" + nonce + "&" + ssecurity)
                                    .getBytes(StandardCharsets.UTF_8)),
                    Base64.NO_WRAP));
            tokenUrl = location + (location.contains("?") ? "&" : "?")
                    + "clientSign=" + sign;
        }
        httpGet(tokenUrl, userAgent);

        Map<String, String> result = new HashMap<>();
        for (HttpCookie cookie : store.getCookies()) {
            result.put(cookie.getName(), cookie.getValue());
        }
        Log.i(TAG, "service cookies=[" + String.join(",", result.keySet()) + "]");
        return result;
    }

    private static void addCookie(CookieStore store, URI uri, String name, String value)
            throws Exception {
        try {
            HttpCookie cookie = new HttpCookie(name, value);
            cookie.setDomain(uri.getHost());
            cookie.setPath("/");
            store.add(uri, cookie);
        } catch (IllegalArgumentException error) {
            Log.w(TAG, "cookie " + name + " ditolak: " + error.getMessage());
            throw error;
        }
    }

    private static String httpGet(String url, String userAgent) throws Exception {
        return httpGet(url, userAgent, null);
    }

    private static String httpGet(String url, String userAgent, String cookieHeader)
            throws Exception {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setRequestMethod("GET");
        connection.setConnectTimeout(15000);
        connection.setReadTimeout(20000);
        connection.setInstanceFollowRedirects(true);
        connection.setRequestProperty("Accept", "application/json;charset=UTF-8");
        connection.setRequestProperty("Accept-Language", "en-US,en;q=0.9");
        connection.setRequestProperty("User-Agent", userAgent);
        if (cookieHeader != null && !cookieHeader.isEmpty()) {
            connection.setRequestProperty("Cookie", cookieHeader);
        }

        Uri parsed = Uri.parse(url);
        int statusCode = connection.getResponseCode();
        Log.i(TAG, "GET " + parsed.getHost() + parsed.getPath() + " -> " + statusCode);

        InputStream input = statusCode >= 400
                ? connection.getErrorStream()
                : connection.getInputStream();
        if (input == null) {
            connection.disconnect();
            return "";
        }

        try (input) {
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

            String notice = "";
            if (!serviceWarning.isEmpty()) {
                status.setText("Service token gagal diambil (" + serviceWarning
                        + "). Sesi passtoken tetap dikirim.");
                notice = "Service token gagal (" + serviceWarning + "). ";
            } else if (serviceCookies.isEmpty()) {
                status.setText("Service token kosong. Hanya sesi passtoken yang dikirim.");
                notice = "Service token kosong. ";
            } else {
                status.setText("Service token diterima. Membuka chat bot...");
            }

            openBotWithMessage(message, notice);
        } catch (Exception error) {
            Toast.makeText(this, "Gagal menyiapkan sesi: " + error.getMessage(),
                    Toast.LENGTH_LONG).show();
        }
    }

    /**
     * Salin pesan sesi lalu buka chat bot. Telegram tidak mengizinkan aplikasi
     * lain mengirim pesan sebagai akun pengguna, jadi pesan ditempel manual.
     */
    private void openBotWithMessage(String message, String notice) {
        ClipboardManager clipboard = getSystemService(ClipboardManager.class);
        clipboard.setPrimaryClip(ClipData.newPlainText("MISESSION", message));

        Intent intent = new Intent(Intent.ACTION_VIEW,
                Uri.parse("tg://resolve?domain=" + BOT_USERNAME
                        + "&text=" + Uri.encode(message)));
        try {
            startActivity(intent);
        } catch (ActivityNotFoundException error) {
            startActivity(new Intent(Intent.ACTION_VIEW,
                    Uri.parse("https://t.me/" + BOT_USERNAME)));
        }

        Toast.makeText(this, notice + "Pesan sesi disalin. Tempel di chat bot lalu kirim.",
                Toast.LENGTH_LONG).show();
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.destroy();
        }
        super.onDestroy();
    }
}
