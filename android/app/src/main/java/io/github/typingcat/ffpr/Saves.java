package io.github.typingcat.ffpr;

import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

/** Saves go when the app is uninstalled: so they can be put in a file, and taken back from one. */
final class Saves {
    static final int OUT = 72;
    static final int IN = 73;
    private static final String KNOWN = "ff[1-6]/(autosave|quicksave|save\\d\\d|options)\\.(json|png)";
    private static final int LARGEST = 4 << 20;
    private final MainActivity app;

    Saves(MainActivity app) {
        this.app = app;
    }

    private File folder() {
        return new File(app.getFilesDir(), "saves");
    }

    void ask(int which) {
        Intent i = new Intent(which == OUT ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE);
        if (which == OUT) {
            i.setType("application/zip").putExtra(Intent.EXTRA_TITLE, "ffpr-saves-" + new SimpleDateFormat("yyyy-MM-dd", Locale.US).format(new Date()) + ".zip");
        } else {
            i.setType("*/*");
        }
        try {
            app.startActivityForResult(i, which);
        } catch (android.content.ActivityNotFoundException e) {
            say("This device has no page for choosing files.");
        }
    }

    private void say(String what) {
        new AlertDialog.Builder(app).setMessage(what).setPositiveButton("OK", (d, w) -> MainActivity.tell(MainActivity.DONE, 0, 0)).setCancelable(false).show();
    }

    void answered(int which, Uri u) {
        if (u == null) {
            MainActivity.tell(MainActivity.DONE, 0, 0);
            return;
        }
        try {
            if (which == OUT) {
                say(out(u) + " files written.");
            } else {
                Map<String, byte[]> all = read(u);
                if (all.isEmpty()) {
                    say("There are no saves of this app in that file.");
                    return;
                }
                GameFiles.no(new AlertDialog.Builder(app).setTitle("Take back these saves?")
                    .setMessage(all.size() + " files. Saves here with the same number are replaced.")
                    .setPositiveButton("Replace", (d, w) -> say(in(all)))
                    .setNegativeButton("Cancel", (d, w) -> MainActivity.tell(MainActivity.DONE, 0, 0)));
            }
        } catch (IOException | RuntimeException e) {
            say("That didn't work: " + e.getMessage());
        }
    }

    private int out(Uri u) throws IOException {
        int n = 0;
        try (ZipOutputStream z = new ZipOutputStream(app.getContentResolver().openOutputStream(u, "wt"))) {
            File[] games = folder().listFiles(File::isDirectory);
            for (File g : games == null ? new File[0] : games) {
                File[] all = g.listFiles();
                for (File f : all == null ? new File[0] : all) {
                    String name = g.getName() + "/" + f.getName();
                    if (!name.matches(KNOWN)) {
                        continue;
                    }
                    z.putNextEntry(new ZipEntry(name));
                    try (FileInputStream i = new FileInputStream(f)) {
                        GameFiles.copy(i, z);
                    }
                    z.closeEntry();
                    n++;
                }
            }
        }
        return n;
    }

    /** Only files this app writes, by name; anything else in there is left alone. */
    private Map<String, byte[]> read(Uri u) throws IOException {
        Map<String, byte[]> all = new TreeMap<>();
        try (ZipInputStream z = new ZipInputStream(app.getContentResolver().openInputStream(u))) {
            for (ZipEntry e; (e = z.getNextEntry()) != null; ) {
                if (!e.getName().matches(KNOWN)) {
                    continue;
                }
                ByteArrayOutputStream o = new ByteArrayOutputStream();
                byte[] b = new byte[1 << 16];
                for (int n; (n = z.read(b)) > 0; ) {
                    o.write(b, 0, n);
                    if (o.size() > LARGEST) {
                        throw new IOException("this isn't a file of saves");
                    }
                }
                all.put(e.getName(), o.toByteArray());
            }
        }
        return all;
    }

    private String in(Map<String, byte[]> all) {
        try {
            for (Map.Entry<String, byte[]> e : all.entrySet()) {
                File to = new File(folder(), e.getKey());
                File parent = to.getParentFile();
                if (!parent.isDirectory() && !parent.mkdirs()) {
                    throw new IOException("no room");
                }
                File tmp = new File(parent, to.getName() + ".new");
                try (FileOutputStream o = new FileOutputStream(tmp)) {
                    o.write(e.getValue());
                    // (on the storage before it replaces the old one)
                    o.getFD().sync();
                }
                if (!tmp.renameTo(to)) {
                    throw new IOException("no room");
                }
            }
            return "Done. Load one from the menu or the title screen.";
        } catch (IOException e) {
            return "That didn't work: " + e.getMessage();
        }
    }
}
