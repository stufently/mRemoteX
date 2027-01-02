package io.mremotex;

import android.app.*;
import android.content.*;
import android.content.pm.PackageManager;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.*;
import android.text.*;
import android.view.*;
import android.view.inputmethod.InputMethodManager;
import android.widget.*;
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.json.*;

public final class Main extends Activity {
    static {
        System.loadLibrary("phone");
    }
    private static native byte[] request(byte[] args, byte[] file);

    static JSONObject call(Object... args) {
        return send(null, args);
    }
    private static JSONObject send(byte[] file, Object... args) {
        try {
            byte[] input =
                new JSONArray(Arrays.asList(args)).toString().getBytes(StandardCharsets.UTF_8);
            return new JSONObject(new String(request(input, file), StandardCharsets.UTF_8));
        } catch (JSONException e) {
            throw new IllegalStateException("Invalid native reply");
        }
    }
    static JSONObject object(Object... fields) {
        JSONObject o = new JSONObject();
        try {
            for (int i = 0; i < fields.length; i += 2) o.put((String) fields[i], fields[i + 1]);
        } catch (JSONException e) {
            throw new IllegalArgumentException();
        }
        return o;
    }

    static int BG = 0xff0f1723, PANEL = 0xff192638, TEXT = 0xffedf4fc, SUB = 0xffacc0d7,
               BLUE = 0xff89c4ff, YELLOW = 0xffffc62e, GREEN = 0xff63daba;
    final Map<String, JSONObject> profiles = new LinkedHashMap<>();
    static final Map<Integer, Tab> tabs = new LinkedHashMap<>();
    final Set<String> folded = new HashSet<>();
    final Handler handler = new Handler(Looper.getMainLooper());
    LinearLayout root, body, list, workspace;
    boolean compact, full;
    SharedPreferences prefs;
    // The old activity may be destroyed after a new one starts: its tabs must not share IDs.
    static int serial;
    Tab current;
    /** The tab on the screen of an activity that is in front. */
    static Tab shown;
    Runnable picked;
    Uri selected;
    String filter = "";
    boolean ready;

    static final class Tab {
        int id;
        String title, address, state = "Connecting…";
        JSONObject profile;
        boolean tmux;
        Terminal terminal;
        String user, pending, target, resume, alertTarget, badge = "";
        Vault.Access access;
        boolean online, ever, reopened, question;
        int attempts;
        long next;
        Map<String, String> states = new HashMap<>();
        boolean open() {
            return !send(access.key, "open", id, profile.optString("host"), profile.optInt("port"),
                user, new String(access.password, StandardCharsets.UTF_8), access.key != null,
                profile.optInt("keep", 30), tmux)
                        .has("error");
        }
        void forget() {
            if (access != null)
                access.wipe();
            access = null;
            pending = null;
        }
        void release() {
            forget();
            online = false;
        }
    }
    void discard(Tab t) {
        call("close", t.id);
        t.release();
        tabs.remove(t.id);
        getSystemService(NotificationManager.class).cancel(100 + t.id);
    }
    void connect(Tab t, Tab ended, Vault.Access credentials, boolean reconnect) {
        t.access = credentials;
        if (isDestroyed() || isFinishing() || !t.open()) {
            t.release();
            note("Cannot start SSH");
            return;
        }
        if (!reconnect) {
            credentials.wipe();
            t.access = null;
        }
        if (ended != null)
            discard(ended);
        tabs.put(t.id, t);
        t.terminal = new Terminal(this, t.id);
        show(t);
        try {
            startForegroundService(new Intent(this, Connections.class));
        } catch (IllegalStateException | SecurityException e) {
            discard(t);
            home();
            note("Open the app and allow foreground sessions to connect");
            return;
        }
        if (Build.VERSION.SDK_INT >= 33 && !prefs.contains("askedNotifications")) {
            prefs.edit().putBoolean("askedNotifications", true).apply();
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 12);
        }
    }
    private void theme(boolean light) {
        BG = light ? 0xfff2f5fa : 0xff0f1723;
        PANEL = light ? 0xffffffff : 0xff192638;
        TEXT = light ? 0xff162639 : 0xffedf4fc;
        SUB = light ? 0xff495971 : 0xffacc0d7;
        BLUE = light ? 0xff005caa : 0xff89c4ff;
        YELLOW = light ? 0xff995300 : 0xffffc62e;
        GREEN = light ? 0xff00684b : 0xff63daba;
        setTheme(light ? android.R.style.Theme_Material_Light_NoActionBar
                       : android.R.style.Theme_Material_NoActionBar);
    }

    int dp(float d) {
        return Math.round(d * getResources().getDisplayMetrics().density);
    }
    LinearLayout box(boolean vertical) {
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(vertical ? LinearLayout.VERTICAL : LinearLayout.HORIZONTAL);
        if (!vertical)
            l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }
    void pad(View v, int x, int y) {
        v.setPadding(dp(x), dp(y), dp(x), dp(y));
    }
    void grow(LinearLayout parent, View child) {
        boolean col = parent.getOrientation() == LinearLayout.VERTICAL;
        parent.addView(child, new LinearLayout.LayoutParams(col ? -1 : 0, col ? 0 : -2, 1));
    }
    void fill(View v, int color, int radius) {
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(color);
        bg.setCornerRadius(dp(radius));
        v.setBackground(bg);
    }
    TextView label(String text, int size, int color) {
        TextView v = new TextView(this);
        v.setText(text);
        v.setTextSize(size);
        v.setTextColor(color);
        return v;
    }
    TextView action(String title, int color, Runnable click) {
        TextView v = label(title, 15, color);
        v.setTypeface(Typeface.DEFAULT_BOLD);
        v.setGravity(Gravity.CENTER);
        v.setMinHeight(dp(48));
        v.setMinWidth(dp(48));
        pad(v, 12, 4);
        v.setOnClickListener(x -> click.run());
        v.setBackgroundResource(android.R.drawable.list_selector_background);
        v.setFocusable(true);
        return v;
    }
    EditText field(LinearLayout layout, String hint, String value, int type) {
        EditText e = new EditText(this);
        e.setSingleLine();
        e.setInputType(type);
        e.setHint(hint);
        e.setText(value);
        e.setTextColor(TEXT);
        e.setHintTextColor(SUB);
        e.setTextSize(16);
        e.setSaveEnabled(false);
        e.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        e.setMinHeight(dp(50));
        layout.addView(e);
        return e;
    }
    static final int PLAIN = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
    static final int SECRET = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
    String value(EditText v) {
        return v.getText().toString().trim();
    }
    void note(String message) {
        Toast.makeText(this, message, Toast.LENGTH_LONG).show();
    }
    /** Every window has its own flag: without it a dialog shows in screenshots. */
    static AlertDialog secure(AlertDialog.Builder builder) {
        AlertDialog d = builder.create();
        d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        d.show();
        return d;
    }
    AlertDialog dialog(String title, View contents, String ok, Runnable accept) {
        ScrollView scroll = new ScrollView(this);
        scroll.addView(contents);
        pad(scroll, 20, 6);
        AlertDialog d = secure(new AlertDialog.Builder(this)
                .setTitle(title)
                .setView(scroll)
                .setNegativeButton("Cancel", null)
                .setPositiveButton(ok, null));
        // A tap next to the form must not throw away what was typed.
        d.setCanceledOnTouchOutside(false);
        d.getButton(-1).setOnClickListener(v -> { accept.run(); });
        return d;
    }

    @Override
    public void onCreate(Bundle b) {
        prefs = getSharedPreferences("phone", MODE_PRIVATE);
        theme(prefs.getBoolean("light", false));
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        try {
            JSONArray saved = new JSONArray(prefs.getString("servers", "[]"));
            for (int i = 0; i < saved.length(); i++) {
                JSONObject p = saved.getJSONObject(i);
                profiles.put(p.getString("id"), p);
            }
        } catch (JSONException e) {
            note("Cannot read saved servers");
            finish();
            return;
        }
        root = box(true);
        root.setBackgroundColor(BG);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((v, insets) -> {
                Insets s = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.ime()
                    | WindowInsets.Type.displayCutout());
                v.setPadding(s.left, s.top, s.right, s.bottom);
                return insets;
            });
        }
        setContentView(root);
        root.getViewTreeObserver().addOnGlobalLayoutListener(this::adapt);
        ready = !call("init", getFilesDir().getAbsolutePath()).has("error");
        if (!ready) {
            note("Cannot read trusted host keys. Connections disabled.");
        }
        if (Build.VERSION.SDK_INT >= 33)
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(0, this::back);
        for (Tab t : tabs.values()) {
            t.terminal = new Terminal(this, t.id);
            call("resize", t.id, 80, 24);
        }
        home();
        if ((getIntent().getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0)
            onNewIntent(getIntent());
    }
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        Tab t = tabs.get(intent.getIntExtra("tab", 0));
        // A new theme creates the activity again with the same intent.
        intent.removeExtra("tab");
        if (t != null && asking == null && challenge == null) {
            String target = t.alertTarget;
            t.alertTarget = null;
            Tab match = openTabs(t).get(target);
            show(match != null ? match : t);
            if (target != null && match == null) {
                JSONObject snapshot = call("watch", t.id);
                JSONArray rows = snapshot.optJSONArray("agents");
                if (rows != null)
                    for (int i = 0; i < rows.length(); i++) {
                        JSONArray row = rows.optJSONArray(i);
                        if (target.equals(row.optString(0))) {
                            String name = row.optString(1);
                            if ("Sessions".equals(snapshot.optString("status")))
                                confirm("Open tmux session " + name + "?", () -> {
                                    if (current == t) start(t, target);
                                });
                            else
                                note("Agent activity in tmux session " + name);
                            return;
                        }
                    }
                note("Session no longer available");
            }
        }
    }
    void save() {
        prefs.edit().putString("servers", new JSONArray(profiles.values()).toString()).apply();
    }
    void hideKeyboard() {
        getSystemService(InputMethodManager.class)
            .hideSoftInputFromWindow(root.getWindowToken(), 0);
    }
    @Override
    public void onBackPressed() {
        back();
    }
    void back() {
        if (full)
            toggleFull();
        else if (current != null)
            home();
        else
            moveTaskToBack(true);
    }
    @Override
    protected void onResume() {
        super.onResume();
        handler.post(tick);
    }
    @Override
    protected void onPause() {
        handler.removeCallbacks(tick);
        shown = null;
        super.onPause();
    }
    @Override
    protected void onDestroy() {
        for (Tab t : tabs.values()) {
            if (t.terminal != null && t.terminal.getContext() == this)
                t.terminal = null;
        }
        super.onDestroy();
    }
    void header() {
        full = false;
        workspace = null;
        root.removeAllViews();
        LinearLayout bar = box(false);
        pad(bar, 6, 2);
        if (current == null) {
            ImageView icon = new ImageView(this);
            icon.setImageDrawable(getApplicationInfo().loadIcon(getPackageManager()));
            icon.setOnClickListener(v -> settings());
            icon.setContentDescription("Settings");
            bar.addView(icon, dp(40), dp(40));
            TextView title = label(" mRemoteX", 21, TEXT);
            title.setTypeface(Typeface.DEFAULT_BOLD);
            grow(bar, title);
            bar.addView(action("Import", BLUE, () -> pick(1)));
            bar.addView(action("＋ Add", YELLOW, () -> edit(null)));
        } else {
            bar.addView(action("‹ Hosts", BLUE, this::home));
            TextView title = label(current.title, 16, TEXT);
            title.setSingleLine();
            title.setEllipsize(TextUtils.TruncateAt.END);
            grow(bar, title);
            bar.addView(action("Files", BLUE, () -> files.list(current, ".")));
            bar.addView(action("Tabs " + tabs.size(), BLUE, this::tabsMenu));
            bar.addView(action("×", YELLOW, () -> close(current)));
        }
        root.addView(bar);
        body = box(true);
        grow(root, body);
    }
    void home() {
        hideKeyboard();
        current = null;
        header();
        if (!tabs.isEmpty()) {
            HorizontalScrollView strip = new HorizontalScrollView(this);
            LinearLayout items = box(false);
            for (Tab t : tabs.values()) items.addView(action("› " + t.title, GREEN, () -> show(t)));
            strip.addView(items);
            strip.setBackgroundColor(PANEL);
            body.addView(strip);
        }
        LinearLayout modes = box(false);
        for (String mode : new String[] {"All", "★", "Recent", "Settings"}) {
            grow(modes, action(mode, mode.equals(section) ? YELLOW : BLUE, () -> {
                if (mode.equals("Settings"))
                    settings();
                else {
                    section = mode;
                    home();
                }
            }));
        }
        body.addView(modes);
        int margin =
            Math.max(dp(14), (getResources().getDisplayMetrics().widthPixels - dp(900)) / 2);
        body.setPadding(margin, dp(6), margin, dp(6));
        EditText search = field(body, "Search servers and folders", filter, PLAIN);
        fill(search, PANEL, 12);
        pad(search, 16, 6);
        search.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int a, int b, int c) {}
            public void onTextChanged(CharSequence s, int a, int b, int c) {
                filter = s.toString();
                renderList();
            }
            public void afterTextChanged(Editable s) {}
        });
        ScrollView scroll = new ScrollView(this);
        list = box(true);
        scroll.addView(list);
        grow(body, scroll);
        renderList();
    }
    static String address(JSONObject p) {
        String user = p.optString("user");
        return (user.isEmpty() ? "" : user + "@") + p.optString("host") + "  ·  "
            + p.optInt("port");
    }
    void renderList() {
        list.removeAllViews();
        badges.clear();
        if (profiles.isEmpty()) {
            TextView prompt = label(">_", 44, BLUE);
            prompt.setTypeface(Typeface.MONOSPACE);
            pad(prompt, 10, 26);
            list.addView(prompt);
            TextView title = label("Your SSH servers", 24, TEXT);
            pad(title, 10, 4);
            list.addView(title);
            TextView hint = label(
                "Add a connection or import your server list from mRemoteX for Windows.", 16, SUB);
            pad(hint, 10, 14);
            list.addView(hint);
            TextView add = action("Add a server", BG, () -> edit(null));
            fill(add, BLUE, 10);
            list.addView(add);
            list.addView(action("Import from Windows", BLUE, () -> pick(1)));
            return;
        }
        Map<String, List<JSONObject>> groups = new TreeMap<>();
        for (JSONObject p : profiles.values()) {
            String id = p.optString("id");
            if (section.equals("★") && !prefs.getBoolean("star." + id, false))
                continue;
            if (section.equals("Recent") && !prefs.contains("recent." + id))
                continue;
            String group = section.equals("Recent") ? "Recently connected" : p.optString("folder");
            String terms = group + " " + p.optString("name") + " " + address(p);
            if (terms.toLowerCase(Locale.ROOT).contains(filter.trim().toLowerCase(Locale.ROOT)))
                groups.computeIfAbsent(group, k -> new ArrayList<>()).add(p);
        }
        if (groups.isEmpty())
            list.addView(label("No matching servers", 16, SUB));
        groups.forEach((name, rows) -> {
            boolean closed = filter.isEmpty() && folded.contains(name);
            TextView h = action((closed ? "▸  " : "▾  ") + (name.isEmpty() ? "Servers" : name)
                    + "   " + rows.size(),
                BLUE, () -> {
                    if (!folded.remove(name))
                        folded.add(name);
                    renderList();
                });
            h.setGravity(Gravity.CENTER_VERTICAL);
            list.addView(h);
            if (section.equals("Recent"))
                rows.sort((a, b)
                              -> Long.compare(prefs.getLong("recent." + b.optString("id"), 0),
                                  prefs.getLong("recent." + a.optString("id"), 0)));
            LinearLayout pair = null;
            boolean wide = getResources().getConfiguration().screenWidthDp >= 700;
            for (JSONObject p : rows)
                if (!closed) {
                    LinearLayout row = box(false), info = box(true);
                    pad(info, 14, 12);
                    String id = p.optString("id");
                    info.addView(label(
                        (prefs.getBoolean("star." + id, false) ? "★  " : "") + p.optString("name"),
                        17, TEXT));
                    TextView badge = label("", 13, GREEN);
                    badges.put(id, badge);
                    info.addView(badge);
                    if (section.equals("Recent"))
                        info.addView(label(java.text.DateFormat.getDateTimeInstance().format(
                                               new Date(prefs.getLong("recent." + id, 0))),
                            12, SUB));
                    info.addView(label(address(p), 14, SUB));
                    grow(row, info);
                    row.addView(action("•••", SUB, () -> options(p)));
                    fill(row, PANEL, 10);
                    row.setOnClickListener(v -> login(p, false));
                    if (wide) {
                        if (pair == null) {
                            pair = box(false);
                            list.addView(pair);
                        } else
                            pair.addView(new Space(this), dp(8), 1);
                        grow(pair, row);
                        if (pair.getChildCount() > 1)
                            pair = null;
                    } else
                        list.addView(row);
                    list.addView(new Space(this), 1, dp(6));
                }
        });
    }
    String section = "All";
    final Map<String, TextView> badges = new HashMap<>();
    final Files files = new Files(this);
    int color(String text) {
        switch (Connections.priority(text)) {
            case 5:
                return YELLOW;
            case 4:
                return 0xffdb5252;
            case 3:
                return BLUE;
            default:
                return GREEN;
        }
    }
    void badges() {
        for (Map.Entry<String, TextView> e : badges.entrySet()) {
            String badge = "";
            for (Tab t : tabs.values())
                if (e.getKey().equals(t.profile.optString("id")) && t.online) {
                    if (badge.isEmpty())
                        badge = "● Connected";
                    if (Connections.priority(t.badge) >= Connections.priority(badge)
                        && !t.badge.isEmpty())
                        badge = "● " + t.badge;
                }
            TextView v = e.getValue();
            if (!badge.contentEquals(v.getText())) {
                v.setText(badge);
                v.setTextColor(color(badge));
            }
            v.setVisibility(badge.isEmpty() ? View.GONE : View.VISIBLE);
        }
    }
    void options(JSONObject p) {
        String id = p.optString("id");
        boolean starred = prefs.getBoolean("star." + id, false);
        secure(new AlertDialog.Builder(this)
                .setTitle(p.optString("name"))
                .setItems(new String[] {"SSH shell", "tmux sessions", "Edit", "Remove from phone",
                              starred ? "Unfavorite" : "Favorite", "Forget saved login"},
                    (d, i) -> {
                        if (i < 2)
                            login(p, i == 1);
                        else if (i == 2)
                            edit(p);
                        else if (i == 4) {
                            prefs.edit().putBoolean("star." + id, !starred).apply();
                            renderList();
                        } else if (i == 5) {
                            confirm("Forget the login and disable reconnect for this server?",
                                () -> Vault.forget(this, id));
                        } else
                            secure(new AlertDialog.Builder(this)
                                    .setMessage("Remove this server from the phone?")
                                    .setNegativeButton("Cancel", null)
                                    .setPositiveButton("Remove", (a, b) -> {
                                        Vault.forget(this, id);
                                        prefs.edit()
                                            .remove("star." + id)
                                            .remove("recent." + id)
                                            .apply();
                                        profiles.remove(id);
                                        save();
                                        renderList();
                                    }));
                    }));
    }
    void edit(JSONObject old) {
        JSONObject p = old == null ? new JSONObject() : old;
        LinearLayout form = box(true);
        EditText name = field(form, "Display name", p.optString("name"), PLAIN);
        EditText host = field(form, "Host or IP address", p.optString("host"), PLAIN);
        EditText user = field(form, "Username", p.optString("user"), PLAIN);
        EditText port = field(form, "Port", p.optString("port", "22"), InputType.TYPE_CLASS_NUMBER);
        EditText group = field(form, "Folder", p.optString("folder"), PLAIN);
        AlertDialog[] dlg = new AlertDialog[1];
        dlg[0] = dialog(old == null ? "New server" : "Edit server", form, "Save", () -> {
            String h = call("validate", value(host)).optString("host");
            int n = 0;
            try {
                n = Integer.parseInt(value(port));
            } catch (NumberFormatException ignored) {
            }
            if (h.isEmpty()) {
                host.setError("Enter a host");
                return;
            }
            if (n < 1 || n > 65535) {
                port.setError("Use 1–65535");
                return;
            }
            String id = p.optString("id", UUID.randomUUID().toString());
            if (old != null && prefs.contains("login." + id)
                && (!h.equals(p.optString("host")) || n != p.optInt("port")
                    || !value(user).equals(p.optString("user")))) {
                note("Forget the saved login before changing its address or username");
                return;
            }
            profiles.put(id,
                object("id", id, "name", value(name).isEmpty() ? h : value(name), "host", h, "port",
                    n, "user", value(user), "folder", value(group), "keep", p.optInt("keep", 30)));
            save();
            dlg[0].dismiss();
            filter = "";
            folded.remove(value(group));
            home();
        });
    }
    void pick(int code) {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                       .addCategory(Intent.CATEGORY_OPENABLE)
                       .setType("*/*");
        try {
            startActivityForResult(i, code);
        } catch (ActivityNotFoundException e) {
            note("No app to choose files");
        }
    }
    @Override
    protected void onActivityResult(int code, int result, Intent intent) {
        super.onActivityResult(code, result, intent);
        if (result != RESULT_OK || intent == null || intent.getData() == null)
            return;
        Uri uri = intent.getData();
        if (!"content".equals(uri.getScheme()))
            return;
        if (code == 3 || code == 4) {
            files.chosen(code, uri);
            return;
        }
        if (code == 2) {
            selected = uri;
            if (picked != null)
                picked.run();
            return;
        }
        LinearLayout form = box(true);
        form.addView(label(
            "Select connections.json or vault.mrx. Only server names, folders, addresses, ports, "
                + "usernames and keepalive settings are saved on this phone. Existing IDs are "
                  + "skipped.",
            15, SUB));
        EditText pass = field(form, "Master password for vault.mrx", "", SECRET);
        AlertDialog[] dlg = new AlertDialog[1];
        dlg[0] = dialog("Import servers", form, "Import", () -> {
            String password = pass.getText().toString();
            pass.setText("");
            dlg[0].dismiss();
            new Thread(() -> {
                JSONArray loaded = null;
                try (InputStream in = getContentResolver().openInputStream(uri)) {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    byte[] buf = new byte[16384];
                    for (int n; (n = in.read(buf)) != -1;) {
                        if (bytes.size() + n > 8 * 1024 * 1024)
                            throw new IOException();
                        bytes.write(buf, 0, n);
                    }
                    loaded = send(bytes.toByteArray(), "import", password).optJSONArray("profiles");
                } catch (IOException | RuntimeException ignored) {
                    // Another app provides the file and can fail in any way.
                }
                JSONArray entries = loaded;
                runOnUiThread(() -> {
                    if (isDestroyed())
                        return;
                    if (entries == null) {
                        note("Check the file, master password and 8 MB size limit.");
                        return;
                    }
                    int count = profiles.size();
                    for (int i = 0; i < entries.length(); i++) {
                        JSONObject p = entries.optJSONObject(i);
                        profiles.putIfAbsent(p.optString("id"), p);
                    }
                    save();
                    note((profiles.size() - count) + " servers added");
                    if (current == null) {
                        filter = "";
                        home();
                    }
                });
            }).start();
        });
    }

    void login(JSONObject p, boolean useTmux) {
        login(p, useTmux, null);
    }
    /** The new connection takes the place of `ended`. */
    void login(JSONObject p, boolean useTmux, Tab ended) {
        if (!ready) {
            note("Trusted keys unavailable");
            return;
        }
        if (Build.VERSION.SDK_INT >= 37
            && checkSelfPermission("android.permission.ACCESS_LOCAL_NETWORK")
                != PackageManager.PERMISSION_GRANTED
            && !prefs.contains("lan")) {
            prefs.edit().putBoolean("lan", true).apply();
            requestPermissions(new String[] {"android.permission.ACCESS_LOCAL_NETWORK"}, 11);
        }
        selected = null;
        LinearLayout form = box(true);
        form.addView(label(address(p), 15, BLUE));
        EditText user = field(form, "Username", p.optString("user"), PLAIN);
        EditText pass = field(form, "Password", "", SECRET);
        TextView key = action("Choose a private key", BLUE, () -> pick(2));
        picked = () -> {
            key.setText("Key selected · change");
            pass.setHint("Key passphrase");
            pass.setText("");
        };
        form.addView(key);
        CheckBox tmux = new CheckBox(this);
        tmux.setText("Browse tmux sessions");
        tmux.setChecked(useTmux);
        form.addView(tmux);
        CheckBox remember = new CheckBox(this);
        remember.setText("Save login with biometrics");
        form.addView(remember);
        CheckBox reconnect = new CheckBox(this);
        reconnect.setText("Reconnect · keep login in memory until closed");
        reconnect.setChecked(prefs.getBoolean("retry", true));
        form.addView(reconnect);
        boolean saved = prefs.contains("login." + p.optString("id"));
        if (saved)
            user.setText(prefs.getString("account." + p.optString("id"), p.optString("user")));
        CheckBox unlock = new CheckBox(this);
        if (saved) {
            unlock.setText("Use biometric login");
            unlock.setChecked(true);
            form.addView(unlock);
            Runnable toggle = () -> {
                int visibility = unlock.isChecked() ? View.GONE : View.VISIBLE;
                pass.setVisibility(visibility);
                key.setVisibility(visibility);
                remember.setVisibility(visibility);
            };
            unlock.setOnCheckedChangeListener((box, on) -> toggle.run());
            toggle.run();
        }
        AlertDialog[] dlg = new AlertDialog[1];
        dlg[0] = dialog(p.optString("name"), form, "Connect", () -> {
            if (value(user).isEmpty()) {
                user.setError("Enter a username");
                return;
            }
            Tab t = new Tab();
            t.id = ++serial;
            t.title = p.optString("name");
            t.profile = p;
            t.tmux = tmux.isChecked();
            t.address = p.optString("host") + "  ·  " + p.optInt("port");
            t.user = value(user);
            boolean retry = reconnect.isChecked();
            prefs.edit().putBoolean("retry", retry).apply();
            java.util.function.Consumer<Vault.Access> go = a -> connect(t, ended, a, retry);
            Uri uri = selected;
            byte[] password = pass.getText().toString().getBytes(StandardCharsets.UTF_8);
            pass.setText("");
            dlg[0].dismiss();
            if (unlock.isChecked()) {
                Arrays.fill(password, (byte) 0);
                Vault.authorize(this, t, null, go);
                return;
            }
            boolean saveLogin = remember.isChecked();
            new Thread(() -> {
                byte[] keyData = null;
                if (uri != null) {
                    try (InputStream in = getContentResolver().openInputStream(uri)) {
                        byte[] buffer = new byte[1024 * 1024 + 1];
                        try {
                            int n = 0, len;
                            while (n < buffer.length
                                && (len = in.read(buffer, n, buffer.length - n)) > 0)
                                n += len;
                            if (n == 0 || n >= buffer.length)
                                throw new IOException();
                            keyData = Arrays.copyOf(buffer, n);
                        } finally {
                            Arrays.fill(buffer, (byte) 0);
                        }
                    } catch (IOException | RuntimeException e) {
                        Arrays.fill(password, (byte) 0);
                        runOnUiThread(() -> note("Cannot read key (1 MiB maximum)"));
                        return;
                    }
                }
                Vault.Access a = new Vault.Access(password, keyData);
                runOnUiThread(() -> {
                    if (isDestroyed())
                        a.wipe();
                    else if (saveLogin)
                        Vault.authorize(this, t, a, go);
                    else
                        go.accept(a);
                });
            }).start();
        });
        dlg[0].setOnDismissListener(d -> {
            picked = null;
            selected = null;
            pass.setText("");
        });
    }
    void close(Tab t) {
        secure(new AlertDialog.Builder(this)
                .setMessage("Close the SSH connection to " + t.title + "?")
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Close", (d, i) -> {
                    discard(t);
                    home();
                }));
    }
    void tabsMenu() {
        Tab[] all = tabs.values().toArray(new Tab[0]);
        String[] names = new String[all.length];
        for (int i = 0; i < all.length; i++) {
            Tab tab = all[i];
            JSONObject frame = call("frame", tab.id);
            if (frame.has("screen"))
                tab.terminal.frame(frame.optJSONObject("screen"));
            names[i] = (tab == current ? "● " : "") + tab.title + "  ·  "
                + frame.optString("status", "Closed")
                + (tab.badge.isEmpty() ? "" : "\n" + tab.badge);
        }
        secure(new AlertDialog.Builder(this).setItems(names, (d, i) -> show(all[i])));
    }
    TextView status;
    String lastRows;
    AlertDialog asking, challenge;
    void answer(Tab t, JSONObject q) {
        LinearLayout form = box(true);
        form.addView(label(t.address + "\n" + q.optString("title"), 15, SUB));
        JSONArray prompts = q.optJSONArray("fields");
        List<EditText> fields = new ArrayList<>();
        for (int i = 0; i < prompts.length(); i++) {
            form.addView(label(prompts.optString(i), 15, TEXT));
            fields.add(field(form, "Response", "", SECRET));
        }
        boolean[] sent = {false};
        challenge = dialog("SSH verification", form, "Send", () -> {
            JSONArray values = new JSONArray();
            for (EditText field : fields) values.put(field.getText().toString());
            sent[0] = true;
            call("answer", t.id, values);
            challenge.dismiss();
        });
        challenge.setOnDismissListener(d -> {
            if (!sent[0])
                call("answer", t.id, JSONObject.NULL);
            for (EditText field : fields) field.setText("");
            challenge = null;
        });
    }
    void show(Tab t) {
        hideKeyboard();
        current = t;
        if (t.alertTarget == null || t.alertTarget.equals(t.target))
            getSystemService(NotificationManager.class).cancel(100 + t.id);
        header();
        lastRows = null;
        status = label(t.state, 13, t.state.equals("Connected") ? GREEN : SUB);
        pad(status, 12, 3);
        body.addView(status);
        terminal(t);
    }
    void terminal(Tab t) {
        while (body.getChildCount() > 1) body.removeViewAt(1);
        ViewGroup parent = (ViewGroup) t.terminal.getParent();
        if (parent != null)
            parent.removeView(t.terminal);
        workspace = box(true);
        grow(body, workspace);
        compact = false;
        grow(workspace, t.terminal);
        workspace.addView(t.terminal.tools(false));
        t.terminal.requestFocus();
    }
    @Override
    public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        if (current == null && list != null) {
            int margin =
                Math.max(dp(14), (getResources().getDisplayMetrics().widthPixels - dp(900)) / 2);
            body.setPadding(margin, dp(6), margin, dp(6));
            renderList();
        }
    }
    void toggleFull() {
        if (current == null || workspace == null || !"Connected".equals(current.state))
            return;
        full = !full;
        adapt();
        workspace.removeViewAt(1);
        workspace.addView(current.terminal.tools(compact), compact ? -2 : -1, compact ? -1 : -2);
        current.terminal.requestFocus();
    }
    void adapt() {
        if (current == null || workspace == null)
            return;
        boolean small = root.getHeight() - root.getPaddingTop() - root.getPaddingBottom() < dp(230)
            && current.state.equals("Connected") && workspace.getParent() == body;
        boolean left = full && !"Connected".equals(current.state);
        if (left)
            full = false;
        int visibility = small || full ? View.GONE : View.VISIBLE;
        root.getChildAt(0).setVisibility(visibility);
        status.setVisibility(visibility);
        if (small == compact && !left)
            return;
        compact = small;
        workspace.setOrientation(small ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        current.terminal.setLayoutParams(
            new LinearLayout.LayoutParams(small ? 0 : -1, small ? -1 : 0, 1));
        workspace.removeViewAt(1);
        workspace.addView(current.terminal.tools(small), small ? -2 : -1, small ? -1 : -2);
    }
    static Map<String, Tab> openTabs(Tab source) {
        Map<String, Tab> open = new HashMap<>();
        for (Tab tab : tabs.values())
            if (tab.online && tab.target != null && !tab.target.isEmpty()
                && tab.profile.optString("id").equals(source.profile.optString("id"))
                && Objects.equals(tab.user, source.user)
                && Objects.equals(tab.address, source.address))
                open.put(tab.target, tab);
        return open;
    }
    void sessions(Tab t, JSONObject frame) {
        String rows = frame.optString("sessions");
        if (t.resume == null) t.target = null;
        Map<String, Tab> open = openTabs(t);
        String signature = rows + open.keySet();
        if (signature.equals(lastRows))
            return;
        lastRows = signature;
        adapt();
        workspace = null;
        // Agents change the rows all the time: the list stays where the finger left it.
        View before = body.getChildAt(1);
        int offset = before instanceof ScrollView ? before.getScrollY() : 0;
        while (body.getChildCount() > 1) body.removeViewAt(1);
        ScrollView scroll = new ScrollView(this);
        scroll.post(() -> scroll.scrollTo(0, offset));
        LinearLayout choices = box(true);
        pad(choices, 14, 4);
        scroll.addView(choices);
        grow(body, scroll);
        choices.addView(action("＋ New tmux session", GREEN, () -> manage(t, "create", "", "")));
        choices.addView(action("Open SSH shell", BLUE, () -> start(t, "")));
        JSONArray a = frame.optJSONArray("sessions");
        if (a == null || a.length() == 0) {
            choices.addView(
                label(a == null ? (frame.isNull("sessions") ? "Looking for tmux…" : rows)
                                : "No tmux sessions",
                    16, SUB));
            return;
        }
        List<JSONArray> sorted = new ArrayList<>();
        for (int i = 0; i < a.length(); i++) sorted.add(a.optJSONArray(i));
        sorted.sort(Comparator.comparing((JSONArray r) -> !prefs.getBoolean(pin(t, r), false))
                        .thenComparing(r -> !open.containsKey(r.optString(0))));
        for (JSONArray row : sorted) {
            String name = row.optString(1), id = row.optString(0), key = pin(t, row);
            boolean pinned = prefs.getBoolean(key, false);
            TextView item = action((pinned ? "★ " : "") + (open.containsKey(id) ? "● " : "")
                    + name + "  ·  " + row.optInt(4)
                    + " attached\n" + row.optString(2),
                color(row.optString(2)), () -> {
                    Tab existing = openTabs(t).get(id);
                    if (existing != null)
                        show(existing);
                    else
                        start(t, id);
                });
            item.setGravity(Gravity.CENTER_VERTICAL);
            pad(item, 12, 12);
            fill(item, PANEL, 10);
            LinearLayout line = box(false);
            grow(line, item);
            line.addView(action("•••", BLUE,
                ()
                    -> secure(new AlertDialog.Builder(this).setTitle(name).setItems(
                        new String[] {pinned ? "Unpin" : "Pin", "Rename", "End session"},
                        (d, i) -> {
                            if (i == 0) {
                                prefs.edit().putBoolean(key, !pinned).apply();
                                lastRows = null;
                            } else if (i == 1)
                                manage(t, "rename", id, name);
                            else
                                confirm("End " + name + " and its running programs?",
                                    () -> manage(t, "end", id, name));
                        }))));
            choices.addView(line);
            choices.addView(new Space(this), 1, dp(8));
        }
    }
    void start(Tab t, String target) {
        if (call("start", t.id, target).has("error")) {
            note("Session no longer available");
            return;
        }
        t.target = target;
        // Otherwise a later detach would go back to the session from before the reconnect.
        t.resume = null;
        lastRows = null;
        terminal(t);
    }
    void refresh(Tab t) {
        if (t.reopened) {
            t.reopened = false;
            show(t);
            t.terminal.resize();
        }
        JSONObject f = call("frame", t.id);
        if (challenge != null && f.isNull("challenge"))
            challenge.dismiss();
        if (challenge == null && !f.isNull("challenge"))
            answer(t, f.optJSONObject("challenge"));
        String next = f.optString("status", "Closed");
        if (f.optBoolean("retry") && t.access != null && t.ever && t.attempts < 5)
            next += " · reconnecting";
        if (!next.equals(t.state)) {
            t.state = next;
            status.setText(next);
            adapt();
            status.setTextColor(next.equals("Connected") ? GREEN : SUB);
        }
        // The connection can end before the answer.
        if (asking != null && f.isNull("question"))
            asking.dismiss();
        if (asking == null && !f.isNull("question")) {
            asking = secure(new AlertDialog.Builder(this)
                    .setTitle("Verify host key")
                    .setMessage(t.address + "\n\n" + f.optString("question")
                        + "\n\nCheck this fingerprint with the server owner before trusting it.")
                    .setNegativeButton("Reject", (d, i) -> call("trust", t.id, false))
                    .setPositiveButton("Trust", (d, i) -> call("trust", t.id, true))
                    .setOnCancelListener(d -> call("trust", t.id, false))
                    .setOnDismissListener(d -> asking = null));
        }
        if (f.has("sessions"))
            sessions(t, f);
        else if (workspace == null) {
            lastRows = null;
            terminal(t);
        }
        if (f.has("screen"))
            t.terminal.frame(f.optJSONObject("screen"));
        if ((next.startsWith("Disconnected") || next.equals("Closed")) && lastRows == null) {
            lastRows = "closed";
            JSONObject saved = profiles.getOrDefault(t.profile.optString("id"), t.profile);
            body.addView(action("Connect again", BLUE, () -> login(saved, t.tmux, t)));
        }
    }
    final Runnable tick = new Runnable() {
        public void run() {
            shown = current;
            if (current != null)
                refresh(current);
            else
                badges();
            handler.postDelayed(this,
                current == null                         ? 250
                    : current.state.equals("Connected") ? 33
                                                        : 150);
        }
    };
    String pin(Tab t, JSONArray row) {
        return "pin." + t.profile.optString("id") + "." + row.optString(0);
    }
    void confirm(String message, Runnable yes) {
        secure(new AlertDialog.Builder(this)
                .setMessage(message)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Confirm", (d, i) -> yes.run()));
    }
    void prompt(String title, String initial, java.util.function.Consumer<String> done) {
        LinearLayout form = box(true);
        EditText text = field(form, "Name", initial, PLAIN);
        AlertDialog[] dialog = new AlertDialog[1];
        dialog[0] = dialog(title, form, "Continue", () -> {
            String name = value(text);
            if (name.isEmpty() || name.equals(".") || name.equals("..") || name.contains("/")) {
                text.setError("Enter a name without slashes");
                return;
            }
            dialog[0].dismiss();
            done.accept(name);
        });
    }
    void manage(Tab t, String op, String id, String name) {
        java.util.function.Consumer<String> run = value -> new Thread(() -> {
            boolean ok = !call("manage", t.id, op, id, value).has("error");
            runOnUiThread(()
                              -> note(ok ? "Session updated · refreshing"
                                         : "Cannot change session. Check its name and status."));
        }).start();
        if (op.equals("end"))
            run.accept("");
        else
            prompt(op.equals("create") ? "New session" : "Rename · letters, digits, - or _", name,
                run);
    }
    void cycle(int id, int delta) {
        List<Tab> all = new ArrayList<>(tabs.values());
        if (current != null && current.id == id && all.size() > 1)
            show(all.get(Math.floorMod(all.indexOf(current) + delta, all.size())));
    }
    static final String DEFAULT_KEYS =
        "Ctrl Esc Tab left up down right enter backspace shift-tab ^C Paste A− A+";
    void settings() {
        LinearLayout form = box(true);
        CheckBox light = new CheckBox(this);
        light.setText("Light theme");
        light.setChecked(prefs.getBoolean("light", false));
        form.addView(light);
        form.addView(label("Shortcut order · separate keys with spaces", 15, SUB));
        EditText keys = field(form, "Keys", prefs.getString("keys", DEFAULT_KEYS), PLAIN);
        form.addView(label(DEFAULT_KEYS + " home end delete pageup pagedown F1–F12", 14, BLUE));
        form.addView(
            label("Quick commands · stored on this device. Never enter secrets.", 15, SUB));
        EditText commands =
            field(form, "One command per line", prefs.getString("commands", ""), PLAIN);
        commands.setSingleLine(false);
        commands.setMinLines(3);
        form.addView(action(
            "Clear recent history", BLUE, () -> confirm("Clear recent connection times?", () -> {
                SharedPreferences.Editor e = prefs.edit();
                for (String id : profiles.keySet()) e.remove("recent." + id);
                e.apply();
                home();
            })));
        AlertDialog[] d = new AlertDialog[1];
        d[0] = dialog("Settings", form, "Save", () -> {
            String order = value(keys);
            for (String key : order.split("\\s+")) {
                if (!Arrays.asList((DEFAULT_KEYS + " home end delete pageup pagedown").split(" "))
                        .contains(key)
                    && !key.matches("F([1-9]|1[0-2])")) {
                    keys.setError("Unknown key · " + key);
                    return;
                }
            }
            prefs.edit()
                .putString("keys", order)
                .putString("commands", value(commands))
                .putBoolean("light", light.isChecked())
                .apply();
            d[0].dismiss();
            recreate();
        });
    }
}
