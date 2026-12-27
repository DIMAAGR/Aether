package org.example.web;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.JavascriptInterface;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/**
 * Asks a WebView what the public API promises, in a page that it writes itself.
 * The first line says how it went, and then what the person does in the page.
 */
public final class WebActivity extends Activity {
    private static final String TAG = "WebProbe";
    private static final String HOME = "https://probe.test/home";
    private static final String PAGE = "<!doctype html><meta name=viewport content='width=device-width'>"
            + "<title>Página</title><style>body{margin:0;font:20px sans-serif}button,input{display:block;"
            + "box-sizing:border-box;width:100%;height:80px;font-size:28px}</style>"
            + "<button onclick='app.told(\"CLICK\")'>Clique</button>"
            + "<input id=i oninput='app.told(\"TYPED\"+value)' placeholder='Escreva'>"
            + "<p id=p>corpo</p><button onclick='app.dialog()'>Pergunta</button>"
            + "<div style='height:3000px;background:linear-gradient(#cfe,#fce)'></div>"
            + "<script>let told=0;onscroll=()=>{if(!told&&scrollY>100){told=1;app.told('SCROLLED')}}</script>";

    private final Handler main = new Handler(Looper.getMainLooper());
    private final List<Runnable> steps = new ArrayList<>();
    private final StringBuilder events = new StringBuilder();
    private TextView line;
    private WebView web;
    private Runnable finished;
    private int passed;
    private int failed;
    private int step;
    private WebResourceError error;

    /** Named on purpose: its class is private to the app, as they often are. */
    private final class Lent {
        @JavascriptInterface
        public String echo(String text) {
            return text;
        }

        @JavascriptInterface
        public int add(int one, double other) {
            return one + (int) other;
        }

        @JavascriptInterface
        public boolean not(boolean value) {
            return !value;
        }

        @JavascriptInterface
        public String thread() {
            return Thread.currentThread() == Looper.getMainLooper().getThread() ? "main" : "other";
        }

        @JavascriptInterface
        public String fails() {
            throw new IllegalStateException("on purpose");
        }

        @JavascriptInterface
        public void told(String what) {
            Log.i(TAG, "TOLD " + what);
            runOnUiThread(() -> line.setText(what));
        }

        /** A window of the app in front of the page. */
        @JavascriptInterface
        public void dialog() {
            runOnUiThread(() -> new android.app.AlertDialog.Builder(WebActivity.this)
                    .setTitle("Pergunta").setMessage("Na frente da página")
                    .setPositiveButton("Sim", (dialog, which) -> told("YES")).show());
        }

        public String hidden() {
            return "never";
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        line = new TextView(this);
        line.setTextSize(24);
        line.setText("RUNNING");
        root.addView(line, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(80)));
        setContentView(root);
        if (!getPackageManager().hasSystemFeature(PackageManager.FEATURE_WEBVIEW)) {
            line.setText("NOWEBVIEW");
            return;
        }
        web = new WebView(this);
        web.getSettings().setJavaScriptEnabled(true);
        web.addJavascriptInterface(new Lent(), "app");
        web.setWebChromeClient(new WebChromeClient());
        web.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageStarted(WebView view, String url, android.graphics.Bitmap icon) {
                events.append("start ");
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                events.append("finish ");
                Runnable next = finished;
                finished = null;
                if (next != null) next.run();
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                events.append("ask:").append(request.getUrl()).append(' ');
                return true;
            }

            @Override
            public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError seen) {
                error = seen;
            }
        });
        root.addView(web, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        plan();
        main.post(this::next);
    }

    private int dp(int value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void check(String name, boolean good, Object seen) {
        if (good) passed++;
        else failed++;
        Log.i(TAG, (good ? "PASS " : "FAIL ") + name + (good ? "" : " saw=" + seen));
    }

    private void next() {
        if (step == steps.size()) {
            Log.i(TAG, "END passed=" + passed + " failed=" + failed);
            line.setText(failed == 0 ? "READY" + passed : "FAILED" + failed);
            return;
        }
        steps.get(step++).run();
    }

    private void ask(String name, String script, String expected) {
        steps.add(() -> web.evaluateJavascript(script, value -> {
            check(name, expected.equals(value), value);
            next();
        }));
    }

    private void home(Runnable then) {
        finished = then;
        web.loadDataWithBaseURL(HOME, PAGE, "text/html", "utf-8", null);
    }

    private void refused(String name, String url, int code) {
        steps.add(() -> {
            error = null;
            finished = () -> main.post(() -> {
                check(name, error != null && error.getErrorCode() == code,
                        error == null ? null : error.getErrorCode() + " " + error.getDescription());
                next();
            });
            web.loadUrl(url);
        });
    }

    private void plan() {
        boolean online = checkSelfPermission(Manifest.permission.INTERNET) == PackageManager.PERMISSION_GRANTED;
        steps.add(() -> home(() -> {
            check("start and finish", events.toString().equals("start finish "), events);
            check("url", HOME.equals(web.getUrl()), web.getUrl());
            check("title", "Página".equals(web.getTitle()), web.getTitle());
            check("progress", web.getProgress() == 100, web.getProgress());
            next();
        }));
        ask("text of the page", "p.textContent", "\"corpo\"");
        ask("text through the bridge", "app.echo('olá \u20ac')", "\"olá \u20ac\"");
        ask("number and boolean", "[app.add(2, 3.9), app.not(false)]", "[5,true]");
        ask("not in the main thread", "app.thread()", "\"other\"");
        ask("a failure is an Error", "try { app.fails(); 0 } catch (e) { e instanceof Error }", "true");
        ask("only annotated methods", "typeof app.hidden + typeof app.getClass", "\"undefinedundefined\"");
        ask("agent", "navigator.userAgent.includes('Android')", "true");
        steps.add(() -> web.evaluateJavascript("innerWidth", value -> {
            int width = Math.round(web.getWidth() / getResources().getDisplayMetrics().density);
            check("width in dp", String.valueOf(width).equals(value), value + " for " + width);
            next();
        }));
        steps.add(() -> {
            web.evaluateJavascript("history.pushState(0, '', '/two')", null);
            until(() -> web.canGoBack(), good -> {
                check("can go back", good, web.getUrl());
                web.goBack();
                until(() -> HOME.equals(web.getUrl()), back -> {
                    check("went back", back && web.canGoForward(), web.getUrl());
                    next();
                });
            });
        });
        steps.add(() -> {
            events.setLength(0);
            web.evaluateJavascript("setTimeout(() => location.href = 'https://probe.test/away', 0)", null);
            until(() -> events.length() > 0, good -> {
                check("asked before it leaves", events.toString().equals("ask:https://probe.test/away "), events);
                next();
            });
        });
        ask("and it stayed", "location.pathname", "\"/home\"");
        steps.add(() -> {
            CookieManager jar = CookieManager.getInstance();
            jar.setCookie("https://probe.test/", "one=1; Path=/");
            check("cookie", "one=1".equals(jar.getCookie("https://probe.test/x")), jar.getCookie("https://probe.test/x"));
            check("cookie of another host", jar.getCookie("https://other.test/") == null, jar.getCookie("https://other.test/"));
            jar.removeAllCookies(gone -> {
                check("cookies gone", gone && jar.getCookie("https://probe.test/") == null, gone);
                next();
            });
        });
        steps.add(() -> {
            web.getLayoutParams().height = dp(200);
            ((LinearLayout.LayoutParams) web.getLayoutParams()).weight = 0;
            web.requestLayout();
            page("innerHeight", "200", "follows its size", () -> {
                web.getLayoutParams().height = 0;
                ((LinearLayout.LayoutParams) web.getLayoutParams()).weight = 1;
                web.requestLayout();
                next();
            });
        });
        steps.add(() -> {
            web.setVisibility(View.INVISIBLE);
            web.postDelayed(() -> {
                web.setVisibility(View.VISIBLE);
                next();
            }, 300);
        });
        ask("alive after it hid", "p.textContent", "\"corpo\"");
        steps.add(() -> {
            String seen = "nothing";
            try {
                web.createWebMessageChannel();
            } catch (UnsupportedOperationException e) {
                seen = e.getMessage();
            }
            check("what is missing says so", seen != null && seen.contains("createWebMessageChannel"), seen);
            next();
        });
        refused("a file of the device", "file:///etc/hosts", WebViewClient.ERROR_UNSUPPORTED_SCHEME);
        refused("this device is not the Mac", "http://127.0.0.1:9/", WebViewClient.ERROR_UNKNOWN);
        if (!online) refused("no INTERNET", "https://example.com/", WebViewClient.ERROR_UNKNOWN);
        steps.add(() -> {
            WebView second = new WebView(this);
            second.loadData("<p>dois</p>", "text/html", null);
            second.destroy();
            check("a second one ends", true, null);
            next();
        });
        steps.add(() -> home(this::next));
    }

    private void page(String script, String expected, String name, Runnable then) {
        long limit = System.currentTimeMillis() + 5000;
        web.evaluateJavascript(script, new android.webkit.ValueCallback<String>() {
            @Override
            public void onReceiveValue(String value) {
                if (expected.equals(value) || System.currentTimeMillis() > limit) {
                    check(name, expected.equals(value), value);
                    then.run();
                } else {
                    main.postDelayed(() -> web.evaluateJavascript(script, this), 50);
                }
            }
        });
    }

    private void until(java.util.function.BooleanSupplier good, Consumer<Boolean> then) {
        long limit = System.currentTimeMillis() + 5000;
        main.post(new Runnable() {
            @Override
            public void run() {
                if (good.getAsBoolean() || System.currentTimeMillis() > limit) then.accept(good.getAsBoolean());
                else main.postDelayed(this, 20);
            }
        });
    }
}
