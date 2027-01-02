package io.mremotex;

import android.content.*;
import android.graphics.*;
import android.text.InputType;
import android.view.*;
import android.view.inputmethod.*;
import android.widget.*;
import java.util.Locale;
import org.json.*;

final class Terminal extends View {
    private final Main app;
    private final int id;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private JSONObject screen;
    private float width, height, baseline, lastY;
    private int size;
    private boolean ctrl, moved, pinched;
    private TextView control;
    private final ScaleGestureDetector scale;

    Terminal(Main app, int id) {
        super(app);
        this.app = app;
        this.id = id;
        setBackgroundColor(0xff1e1e1e);
        setFocusableInTouchMode(true);
        paint.setTypeface(Typeface.MONOSPACE);
        size = app.prefs.getInt("font", 12);
        scale =
            new ScaleGestureDetector(app, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
                float zoom;
                public boolean onScaleBegin(ScaleGestureDetector d) {
                    zoom = size;
                    return true;
                }
                public boolean onScale(ScaleGestureDetector d) {
                    zoom *= d.getScaleFactor();
                    font(Math.round(zoom));
                    return true;
                }
            });
    }
    void frame(JSONObject f) {
        screen = f;
        invalidate();
    }
    void font(int next) {
        next = Math.max(7, Math.min(next, 28));
        // A pinch reports every move: the server needs to hear only of a new size.
        if (next == size)
            return;
        size = next;
        app.prefs.edit().putInt("font", size).apply();
        resize();
    }
    void resize() {
        if (getWidth() == 0 || getHeight() == 0)
            return;
        paint.setTextSize(app.dp(size));
        paint.setFakeBoldText(false);
        width = paint.measureText("M");
        baseline = -paint.ascent();
        height = (float) Math.ceil(paint.descent() + baseline);
        Main.call("resize", id, (int) (getWidth() / width), (int) (getHeight() / height));
    }
    @Override
    protected void onSizeChanged(int w, int h, int oldW, int oldH) {
        resize();
    }
    @Override
    protected void onDraw(Canvas c) {
        if (screen == null)
            return;
        JSONArray runs = screen.optJSONArray("runs");
        for (int i = 0; i < runs.length(); i++) {
            JSONArray r = runs.optJSONArray(i);
            float x = r.optInt(1) * width, y = r.optInt(0) * height;
            paint.setColor(r.optBoolean(10) ? 0xff315f90 : r.optInt(5));
            c.drawRect(x, y, x + width * r.optInt(2), y + height, paint);
            paint.setColor(r.optInt(4));
            paint.setFakeBoldText(r.optBoolean(6));
            paint.setUnderlineText(r.optBoolean(7));
            paint.setTextSkewX(r.optBoolean(8) ? -.2f : 0);
            paint.setStrikeThruText(r.optBoolean(9));
            c.drawText(r.optString(3), x, y + baseline, paint);
        }
        JSONArray cursor = screen.optJSONArray("cursor");
        if (cursor != null) {
            float x = cursor.optInt(0) * width, y = cursor.optInt(1) * height;
            paint.setColor(0x99a8d7ff);
            c.drawRect(x, y, x + width, y + height, paint);
        }
    }
    private float downX, downY;
    private boolean selecting, horizontal;
    private final Runnable hold = this::beginSelection;
    private void beginSelection() {
        if (!isAttachedToWindow())
            return;
        selecting = moved = true;
        performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
        Main.call("select", id, (int) (downX / width), (int) (downY / height));
    }
    void copy() {
        JSONObject result = Main.call("copy", id);
        String text = result.isNull("text") ? "" : result.optString("text");
        if (text.isEmpty()) {
            Main.call("clear", id);
            return;
        }
        Main.secure(new android.app.AlertDialog.Builder(app)
                .setTitle("Copy selection?")
                .setMessage(text.substring(0, Math.min(text.length(), 500)))
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Copy",
                    (d, i) -> {
                        ClipData clip = ClipData.newPlainText("Terminal", text);
                        if (android.os.Build.VERSION.SDK_INT >= 33) {
                            android.os.PersistableBundle extras =
                                new android.os.PersistableBundle();
                            extras.putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true);
                            clip.getDescription().setExtras(extras);
                        }
                        app.getSystemService(ClipboardManager.class).setPrimaryClip(clip);
                    })
                .setOnDismissListener(d -> Main.call("clear", id)));
    }
    @Override
    public boolean onTouchEvent(MotionEvent e) {
        scale.onTouchEvent(e);
        if (e.getPointerCount() > 1 || scale.isInProgress()) {
            removeCallbacks(hold);
            if (selecting)
                Main.call("clear", id);
            selecting = false;
            moved = pinched = true;
            return true;
        }
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = e.getX();
                downY = lastY = e.getY();
                horizontal = selecting = false;
                postDelayed(hold, ViewConfiguration.getLongPressTimeout());
                moved = pinched = false;
                break;
            case MotionEvent.ACTION_MOVE:
                // The finger left over from a pinch is somewhere else: no jump.
                if (pinched)
                    break;
                if (selecting) {
                    Main.call("extend", id, Math.max(0, (int) (e.getX() / width)),
                        Math.max(0, (int) (e.getY() / height)));
                    break;
                }
                float dx = Math.abs(e.getX() - downX), dy = Math.abs(e.getY() - downY);
                if (Math.max(dx, dy) > ViewConfiguration.get(app).getScaledTouchSlop()) {
                    removeCallbacks(hold);
                    if (!moved)
                        horizontal = dx > 2 * dy;
                    moved = true;
                }
                if (horizontal)
                    break;
                int lines = (int) ((e.getY() - lastY) / height);
                if (lines != 0) {
                    moved = true;
                    lastY += lines * height;
                    Main.call("scroll", id, lines, Math.max(0, (int) (e.getX() / width)),
                        Math.max(0, (int) (e.getY() / height)));
                }
                break;
            case MotionEvent.ACTION_CANCEL:
                removeCallbacks(hold);
                if (selecting)
                    Main.call("clear", id);
                break;
            case MotionEvent.ACTION_UP:
                removeCallbacks(hold);
                if (selecting)
                    copy();
                else if (horizontal && !pinched && Math.abs(e.getX() - downX) > app.dp(75))
                    app.cycle(id, e.getX() < downX ? 1 : -1);
                else if (!moved)
                    performClick();
                break;
        }
        return true;
    }
    @Override
    public boolean performClick() {
        super.performClick();
        requestFocus();
        app.getSystemService(InputMethodManager.class).showSoftInput(this, 0);
        return true;
    }
    void key(String name, boolean modifier) {
        key(name, modifier, false);
    }
    void key(String name, boolean modifier, boolean shift) {
        Main.call("key", id, name, ctrl || modifier, shift);
        setCtrl(false);
    }
    void setCtrl(boolean on) {
        ctrl = on;
        if (control != null)
            control.setTextColor(on ? Main.YELLOW : Main.BLUE);
    }
    void text(String s) {
        if (s.isEmpty())
            return;
        if (ctrl && s.length() == 1)
            key(s.toLowerCase(Locale.ROOT), true);
        else if (s.equals("\n") || s.equals("\r"))
            key("enter", false);
        // Keyboards also commit whole words: only line ends and other controls can run something.
        else if (s.length() > 1 && s.chars().anyMatch(Character::isISOControl))
            confirm(s);
        else
            Main.call("text", id, s);
    }
    void confirm(String s) {
        String shown = s.length() <= 500
            ? s
            : s.substring(0, 500) + "…\n\n" + s.length() + " characters in total";
        Main.secure(new android.app.AlertDialog.Builder(app)
                .setTitle("Paste into terminal?")
                .setMessage("This may run commands.\n\n" + shown)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Paste", (d, i) -> Main.call("paste", id, s)));
    }
    @Override
    public boolean onCheckIsTextEditor() {
        return true;
    }
    @Override
    public InputConnection onCreateInputConnection(EditorInfo out) {
        out.inputType = InputType.TYPE_NULL;
        out.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI
            | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | EditorInfo.IME_ACTION_NONE;
        return new BaseInputConnection(this, false) {
            // The base class would keep it and type it once more after commitText.
            private String composing = "";
            @Override
            public boolean setComposingText(CharSequence s, int pos) {
                composing = s.toString();
                return true;
            }
            @Override
            public boolean finishComposingText() {
                String s = composing;
                composing = "";
                text(s);
                return true;
            }
            @Override
            public boolean commitText(CharSequence s, int pos) {
                composing = "";
                text(s.toString());
                return true;
            }
            @Override
            public boolean deleteSurroundingText(int before, int after) {
                for (int i = 0; i < Math.min(before, 100); i++) key("backspace", false);
                return true;
            }
            @Override
            public boolean performEditorAction(int action) {
                key("enter", false);
                return true;
            }
        };
    }
    @Override
    public boolean onKeyDown(int code, KeyEvent e) {
        String name = null;
        switch (code) {
            case KeyEvent.KEYCODE_F11:
                if (e.getRepeatCount() == 0) app.toggleFull();
                return true;
            case KeyEvent.KEYCODE_ENTER:
                name = "enter";
                break;
            case KeyEvent.KEYCODE_DEL:
                name = "backspace";
                break;
            case KeyEvent.KEYCODE_TAB:
                name = "tab";
                break;
            case KeyEvent.KEYCODE_ESCAPE:
                name = "escape";
                break;
            case KeyEvent.KEYCODE_DPAD_LEFT:
                name = "left";
                break;
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                name = "right";
                break;
            case KeyEvent.KEYCODE_DPAD_UP:
                name = "up";
                break;
            case KeyEvent.KEYCODE_DPAD_DOWN:
                name = "down";
                break;
            case KeyEvent.KEYCODE_MOVE_HOME:
                name = "home";
                break;
            case KeyEvent.KEYCODE_MOVE_END:
                name = "end";
                break;
            case KeyEvent.KEYCODE_PAGE_UP:
                name = "pageup";
                break;
            case KeyEvent.KEYCODE_PAGE_DOWN:
                name = "pagedown";
                break;
            case KeyEvent.KEYCODE_FORWARD_DEL:
                name = "delete";
                break;
            case KeyEvent.KEYCODE_INSERT:
                name = "insert";
                break;
        }
        if (code >= KeyEvent.KEYCODE_F1 && code <= KeyEvent.KEYCODE_F12)
            name = "f" + (code - KeyEvent.KEYCODE_F1 + 1);
        if (name != null) {
            key(name, e.isCtrlPressed(), e.isShiftPressed());
            return true;
        }
        if (e.isCtrlPressed() && code >= KeyEvent.KEYCODE_A && code <= KeyEvent.KEYCODE_Z) {
            key(String.valueOf((char) ('a' + code - KeyEvent.KEYCODE_A)), true);
            return true;
        }
        // With Ctrl the layout gives nothing: Ctrl+[ and Ctrl+] would be lost.
        int cp = e.getUnicodeChar(e.getMetaState() & ~KeyEvent.META_CTRL_MASK);
        if (cp > 0 && e.isCtrlPressed()) {
            key(cp == ' ' ? "space" : new String(Character.toChars(cp)), true);
            return true;
        }
        if (cp > 0) {
            text(new String(Character.toChars(cp)));
            return true;
        }
        return super.onKeyDown(code, e);
    }
    View tools(boolean side) {
        FrameLayout strip = side ? new ScrollView(app) : new HorizontalScrollView(app);
        LinearLayout row = app.box(side);
        strip.addView(row);
        strip.setBackgroundColor(Main.PANEL);
        row.addView(app.action(app.full ? "Exit" : "Full", Main.BLUE, app::toggleFull));
        for (String item : app.prefs.getString("keys", Main.DEFAULT_KEYS).split("\\s+")) {
            switch (item) {
                case "Ctrl":
                    control = app.action(item, Main.BLUE, () -> setCtrl(!ctrl));
                    row.addView(control);
                    setCtrl(ctrl);
                    break;
                case "shift-tab":
                    row.addView(app.action("⇧Tab", Main.TEXT, () -> key("tab", false, true)));
                    break;
                case "^C":
                    row.addView(app.action(item, Main.BLUE, () -> key("c", true)));
                    break;
                case "Paste":
                    row.addView(app.action(item, Main.BLUE, () -> {
                        ClipData clip =
                            app.getSystemService(ClipboardManager.class).getPrimaryClip();
                        if (clip != null && clip.getItemCount() > 0
                            && clip.getItemAt(0).getText() != null)
                            confirm(clip.getItemAt(0).getText().toString());
                    }));
                    break;
                case "A−":
                case "A+":
                    row.addView(app.action(
                        item, Main.BLUE, () -> font(size + (item.equals("A+") ? 1 : -1))));
                    break;
                default:
                    String name = item.toLowerCase(Locale.ROOT);
                    String title = item;
                    switch (name) {
                        case "esc":
                            name = "escape";
                            break;
                        case "left":
                            title = "←";
                            break;
                        case "right":
                            title = "→";
                            break;
                        case "up":
                            title = "↑";
                            break;
                        case "down":
                            title = "↓";
                            break;
                        case "enter":
                            title = "↵";
                            break;
                        case "backspace":
                            title = "⌫";
                            break;
                    }
                    String code = name;
                    row.addView(app.action(title, Main.TEXT, () -> key(code, false)));
            }
        }
        for (String cmd : app.prefs.getString("commands", "").split("\n")) {
            if (cmd.trim().isEmpty())
                continue;
            row.addView(app.action(cmd, Main.GREEN,
                () -> app.confirm("Run on " + app.current.address + "?\n" + cmd, () -> {
                    setCtrl(false);
                    Main.call("paste", id, cmd);
                    key("enter", false);
                })));
        }
        return strip;
    }
}
