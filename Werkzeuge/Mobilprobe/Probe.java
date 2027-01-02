package org.kionov.survey.localcheck;

import android.app.Activity;
import android.content.MutableContextWrapper;
import android.os.Bundle;
import android.view.ViewGroup;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import org.json.JSONObject;

public final class Probe extends Activity {
    private Check check;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        String phase = "reopen".equals(getIntent().getStringExtra("phase")) ? "reopen" : "initial";
        Check previous = (Check) getLastNonConfigurationInstance();
        if (previous != null && !previous.phase.equals(phase)) {
            throw new IllegalStateException("A fresh process is required for the second check");
        }
        check = previous == null ? new Check(this, phase) : previous;
        check.attach(this);
        if (previous == null && "initial".equals(phase)) {
            // Exercise a configuration change while the first page is loading.
            // Never run the script a second time on the same cold start.
            check.web.post(() -> {
                if (!isDestroyed() && !isFinishing() && !isChangingConfigurations()) recreate();
            });
        }
    }

    @Override public Object onRetainNonConfigurationInstance() {
        return check;
    }

    @Override public void onDestroy() {
        if (check != null) check.detach(isChangingConfigurations());
        super.onDestroy();
    }
}

// Survives a window change, but never a process exit. Neither the callbacks
// nor a retained WebView keep a detached Activity as their base context.
final class Check {
    final String phase;
    final WebView web;
    private final MutableContextWrapper context;
    private int activityCount;
    private boolean closed;
    private int attempts;
    private boolean started;

    private void save(String value) {
        try {
            JSONObject report = new JSONObject(value);
            report.put("activityCount", activityCount);
            report.put("processId", android.os.Process.myPid());
            value = report.toString();
            File dest = new File(context.getFilesDir(), phase + ".json");
            File tmp = new File(context.getFilesDir(), phase + ".part");
            try (FileOutputStream stream = new FileOutputStream(tmp)) {
                stream.write(value.getBytes("UTF-8"));
            }
            if (!tmp.renameTo(dest)) throw new IllegalStateException("Output");
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    private void poll() {
        if (closed) return;
        web.evaluateJavascript("window.surveyTestResult || ''", raw -> {
            if (closed) return;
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

    Check(Probe activity, String phase) {
        this.phase = phase;
        context = new MutableContextWrapper(activity);
        web = new WebView(context);
        web.setSaveEnabled(false);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setDomStorageEnabled(true);
        web.getSettings().setBlockNetworkLoads(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        web.setWebViewClient(new WebViewClient() {
            @Override public void onPageFinished(WebView view, String url) {
                android.util.Log.i("SurveyCheck", "page finished: " + phase + ", started=" + started);
                if (closed || started || !url.equals("file:///android_asset/Aufmass.html")) return;
                started = true;
                try (InputStream input = context.getAssets().open("Bedienung.js")) {
                    String script = new String(input.readAllBytes(), "UTF-8");
                    view.evaluateJavascript(script.replace("TEST_PHASE", phase) + "\n;true", ignored -> poll());
                } catch (Exception e) {
                    throw new IllegalStateException(e);
                }
            }
        });
    }

    void attach(Probe activity) {
        context.setBaseContext(activity);
        activity.setContentView(web);
        android.util.Log.i("SurveyCheck", "attach: " + phase + ", window=" + (++activityCount));
        if (activityCount == 1) web.loadUrl("file:///android_asset/Aufmass.html");
    }

    void detach(boolean changing) {
        if (web.getParent() instanceof ViewGroup) ((ViewGroup) web.getParent()).removeView(web);
        context.setBaseContext(context.getApplicationContext());
        if (!changing) {
            closed = true;
            web.destroy();
        }
    }
}
