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

    static final int BG = 0xff0f1723, PANEL = 0xff192638, TEXT = 0xffedf4fc, SUB = 0xffacc0d7,
                     BLUE = 0xff89c4ff, YELLOW = 0xffffc62e, GREEN = 0xff63daba;
    final Map<String, JSONObject> profiles = new LinkedHashMap<>();
    final Map<Integer, Tab> tabs = new LinkedHashMap<>();
    final Set<String> folded = new HashSet<>();
    final Handler handler = new Handler(Looper.getMainLooper());
    LinearLayout root, body, list, workspace;
    boolean compact;
    SharedPreferences prefs;
    // The old activity may be destroyed after a new one starts: its tabs must not share IDs.
    static int serial;
    Tab current;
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
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        prefs = getSharedPreferences("phone", MODE_PRIVATE);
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
        home();
    }
    void save() {
        prefs.edit().putString("servers", new JSONArray(profiles.values()).toString()).apply();
    }
    void hideKeyboard() {
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(root.getWindowToken(), 0);
    }
    @Override
    public void onBackPressed() {
        back();
    }
    void back() {
        if (current != null)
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
        super.onPause();
    }
    @Override
    protected void onDestroy() {
        for (Tab t : tabs.values()) {
            call("close", t.id);
        }
        super.onDestroy();
    }
    void header() {
        workspace = null;
        root.removeAllViews();
        LinearLayout bar = box(false);
        pad(bar, 6, 2);
        if (current == null) {
            ImageView icon = new ImageView(this);
            icon.setImageDrawable(getApplicationInfo().loadIcon(getPackageManager()));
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
        pad(body, 14, 6);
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
        return (user.isEmpty() ? "" : user + "@") + p.optString("host") + "  ·  " + p.optInt("port");
    }
    void renderList() {
        list.removeAllViews();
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
            String group = p.optString("folder");
            String terms = group + " " + p.optString("name") + " " + address(p);
            if (terms.toLowerCase(Locale.ROOT).contains(filter.trim().toLowerCase(Locale.ROOT)))
                groups.computeIfAbsent(group, k -> new ArrayList<>()).add(p);
        }
        if (groups.isEmpty())
            list.addView(label("No matching servers", 16, SUB));
        groups.forEach((name, rows) -> {
            boolean closed = filter.isEmpty() && folded.contains(name);
            TextView h = action(
                (closed ? "▸  " : "▾  ") + (name.isEmpty() ? "Servers" : name) + "   " + rows.size(),
                BLUE, () -> {
                    if (!folded.remove(name))
                        folded.add(name);
                    renderList();
                });
            h.setGravity(Gravity.CENTER_VERTICAL);
            list.addView(h);
            for (JSONObject p : rows)
                if (!closed) {
                    LinearLayout row = box(false), info = box(true);
                    pad(info, 14, 12);
                    info.addView(label(p.optString("name"), 17, TEXT));
                    info.addView(label(address(p), 14, SUB));
                    grow(row, info);
                    row.addView(action("•••", SUB, () -> options(p)));
                    fill(row, PANEL, 10);
                    row.setOnClickListener(v -> login(p, false));
                    list.addView(row);
                    list.addView(new Space(this), 1, dp(6));
                }
        });
    }
    void options(JSONObject p) {
        secure(new AlertDialog.Builder(this)
            .setTitle(p.optString("name"))
            .setItems(new String[] {"SSH shell", "tmux sessions", "Edit", "Remove from phone"},
                (d, i) -> {
                    if (i < 2)
                        login(p, i == 1);
                    else if (i == 2)
                        edit(p);
                    else
                        secure(new AlertDialog.Builder(this)
                            .setMessage("Remove this server from the phone?")
                            .setNegativeButton("Cancel", null)
                            .setPositiveButton("Remove",
                                (a, b) -> {
                                    profiles.remove(p.optString("id"));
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
            profiles.put(id,
                object("id", id, "name", value(name).isEmpty() ? h : value(name), "host", h, "port", n,
                    "user", value(user), "folder", value(group), "keep", p.optInt("keep", 30)));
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
        if (code == 2) {
            selected = uri;
            if (picked != null)
                picked.run();
            return;
        }
        LinearLayout form = box(true);
        form.addView(label(
            "Select connections.json or vault.mrx. Only server names, folders, addresses, ports, "
            + "usernames and keepalive settings are saved on this phone. Existing IDs are skipped.",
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
            ParcelFileDescriptor file = null;
            if (selected != null) {
                try {
                    file = getContentResolver().openFileDescriptor(selected, "r");
                } catch (IOException | RuntimeException ignored) {
                }
                if (file == null) {
                    note("Cannot open key file");
                    return;
                }
            }
            JSONObject reply = call("open", t.id, p.optString("host"), p.optInt("port"), value(user),
                pass.getText().toString(), file == null ? JSONObject.NULL : file.getFd(),
                p.optInt("keep", 30), t.tmux);
            if (file != null)
                try {
                    file.close();
                } catch (IOException ignored) {
                }
            pass.setText("");
            if (reply.has("error")) {
                note("Cannot start SSH");
                return;
            }
            dlg[0].dismiss();
            if (ended != null) {
                call("close", ended.id);
                tabs.remove(ended.id);
            }
            tabs.put(t.id, t);
            t.terminal = new Terminal(this, t.id);
            show(t);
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
            .setPositiveButton("Close",
                (d, i) -> {
                    call("close", t.id);
                    tabs.remove(t.id);
                    home();
                }));
    }
    void tabsMenu() {
        Tab[] all = tabs.values().toArray(new Tab[0]);
        String[] names = new String[all.length];
        for (int i = 0; i < all.length; i++) {
            Tab tab = all[i];
            JSONObject frame = call("frame", tab.id);
            if (frame.has("screen")) tab.terminal.frame(frame.optJSONObject("screen"));
            names[i] = tab.title + "  ·  " + frame.optString("status", "Closed");
        }
        secure(new AlertDialog.Builder(this).setItems(names, (d, i) -> show(all[i])));
    }
    TextView status;
    String lastRows;
    AlertDialog asking;
    void show(Tab t) {
        hideKeyboard();
        current = t;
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
    void adapt() {
        if (current == null || workspace == null)
            return;
        boolean small = root.getHeight() - root.getPaddingTop() - root.getPaddingBottom() < dp(230)
            && current.state.equals("Connected") && workspace.getParent() == body;
        if (small == compact)
            return;
        compact = small;
        root.getChildAt(0).setVisibility(small ? View.GONE : View.VISIBLE);
        status.setVisibility(small ? View.GONE : View.VISIBLE);
        workspace.setOrientation(small ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
        current.terminal.setLayoutParams(
            new LinearLayout.LayoutParams(small ? 0 : -1, small ? -1 : 0, 1));
        workspace.removeViewAt(1);
        workspace.addView(current.terminal.tools(small), small ? -2 : -1, small ? -1 : -2);
    }
    void sessions(Tab t, JSONObject frame) {
        String rows = frame.optString("sessions");
        if (rows.equals(lastRows))
            return;
        lastRows = rows;
        adapt();
        workspace = null;
        while (body.getChildCount() > 1) body.removeViewAt(1);
        ScrollView scroll = new ScrollView(this);
        LinearLayout choices = box(true);
        pad(choices, 14, 4);
        scroll.addView(choices);
        grow(body, scroll);
        choices.addView(action("Open SSH shell", BLUE, () -> start(t, "")));
        JSONArray a = frame.optJSONArray("sessions");
        if (a == null || a.length() == 0) {
            choices.addView(label(a == null ? (frame.isNull("sessions") ? "Looking for tmux…" : rows)
                                            : "No tmux sessions",
                16, SUB));
            return;
        }
        for (int i = 0; i < a.length(); i++) {
            JSONArray row = a.optJSONArray(i);
            TextView item = action(
                row.optString(1) + "\n" + row.optString(2), TEXT, () -> start(t, row.optString(0)));
            item.setGravity(Gravity.CENTER_VERTICAL);
            pad(item, 12, 12);
            fill(item, PANEL, 10);
            choices.addView(item);
            choices.addView(new Space(this), 1, dp(8));
        }
    }
    void start(Tab t, String target) {
        if (call("start", t.id, target).has("error")) {
            note("Session no longer available");
            return;
        }
        lastRows = null;
        terminal(t);
    }
    void refresh(Tab t) {
        JSONObject f = call("frame", t.id);
        String next = f.optString("status", "Closed");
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
            if (current != null)
                refresh(current);
            handler.postDelayed(this,
                current == null                         ? 250
                    : current.state.equals("Connected") ? 33
                                                        : 150);
        }
    };
}
