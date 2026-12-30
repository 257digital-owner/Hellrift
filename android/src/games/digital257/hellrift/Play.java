package games.digital257.hellrift;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.WindowManager;
import android.webkit.ConsoleMessage;
import android.webkit.PermissionRequest;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.IOException;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/** The whole game, carried in the app: the same pages as on the web, read from the app's own files. */
public class Play extends Activity {
    /** An address that belongs to nobody and is never looked up; everything under it comes from `site/`. */
    private static final String HOST = "appassets.androidplatform.net";
    private static final String HOME = "https://" + HOST + "/";
    private WebView page;
    private long leaving;
    /** The page's wish to use the microphone, while the player is being asked. */
    private PermissionRequest wish;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        page = new WebView(this);
        page.setBackgroundColor(Color.BLACK);
        page.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings s = page.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        page.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onConsoleMessage(ConsoleMessage m) {
                android.util.Log.i("Hellrift", m.messageLevel() + " " + m.message());
                return true;
            }

            /** The microphone, for the game's own pages and nothing else. */
            @Override
            public void onPermissionRequest(PermissionRequest request) {
                String[] all = request.getResources();
                if (!HOST.equals(request.getOrigin().getHost()) || all.length != 1 || !PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(all[0])) {
                    request.deny();
                } else if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                    request.grant(all);
                } else {
                    if (wish != null) {
                        wish.deny();
                    }
                    wish = request;
                    requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, 1);
                }
            }

            @Override
            public void onPermissionRequestCanceled(PermissionRequest request) {
                if (wish == request) {
                    wish = null;
                }
            }
        });
        page.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri at = request.getUrl();
                return HOST.equals(at.getHost()) ? file(at.getPath()) : null;
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                Uri at = request.getUrl();
                if (HOST.equals(at.getHost())) {
                    return false;
                }
                // Anything else belongs in the browser.
                if ("https".equals(at.getScheme())) {
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, at));
                    } catch (android.content.ActivityNotFoundException e) {
                        android.util.Log.i("Hellrift", "No browser for " + at);
                    }
                }
                return true;
            }
        });
        setContentView(page);
        page.loadUrl(HOME);
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] answers) {
        super.onRequestPermissionsResult(code, names, answers);
        if (wish == null) {
            return;
        }
        if (answers.length > 0 && answers[0] == PackageManager.PERMISSION_GRANTED) {
            wish.grant(wish.getResources());
        } else {
            wish.deny();
        }
        wish = null;
    }

    /** One of the game's files, by its path on the site. */
    private WebResourceResponse file(String path) {
        String name = path == null || path.isEmpty() ? "/" : path;
        if (name.endsWith("/")) {
            name += "index.html";
        }
        Map<String, String> headers = new HashMap<>();
        headers.put("Cache-Control", "no-cache");
        try {
            return new WebResourceResponse(kind(name), null, 200, "OK", headers, getAssets().open("site" + name));
        } catch (IOException e) {
            return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", headers, new java.io.ByteArrayInputStream(new byte[0]));
        }
    }

    private static String kind(String name) {
        String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        switch (end) {
            case "html": return "text/html";
            case "js": return "text/javascript";
            case "wasm": return "application/wasm";
            case "webmanifest": return "application/manifest+json";
            case "json": return "application/json";
            case "png": return "image/png";
            case "jpg": return "image/jpeg";
            case "ogg": return "audio/ogg";
            default: return "application/octet-stream";
        }
    }

    /** Nothing but the game on the screen. */
    @Override
    public void onWindowFocusChanged(boolean here) {
        super.onWindowFocusChanged(here);
        if (here && android.os.Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            android.view.WindowInsetsController bars = getWindow().getInsetsController();
            if (bars != null) {
                bars.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                bars.hide(android.view.WindowInsets.Type.systemBars());
            }
        } else if (here) {
            getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
    }

    /** Back is the game's own Escape; twice at once leaves it. The hero is saved as the game goes along. */
    @Override
    public void onBackPressed() {
        long now = SystemClock.uptimeMillis();
        if (now - leaving < 1200) {
            finish();
            return;
        }
        leaving = now;
        page.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ESCAPE));
        page.postDelayed(new Runnable() {
            @Override
            public void run() {
                page.dispatchKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ESCAPE));
            }
        }, 60);
    }

    @Override
    protected void onPause() {
        super.onPause();
        page.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        page.onResume();
    }

    @Override
    protected void onDestroy() {
        page.destroy();
        super.onDestroy();
    }
}
