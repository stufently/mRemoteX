package io.mremotex;

import static io.mremotex.Main.*;

import android.app.*;
import android.content.*;
import android.net.*;
import android.os.*;
import java.util.*;
import org.json.*;

// The service and activity share the main looper. Native SSH and file I/O run off it.
public final class Connections extends Service {
    private final Handler timer = new Handler(Looper.getMainLooper());
    private NotificationManager notices;
    private ConnectivityManager network;
    private SharedPreferences prefs;
    private Network last;
    private final ConnectivityManager.NetworkCallback changes =
        new ConnectivityManager.NetworkCallback() {
            public void onAvailable(Network n) {
                if (last != null && !last.equals(n)) {
                    for (Tab t : tabs.values()) {
                        if (t.access == null || !t.online)
                            continue;
                        JSONObject f = call("watch", t.id);
                        String state = f.optString("status");
                        if (state.equals("Connected") || state.equals("Sessions")
                            || f.optBoolean("retry"))
                            reconnect(t);
                    }
                }
                last = n;
            }
        };
    public IBinder onBind(Intent intent) {
        return null;
    }
    public void onCreate() {
        super.onCreate();
        prefs = getSharedPreferences("phone", MODE_PRIVATE);
        notices = getSystemService(NotificationManager.class);
        notices.createNotificationChannel(
            new NotificationChannel("ssh", "SSH sessions", NotificationManager.IMPORTANCE_LOW));
        notices.createNotificationChannel(new NotificationChannel(
            "agents", "Agent activity", NotificationManager.IMPORTANCE_DEFAULT));
        network = getSystemService(ConnectivityManager.class);
        last = network.getActiveNetwork();
        network.registerDefaultNetworkCallback(changes, timer);
    }
    private Notification notice(int tab, String message) {
        Intent open = new Intent(this, Main.class).putExtra("tab", tab);
        return new Notification.Builder(this, tab == 0 ? "ssh" : "agents")
            .setSmallIcon(getApplicationInfo().icon)
            .setContentTitle("mRemoteX")
            .setContentText(message)
            .setOngoing(tab == 0)
            .setAutoCancel(tab != 0)
            .setVisibility(Notification.VISIBILITY_SECRET)
            .setContentIntent(PendingIntent.getActivity(
                this, tab, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT))
            .build();
    }
    public int onStartCommand(Intent intent, int flags, int id) {
        startForeground(1, notice(0, "SSH sessions active · tap to manage"));
        timer.removeCallbacks(poll);
        timer.post(poll);
        return START_NOT_STICKY;
    }
    public void onDestroy() {
        timer.removeCallbacksAndMessages(null);
        network.unregisterNetworkCallback(changes);
        super.onDestroy();
    }
    private void reconnect(Tab t) {
        if (t.attempts >= 5 || t.access == null)
            return;
        t.attempts++;
        t.next = SystemClock.elapsedRealtime() + (2000L << t.attempts);
        t.resume = t.target;
        t.online = false;
        t.reopened = t.open();
        if (!t.reopened)
            t.release();
    }
    private final Runnable poll = new Runnable() {
        public void run() {
            boolean live = false;
            for (Tab t : tabs.values()) {
                JSONObject f = call("watch", t.id);
                String state = f.optString("status", "Closed");
                if (f.optBoolean("retry") && t.access != null && t.ever && t.attempts < 5) {
                    live = true;
                    if (network.getActiveNetwork() != null
                        && SystemClock.elapsedRealtime() >= t.next)
                        reconnect(t);
                    continue;
                }
                if (state.startsWith("Disconnected") || state.equals("Closed")) {
                    if (t.question)
                        notices.cancel(100 + t.id);
                    t.release();
                    t.badge = "";
                    continue;
                }
                live = true;
                boolean challenge = !f.isNull("challenge") || !f.isNull("question");
                if (challenge && !t.question)
                    alert(t, "SSH login needs your attention", null);
                if (t.question && !challenge)
                    notices.cancel(100 + t.id);
                t.question = challenge;
                if (!state.equals("Connected") && !state.equals("Sessions"))
                    continue;
                if (!t.online) {
                    t.online = t.ever = true;
                    t.attempts = 0;
                    t.next = 0;
                    String id = t.profile.optString("id");
                    SharedPreferences.Editor edit =
                        prefs.edit().putLong("recent." + id, System.currentTimeMillis());
                    if (t.pending != null)
                        edit.putString("login." + id, t.pending).putString("account." + id, t.user);
                    edit.apply();
                    t.pending = null;
                }
                if (state.equals("Sessions") && t.resume == null)
                    t.target = null;
                JSONArray rows = f.optJSONArray("agents");
                if (rows == null) {
                    if (!f.isNull("agents"))
                        t.badge = "";
                    continue;
                }
                if (state.equals("Sessions") && t.resume != null) {
                    if (call("start", t.id, t.resume).has("error"))
                        t.target = null;
                    t.resume = null;
                }
                agents(t, rows);
            }
            if (live)
                timer.postDelayed(this, 1000);
            else
                stopSelf();
        }
    };
    private void alert(Tab t, String text, String target) {
        t.alertTarget = target;
        if (notices.areNotificationsEnabled())
            notices.notify(100 + t.id, notice(t.id, text));
    }
    private void agents(Tab t, JSONArray rows) {
        Map<String, String> next = new HashMap<>();
        int rank = 0;
        String badge = "";
        for (int i = 0; i < rows.length(); i++) {
            JSONArray row = rows.optJSONArray(i);
            JSONArray panes = row.optJSONArray(3);
            for (int j = 0; j < panes.length(); j++) {
                JSONArray p = panes.optJSONArray(j);
                String key = row.optString(0) + "/" + p.optInt(0);
                String status = p.optString(2);
                next.put(key, status);
                String old = t.states.get(key);
                int priority = priority(status);
                if (priority > rank) {
                    rank = priority;
                    badge = p.optString(1) + " · " + status;
                }
                if (!status.equals(old)
                    && (status.equals("Needs input")
                        || (status.equals("Done") && (old != null || !t.tmux)))) {
                    String event = t.profile.optString("id") + "/" + key + "/" + status
                        + (t.tmux ? "" : "/" + t.id);
                    if (recent.add(event)) {
                        alert(t, p.optString(1) + " · " + status,
                            t.tmux && !"shell".equals(row.optString(0)) ? row.optString(0) : null);
                        timer.postDelayed(() -> recent.remove(event), 15000);
                    }
                }
            }
        }
        t.states = next;
        t.badge = badge;
    }
    static int priority(String text) {
        if (text.contains("Needs input"))
            return 5;
        if (text.contains("Error"))
            return 4;
        if (text.contains("Working"))
            return 3;
        if (text.contains("Done"))
            return 2;
        return text.isEmpty() ? 0 : 1;
    }
    private final Set<String> recent = new HashSet<>();
}
