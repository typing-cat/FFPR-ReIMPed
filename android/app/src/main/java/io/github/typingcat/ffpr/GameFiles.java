package io.github.typingcat.ffpr;

import android.app.AlertDialog;
import android.content.ContentResolver;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ProviderInfo;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsContract.Document;
import android.system.Os;
import android.system.OsConstants;
import android.widget.Button;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintWriter;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The player's own copy of the game: choosing its folder, handing its files to
 * the program one by one (src/device/android.rs), and what to do with it afterwards.
 */
final class GameFiles {
    static final int PICK = 71;
    private static final boolean ONE = BuildConfig.FLAVOR.equals("ffvi");
    private static final String KEEP = "folder";
    private static final int PERMIT = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
    /** Where copies made by the player are, seen through Android's own file provider. */
    private static final String PHONE = "com.android.externalstorage.documents";
    /** Folders that belong to an app which runs the original. */
    private static final String[] RUNNERS = {"droiddeck", "gamenative", "gamehub", "winlator", "steamapps"};

    /** A folder on the way to the game's files. */
    private static final class Folder {
        final String id;
        final String name;
        final Folder in;
        final int depth;

        Folder(String id, String name, Folder in) {
            this.id = id;
            this.name = name;
            this.in = in;
            this.depth = in == null ? 0 : in.depth + 1;
        }

        String path() {
            return in == null ? name : in.path() + "/" + name;
        }
    }

    /** A game found: its number, its folder (what may be deleted) and size. */
    private static final class Found {
        int n;
        Folder whole;
        long size;
    }

    private final MainActivity app;
    private final ExecutorService work = Executors.newSingleThreadExecutor();
    private final List<Uri> files = new ArrayList<>();
    private final List<Found> found = new ArrayList<>();
    private Uri tree;

    GameFiles(MainActivity app) {
        this.app = app;
    }

    private SharedPreferences notes() {
        return app.getSharedPreferences("files", 0);
    }

    private static String wanted() {
        return ONE ? "FINAL FANTASY VI" : "the Pixel Remaster games";
    }

    // ---- choosing --------------------------------------------------------

    /** The game was copied by an older version and can be played as it is. */
    private boolean old;

    void choose(boolean old) {
        this.old = old;
        choose();
    }

    /** Closes the app, or goes on with what is there. */
    private void without() {
        if (!old) {
            app.finish();
            return;
        }
        new File(app.getFilesDir(), "picked.txt").delete();
        MainActivity.tell(MainActivity.PICKED, 0, 0);
    }

    private void choose() {
        String kept = notes().getString(KEEP, null);
        if (kept != null && permitted(Uri.parse(kept))) {
            // Copying was interrupted.
            new AlertDialog.Builder(app).setTitle("Copying isn't finished")
                .setMessage("Go on with the folder you chose before?")
                .setPositiveButton("Go on", (d, w) -> look(Uri.parse(kept)))
                .setNeutralButton("Another folder", (d, w) -> pick())
                .setNegativeButton(old ? "Not now" : "Close", (d, w) -> without())
                .setCancelable(false).show();
            return;
        }
        new AlertDialog.Builder(app).setTitle("Your copy of " + wanted())
            .setMessage(old ? "This version copies some of the game anew, mainly the effects in battle. Choose the folder of your copy again. "
                + "\"Not now\" plays with what was copied before; the app asks again next time."
                : "This app has no game files in it. Choose the folder of your own copy"
                + (ONE ? " of FINAL FANTASY VI (Pixel Remaster), \"FINAL FANTASY VI PR\"" : "") + ":\n\n"
                + "\u2022 a copy of it from your PC's Steam folder, or\n"
                + "\u2022 a copy made on this device, if the game is installed here in an app like GameNative.\n\n"
                + "The app copies what it needs" + (ONE ? " (about 1.2 GB)" : "") + ", which can take several minutes. This is needed once.")
            .setPositiveButton("Choose the folder", (d, w) -> pick())
            .setNeutralButton("It's in GameNative", (d, w) -> inside())
            .setNegativeButton(old ? "Not now" : "Close", (d, w) -> without())
            .setCancelable(false).show();
    }

    /** Android keeps other apps out of GameNative's games, but GameNative can copy them out. */
    private void inside() {
        String data = ONE ? "\"FINAL FANTASY VI_Data\"" : "the folder that ends in \"_Data\"";
        new AlertDialog.Builder(app).setTitle("Copying it out of GameNative")
            .setMessage("Android doesn't let apps look into GameNative's folders, so GameNative has to copy the game out:\n\n"
                + "1. In GameNative, open the game's menu and choose \"Open container\".\n"
                + "2. Open drive A: and copy " + data + ". The rest isn't needed.\n"
                + "3. Open drive D:, which is this device's Download folder, and paste it. This can take a very long time: keep GameNative open until it is done.\n"
                + "4. Come back here and choose that folder in Download.\n\n"
                + (ONE ? "This needs about 3 GB of free space. " : "") + "The copy can be deleted afterwards; the app will ask.")
            .setPositiveButton("Choose the folder", (d, w) -> pick())
            .setNegativeButton("Back", (d, w) -> choose())
            .setCancelable(false).show();
    }

    private boolean permitted(Uri u) {
        return app.getContentResolver().getPersistedUriPermissions().stream().anyMatch(p -> p.getUri().equals(u) && p.isReadPermission());
    }

    private void pick() {
        Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(PERMIT | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION | Intent.FLAG_GRANT_PREFIX_URI_PERMISSION);
        // It opens where copies usually are.
        i.putExtra(DocumentsContract.EXTRA_INITIAL_URI, DocumentsContract.buildDocumentUri(PHONE, "primary:Download"));
        try {
            app.startActivityForResult(i, PICK);
        } catch (android.content.ActivityNotFoundException e) {
            again("This device has no page for choosing folders.");
        }
    }

    void picked(Intent data, boolean ok) {
        Uri u = ok && data != null ? data.getData() : null;
        if (u == null) {
            choose();
            return;
        }
        try {
            // (some apps give their files for reading only, and some not for later)
            app.getContentResolver().takePersistableUriPermission(u, data.getFlags() & PERMIT);
        } catch (SecurityException e) {
            android.util.Log.w("ffpr", "not for keeps: " + e);
        }
        notes().edit().putString(KEEP, u.toString()).apply();
        look(u);
    }

    private void again(String why) {
        new AlertDialog.Builder(app).setMessage(why).setPositiveButton("OK", (d, w) -> choose()).setCancelable(false).show();
    }

    // ---- looking through the folder --------------------------------------

    private void look(Uri u) {
        AlertDialog busy = new AlertDialog.Builder(app).setMessage("Looking for the game\u2026").setCancelable(false).show();
        work.execute(() -> {
            String trouble;
            try {
                trouble = search(u);
            } catch (RuntimeException | IOException e) {
                trouble = "The folder can't be read: " + e.getMessage();
            }
            String why = trouble;
            app.runOnUiThread(() -> {
                busy.dismiss();
                if (why == null) {
                    MainActivity.tell(MainActivity.PICKED, 0, 0);
                } else {
                    notes().edit().remove(KEEP).apply();
                    again(why);
                }
            });
        });
    }

    /** Finds the games in a folder and lists their files; or says what is wrong. */
    private String search(Uri u) throws IOException {
        tree = u;
        files.clear();
        found.clear();
        ArrayDeque<Folder> todo = new ArrayDeque<>();
        String top = DocumentsContract.getTreeDocumentId(u);
        todo.add(new Folder(top, nameOf(u, top), null));
        StringBuilder list = new StringBuilder();
        long size = 0;
        for (int seen = 0; !todo.isEmpty() && seen < 4000; seen++) {
            Folder f = todo.poll();
            List<String> names = new ArrayList<>();
            List<Uri> uris = new ArrayList<>();
            long here = 0;
            boolean game = false;
            int n = 0;
            try (Cursor c = app.getContentResolver().query(DocumentsContract.buildChildDocumentsUriUsingTree(u, f.id),
                    new String[] {Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE}, null, null, null)) {
                while (c != null && c.moveToNext()) {
                    String id = c.getString(0);
                    String name = String.valueOf(c.getString(1));
                    if (Document.MIME_TYPE_DIR.equals(c.getString(2))) {
                        Folder in = new Folder(id, name, f);
                        if (in.depth <= 14 && !name.matches("BepInEx|dotnet|Managed|Plugins|il2cpp_data|Resources")) {
                            // the usual way to the files first
                            if (name.matches("(?i).*(final fantasy|_data).*|streamingassets|aa|standalonewindows64|steamapps|common|steam")) {
                                todo.addFirst(in);
                            } else {
                                todo.addLast(in);
                            }
                        }
                        continue;
                    }
                    names.add(name);
                    uris.add(DocumentsContract.buildDocumentUriUsingTree(u, id));
                    here += c.getLong(3);
                    game |= name.startsWith("master_assets_all");
                    if (name.matches("ff[1-6]_bgm_assets_all.*")) {
                        n = name.charAt(2) - '0';
                    }
                }
            }
            int got = n;
            if (!game || n == 0 || ONE && n != 6 || found.stream().anyMatch(g -> g.n == got)) {
                continue;
            }
            Found g = new Found();
            g.n = n;
            g.whole = whole(f);
            g.size = here;
            found.add(g);
            size += here;
            for (int i = 0; i < names.size(); i++) {
                list.append(n).append('\t').append(files.size()).append('\t').append(names.get(i)).append('\n');
                files.add(uris.get(i));
            }
            if (ONE) {
                break;
            }
        }
        if (found.isEmpty()) {
            return "There is no " + (ONE ? "FINAL FANTASY VI" : "Pixel Remaster game") + " in this folder. Choose the folder that has "
                + (ONE ? "\"FINAL FANTASY VI_Data\"" : "the game's \"_Data\" folder") + " in it.";
        }
        long need = size + size / 4;
        long free = app.getFilesDir().getUsableSpace();
        if (free < need) {
            return String.format(Locale.US, "Not enough room: %.1f GB are needed, %.1f GB are free.", need / 1e9, free / 1e9);
        }
        try (PrintWriter w = new PrintWriter(new File(app.getFilesDir(), "picked.txt"), "UTF-8")) {
            w.print(list);
        }
        return null;
    }

    /**
     * The game's whole folder, which may be deleted: the one its "..._Data" is
     * in, but only if that has the game's own name. A player may have put the
     * "..._Data" straight into Download, and then only that is the game's.
     */
    private static Folder whole(Folder f) {
        for (Folder k = f; k != null; k = k.in) {
            if (k.name.matches("(?i)final fantasy( [iv]+)?_data")) {
                return k.in != null && k.in.name.matches("(?i)final fantasy( [iv]+)? pr") ? k.in : k;
            }
        }
        // (chosen from further inside: only then is the top surely part of the game)
        for (Folder k = f; k != null; k = k.in) {
            if (k.in == null && k.name.matches("StreamingAssets|aa|StandaloneWindows64")) {
                return k;
            }
        }
        return null;
    }

    private String nameOf(Uri u, String id) {
        try (Cursor c = app.getContentResolver().query(DocumentsContract.buildDocumentUriUsingTree(u, id), new String[] {Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
            return c != null && c.moveToFirst() ? String.valueOf(c.getString(0)) : id;
        } catch (RuntimeException e) {
            return id;
        }
    }

    // ---- handing out files -----------------------------------------------

    void open(int index) {
        work.execute(() -> MainActivity.tell(MainActivity.OPENED, index, opened(index)));
    }

    /** The file's number for the program, which closes it; -1 where it can't be read. */
    private int opened(int index) {
        ContentResolver r = app.getContentResolver();
        try {
            ParcelFileDescriptor p = r.openFileDescriptor(files.get(index), "r");
            try {
                Os.lseek(p.getFileDescriptor(), 0, OsConstants.SEEK_SET);
                return p.detachFd();
            } catch (android.system.ErrnoException e) {
                p.close();
            }
            // It comes as a stream, and the program goes back and forth in it.
            File own = new File(app.getCacheDir(), "piece");
            try (InputStream in = r.openInputStream(files.get(index)); OutputStream out = new FileOutputStream(own)) {
                copy(in, out);
            }
            ParcelFileDescriptor q = ParcelFileDescriptor.open(own, ParcelFileDescriptor.MODE_READ_ONLY);
            own.delete();
            return q.detachFd();
        } catch (IOException | RuntimeException e) {
            android.util.Log.w("ffpr", "file " + index + ": " + e);
            return -1;
        }
    }

    static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] b = new byte[1 << 16];
        for (int n; (n = in.read(b)) > 0; ) {
            out.write(b, 0, n);
        }
    }

    // ---- afterwards ------------------------------------------------------

    /** Everything is copied: the original isn't needed any more. */
    void copied() {
        notes().edit().remove(KEEP).apply();
        new File(app.getFilesDir(), "picked.txt").delete();
        next(0);
    }

    private void next(int k) {
        if (k >= found.size()) {
            if (tree != null) {
                try {
                    app.getContentResolver().releasePersistableUriPermission(tree, PERMIT);
                } catch (SecurityException e) {
                    android.util.Log.w("ffpr", "nothing to give back: " + e);
                }
            }
            MainActivity.tell(MainActivity.DONE, 0, 0);
            return;
        }
        Found g = found.get(k);
        String size = String.format(Locale.US, "%.1f GB", g.size / 1e9);
        String owner = owner(g);
        if (owner != null) {
            new AlertDialog.Builder(app).setTitle("Copied")
                .setMessage("The app now has everything it needs. If you don't play the original any more, you can uninstall it in " + owner
                    + " and free more than " + size + ". Uninstall it there rather than deleting its folder.")
                .setPositiveButton("OK", (d, w) -> next(k + 1)).setCancelable(false).show();
            return;
        }
        if (g.whole == null) {
            next(k + 1);
            return;
        }
        String path = shown(g.whole);
        no(new AlertDialog.Builder(app).setTitle("Copied")
            .setMessage("The app now has everything it needs. Delete the original folder to free more than " + size + "?\n\n" + path)
            .setPositiveButton("Delete\u2026", (d, w) -> no(new AlertDialog.Builder(app).setTitle("Delete it for good?")
                .setMessage("This deletes the folder and everything in it from this device:\n\n" + path)
                .setPositiveButton("Delete", (e, v) -> delete(g, k))
                .setNegativeButton("Keep it", (e, v) -> next(k + 1))))
            .setNegativeButton("Keep it", (d, w) -> next(k + 1)));
    }

    /** Where a folder is, as a files app shows it. */
    private static String shown(Folder f) {
        return f.id.contains(":") ? f.id.substring(f.id.indexOf(':') + 1) : f.path();
    }

    /** Asks with "no" chosen. */
    static void no(AlertDialog.Builder b) {
        AlertDialog d = b.setCancelable(false).show();
        Button n = d.getButton(AlertDialog.BUTTON_NEGATIVE);
        n.setFocusableInTouchMode(true);
        n.requestFocus();
    }

    /** The app the folder belongs to; null for a folder the player copied here. */
    private String owner(Found g) {
        String from = tree.getAuthority();
        if (!PHONE.equals(from)) {
            ProviderInfo p = from == null ? null : app.getPackageManager().resolveContentProvider(from, 0);
            return p == null ? "the app it belongs to" : p.applicationInfo.loadLabel(app.getPackageManager()).toString();
        }
        String path = (DocumentsContract.getTreeDocumentId(tree) + "/" + (g.whole == null ? "" : g.whole.path())).toLowerCase(Locale.ROOT);
        for (String r : RUNNERS) {
            if (path.contains(r)) {
                return "the app you installed it with";
            }
        }
        return null;
    }

    private void delete(Found g, int k) {
        AlertDialog busy = new AlertDialog.Builder(app).setMessage("Deleting\u2026").setCancelable(false).show();
        work.execute(() -> {
            boolean gone;
            try {
                gone = DocumentsContract.deleteDocument(app.getContentResolver(), DocumentsContract.buildDocumentUriUsingTree(tree, g.whole.id));
            } catch (IOException | RuntimeException e) {
                android.util.Log.w("ffpr", "not deleted: " + e);
                gone = false;
            }
            String said = gone ? "The original folder is deleted." : "Android didn't allow deleting it. You can delete it in your files app:\n\n" + shown(g.whole);
            app.runOnUiThread(() -> {
                busy.dismiss();
                new AlertDialog.Builder(app).setMessage(said).setPositiveButton("OK", (d, w) -> next(k + 1)).setCancelable(false).show();
            });
        });
    }
}
