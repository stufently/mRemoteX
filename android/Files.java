package io.mremotex;

import android.app.*;
import android.content.*;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.widget.*;
import org.json.*;

final class Files {
    final Main app;
    Main.Tab tab;
    String dir, path;
    boolean busy;
    Files(Main app) {
        this.app = app;
    }

    void list(Main.Tab t, String folder) {
        if (busy) {
            app.note("Transfer in progress");
            return;
        }
        tab = t;
        work("list", folder, "", null);
    }
    void chosen(int code, Uri uri) {
        if (tab == null || !Main.tabs.containsKey(tab.id))
            return;
        if (code == 4) {
            work("get", path, "", uri);
            return;
        }
        Main.Tab to = tab;
        String folder = dir;
        // A cloud provider can take long to answer, also for a name.
        new Thread(() -> {
            String title = title(uri);
            app.runOnUiThread(() -> {
                if (here(to, folder))
                    app.prompt("Upload as", title, name -> {
                        if (here(to, folder))
                            work("put", child(name), "", uri);
                    });
            });
        }).start();
    }
    /** Whether an answer that took its time still belongs to this tab and folder. */
    private boolean here(Main.Tab t, String folder) {
        if (app.isDestroyed())
            return false;
        boolean same = !busy && tab == t && app.current == t && Main.tabs.get(t.id) == t
            && folder.equals(dir);
        if (!same)
            app.note("Upload cancelled · the tab or folder changed");
        return same;
    }
    private String title(Uri uri) {
        try (Cursor c = app.getContentResolver().query(
                 uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst() && c.getString(0) != null)
                return c.getString(0).replace('/', '_');
        } catch (RuntimeException ignored) {
            // Another app provides the name and can fail in any way.
        }
        return "";
    }
    String child(String name) {
        return (dir.equals("/") ? "" : dir) + "/" + name;
    }
    void work(String op, String source, String target, Uri uri) {
        if (busy || tab == null)
            return;
        busy = true;
        boolean listing = op.equals("list");
        int id = tab.id;
        if (uri != null)
            app.note("Transferring…");
        new Thread(() -> {
            JSONObject response = null;
            try (ParcelFileDescriptor file = uri == null
                    ? null
                    : app.getContentResolver().openFileDescriptor(
                          uri, op.equals("get") ? "wt" : "r")) {
                if (uri == null || file != null)
                    response = Main.call(
                        "files", id, op, source, target, file == null ? -1 : file.getFd());
            } catch (Exception ignored) {
            }
            JSONObject data = response;
            app.runOnUiThread(() -> {
                busy = false;
                if (app.isDestroyed() || !Main.tabs.containsKey(id))
                    return;
                if (data == null || data.has("error")) {
                    app.note("SFTP failed. Check permissions, file names and partial transfers.");
                    return;
                }
                if (listing) {
                    dir = data.optString("dir");
                    show(data.optJSONArray("rows"));
                } else {
                    app.note("Complete");
                    if (app.current == tab)
                        list(tab, dir);
                }
            });
        }).start();
    }
    void show(JSONArray rows) {
        if (app.current != tab)
            return;
        String[] items = new String[rows.length() + 3];
        items[0] = "↑  Parent folder";
        items[1] = "Upload document";
        items[2] = "New folder";
        for (int i = 0; i < rows.length(); i++) {
            JSONArray row = rows.optJSONArray(i);
            items[i + 3] = (row.optBoolean(0) ? "" : "▸  ") + row.optString(1)
                + (row.optBoolean(0) ? "   ·   " + row.optLong(2) + " B" : "");
        }
        Main.secure(
            new AlertDialog.Builder(app).setTitle("SFTP  " + dir).setItems(items, (d, i) -> {
                if (i == 0)
                    list(tab, child(".."));
                else if (i == 1)
                    app.pick(3);
                else if (i == 2)
                    app.prompt("New folder", "", name -> work("mkdir", child(name), "", null));
                else
                    actions(rows.optJSONArray(i - 3));
            }));
    }
    void actions(JSONArray row) {
        boolean file = row.optBoolean(0);
        String name = row.optString(1);
        path = child(name);
        String[] choices = {file ? "Download" : "Open", "Rename", "Delete"};
        // The server does not say what a link points to.
        if (row.optBoolean(3))
            choices = new String[] {"Download", "Rename", "Delete", "Open as folder"};
        Main.secure(
            new AlertDialog.Builder(app).setTitle(name).setItems(choices, (d, i) -> {
                if (i == 1)
                    app.prompt("Rename", name, n -> work("rename", path, child(n), null));
                else if (i == 2)
                    app.confirm("Delete " + path + " on " + tab.address + "?",
                        () -> work(file ? "remove" : "rmdir", path, "", null));
                else if (!file || i == 3)
                    list(tab, path);
                else
                    try {
                        app.startActivityForResult(new Intent(Intent.ACTION_CREATE_DOCUMENT)
                                                       .addCategory(Intent.CATEGORY_OPENABLE)
                                                       .setType("application/octet-stream")
                                                       .putExtra(Intent.EXTRA_TITLE, name),
                            4);
                    } catch (ActivityNotFoundException e) {
                        app.note("No document provider");
                    }
            }));
    }
}
