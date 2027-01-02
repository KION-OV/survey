package org.kionov.survey.localcheck;

import android.app.Activity;
import android.os.Bundle;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import org.json.JSONObject;

public final class Probe extends Activity {
    private WebView web;
    private String phase;
    private int attempts;
    private boolean started;

    private void save(String value) {
        try {
            File dest = new File(getFilesDir(), phase + ".json");
            File tmp = new File(getFilesDir(), phase + ".part");
            try (FileOutputStream stream = new FileOutputStream(tmp)) {
                stream.write(value.getBytes("UTF-8"));
            }
            if (!tmp.renameTo(dest)) throw new IllegalStateException("Output");
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    private void poll() {
        web.evaluateJavascript("window.surveyTestResult || ''", raw -> {
            try {
                String value = new JSONObject("{\"value\":" + raw + "}").getString("value");
                if (value.startsWith("{")) {
                    save(value);
                } else if (++attempts < 400) {
                    web.postDelayed(this::poll, 250);
                } else {
                    save("{\"ok\":false,\"error\":\"No script report\"}");
                }
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        });
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        phase = "reopen".equals(getIntent().getStringExtra("phase")) ? "reopen" : "initial";
        android.util.Log.i("SurveyCheck", "onCreate: " + phase + ", restored activity=" + (state!=null));
        web = new WebView(this);
        setContentView(web);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.getSettings().setBlockNetworkLoads(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onPageFinished(WebView view, String url) {
                android.util.Log.i("SurveyCheck", "page finished: " + phase + ", started=" + started);
                if (started || !url.equals("file:///android_asset/Aufmass.html")) return;
                started = true;
                try (InputStream input = getAssets().open("Bedienung.js")) {
                    String script = new String(input.readAllBytes(), "UTF-8");
                    view.evaluateJavascript(script.replace("TEST_PHASE", phase) + "\n;true", ignored -> poll());
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }
        });
        web.loadUrl("file:///android_asset/Aufmass.html");
    }
}
